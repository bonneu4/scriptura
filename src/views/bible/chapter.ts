// 성경 보기의 본문: 장 그리기(역본 하나·대조·원어 보기·이어 읽기), 다음 장, 여백 표시.

import { call, type Cell, type ChapterView, type VerseRow } from '../../api';
import { T, bookName } from '../../i18n';
import { KIND } from '../../i18n/values';
import { nav } from '../../nav';
import { showNote, verseNoteTarget } from '../../panel/note';
import { showVerse } from '../../panel/study';
import { showWord } from '../../panel/word';
import { hideWordPeek, hoverWord } from '../../panel/words';
import { prefs } from '../../prefs';
import { runsFrag, wordsFrag } from '../../render';
import { S, adjacentChapter, anchorOf, bookOf, chapterName, comments, infoOf, langOf, originals, refLabel, setJSON, shownIds, titleOf } from '../../state';
import { btn, busy, el, h } from '../../ui/dom';
import { icon } from '../../ui/icons';
import { newest } from '../../ui/paging';
import { updateBar } from './bar';
import { applySelection } from './select';
import { B, ilOn, reader, scroller } from './state';

const none = (): Promise<number[]> => Promise.resolve([]);
/** 여백 표시에 쓸 절들: 주석이 시작되는 절, 노트가 있는 절 */
const gutterVerses = (at: { book: number; chapter: number }) => Promise.all([
  comments().length ? call('comment_verses', at).catch(none) : none(),
  call('note_verses', at).catch(none),
]);
const renderSeq = newest();
/** 지금 그린(그리는) 장의 응답이 아직 최신인가 */
let chapterFresh: () => boolean = () => false;

export async function renderChapter() {
  B.saved = null;
  B.stale = false;
  const fresh = renderSeq();
  chapterFresh = fresh;
  const p = S.place;
  const b = bookOf(p.book);
  updateBar();
  if (!b) return;
  setJSON('place', { book: p.book, chapter: p.chapter });
  const r = reader();
  const ids = shownIds();
  if (ids.length === 0) {
    r.replaceChildren(welcome());
    return;
  }
  // 원어 보기: 원어분석 자료를 맨 위에 더한다(고른 역본에 없더라도)
  const useIl = ilOn();
  const asked = useIl ? [...originals().map(o => o.id).filter(id => !ids.includes(id)), ...ids] : ids;
  const at = { book: p.book, chapter: p.chapter };
  // 오래 걸리면(처음 여는 큰 자료 등) 불러오는 중임을 알린다
  const done = busy(r);
  let v: ChapterView, cmVerses: number[], ntVerses: number[];
  try {
    [v, [cmVerses, ntVerses]] = await Promise.all([
      call('chapter', { ...at, ids: asked, hl: p.hl ?? null, words: useIl }),
      gutterVerses(at),
    ]);
  } catch (e) {
    done();
    if (!fresh()) return;
    if (B.saved) { B.saved = { nodes: [], scroll: 0, stale: true }; return; }
    r.replaceChildren(h('div', 'notice bad', String(e)));
    return;
  }
  done();
  if (!fresh()) return;
  // 읽는 동안 크게 보기를 열었으면 그 글을 덮어쓰지 않는다. 닫을 때 이 장을 새로 그린다
  if (B.saved) { B.saved = { nodes: [], scroll: 0, stale: true }; return; }
  B.view = v;
  // 이 장이 없는 원어분석 자료(구약을 볼 때 신약 원어 등)는 줄을 두지 않는다
  const present = new Set(v.rows.flatMap(row => row.cells.map(c => c.id)));
  B.cols = asked.filter(id => present.has(id) || infoOf(id)?.kind !== KIND.original);

  B.metaEl = el('div', 'ch-meta');
  const head = h('header', 'ch-head', h('div', 'ch-book', bookName(b)), h('div', `ch-num${p.chapter > 99 ? ' long' : ''}`, String(p.chapter)), B.metaEl);
  hideWordPeek();
  r.replaceChildren(head, verseList(v, at, B.cols, useIl), nextCard());
  applySelection();
  applyGutter(cmVerses, ntVerses);

  const target = r.querySelector<HTMLElement>('.v.sel');
  if (target) target.scrollIntoView({ block: 'center' });
  else scroller().scrollTop = 0;
}

type Chapter = { book: number; chapter: number };
/** 절을 놓는 꼴. many = 역본 여럿, cols = 나란히, flow = 이어 읽기(절을 문단 하나에) */
type Shape = { many: boolean; cols: boolean; flow: boolean };

/** 장의 절들. ids = 보일 자료(차례대로) */
function verseList(v: ChapterView, at: Chapter, ids: string[], interlinear: boolean): HTMLElement {
  const many = ids.length > 1;
  const shape: Shape = { many, cols: many && prefs.parallel === 'cols' && !interlinear, flow: !many && !interlinear && prefs.layout === 'flow' };
  const vs = el('div', `vs${many ? ' parallel' : ''}${shape.cols ? ' cols' : ''}${shape.flow ? ' flow' : ''}${interlinear ? ' interlinear' : ''}`);
  vs.setAttribute('role', 'listbox');
  vs.setAttribute('aria-label', T.bible.verses(chapterName(at.book, at.chapter)));
  vs.setAttribute('aria-multiselectable', 'true');
  if (shape.cols) {
    const hd = h('div', 'cols-head', ...ids.map(id => el('span', '', titleOf(id))));
    hd.style.setProperty('--n', String(ids.length));
    vs.append(hd);
  }
  const into = shape.flow ? el('p', 'para') : vs;
  if (shape.flow) vs.append(into);
  for (const row of v.rows) {
    into.append(verseLine(row, at, ids, shape));
    if (shape.flow) into.append(' ');
  }
  return vs;
}

/** 절 한 줄: 절 번호와 역본마다 한 칸 */
function verseLine(row: VerseRow, at: Chapter, ids: string[], shape: Shape): HTMLElement {
  const { many, cols, flow } = shape;
  const line = el(flow ? 'span' : 'div', 'v');
  line.dataset.v = String(row.verse);
  line.setAttribute('role', 'option');
  line.setAttribute('aria-selected', 'false');
  line.tabIndex = -1;
  const num = el(flow ? 'sup' : 'button', 'vn', String(row.verse));
  num.title = T.bible.studyVerse;
  if (num instanceof HTMLButtonElement) num.tabIndex = -1;
  const body = el(flow ? 'span' : 'div', 'cells');
  if (cols) body.style.setProperty('--n', String(ids.length));
  const cells = many ? ids.map(id => row.cells.find(c => c.id === id) ?? { id, parts: [], with: null }) : row.cells;
  for (const cell of cells) {
    const c = el(flow ? 'span' : 'div', 'cell');
    if (many && !cols) c.append(el('span', 'tag', shortName(cell.id)));
    c.append(cellText(cell, refLabel(anchorOf(at.book, at.chapter, row.verse))));
    body.append(c);
  }
  line.append(num, body);
  return line;
}

/** 한 역본의 그 절 본문. 원어 보기면 낱말 단추들. ref = 그 절의 표기(단어 연구의 자리 이름) */
function cellText(cell: Cell, ref: string): HTMLElement {
  const t = el('span', 'body');
  langOf(t, cell.id);
  cell.parts.forEach((part, i) => {
    if (i) t.append(' ');
    if (part.label) t.append(el('sup', 'own', part.label));
    const label = `${ref}${part.label ? T.bible.sourceLabel(part.label) : ''}`;
    t.append(part.words
      ? wordsFrag(part.words, cell.id, token => showWord({ token, id: cell.id, label }), (b, token) => hoverWord(b, token, cell.id))
      : runsFrag(part.runs));
  });
  if (!cell.parts.length) t.append(el('span', 'muted', cell.with ? T.bible.withVerse(cell.with) : T.bible.notInVersion));
  return t;
}

/** 대조 줄의 역본 표: 이름이 짧으면 이름, 길면 ID */
const shortName = (id: string) => {
  const t = titleOf(id);
  return t.length > 6 ? id.toUpperCase() : t;
};

/** 처음 열었을 때(본문 자료 없음) */
function welcome(): HTMLElement {
  const box = el('div', 'welcome');
  const mark = el('div', 'welcome-mark');
  mark.append(icon('scrollText'));
  box.append(mark, el('h1', '', T.bible.welcome),
    el('p', '', T.bible.welcomeSub),
    btn({ icon: 'download', text: T.bible.fetch, cls: 'primary', onClick: () => nav.openFetch() }));
  return box;
}

function nextCard(): HTMLElement {
  const box = el('div', 'next-row');
  const next = adjacentChapter(S.place.book, S.place.chapter, 1);
  if (!next) return box;
  const b = el('button', 'next-ch');
  b.append(h('span', 'next-l', h('span', 'next-k', T.bible.next), h('span', 'next-t', chapterName(next.book, next.chapter))), icon('arrowRight'));
  b.addEventListener('click', () => nav.go(next));
  b.title = T.bible.nextChapter;
  box.append(b);
  return box;
}

/** 여백 표시: 주석이 시작되는 절, 노트가 있는 절 */
function applyGutter(cm: number[], nt: number[]) {
  const { book, chapter } = S.place;
  const cms = new Set(cm), nts = new Set(nt);
  for (const line of reader().querySelectorAll<HTMLElement>('.v[data-v]')) {
    const n = Number(line.dataset.v);
    line.querySelector('.gut')?.remove();
    if (!cms.has(n) && !nts.has(n)) continue;
    const gut = el('span', 'gut');
    const a = anchorOf(book, chapter, n);
    // 여백 표시는 Tab 차례에 넣지 않는다(장마다 수십 개라 Tab 이 본문에 묶인다).
    // 키보드로는 절을 고른 뒤(Ctrl+K 로 절 열기, 화살표) Enter 로 연구 칸, N 으로 노트
    if (cms.has(n)) gut.append(btn({ icon: 'comment', title: T.bible.verseComment(n), cls: 'g cm', onClick: e => { e.stopPropagation(); showVerse(a, 'commentary'); } }));
    if (nts.has(n)) gut.append(btn({ icon: 'pen', title: T.bible.verseNote(n), cls: 'g nt', onClick: e => { e.stopPropagation(); void showNote(verseNoteTarget(a)); } }));
    for (const b of gut.children) (b as HTMLElement).tabIndex = -1;
    line.append(gut);
  }
  if (B.metaEl) B.metaEl.textContent = T.bible.meta(B.view?.rows.length ?? 0, cm.length, nt.length);
}

/** 노트가 생기거나 없어진 뒤 여백 표시를 다시 그린다(다른 화면에서 고쳤어도). 크게 보기로 덮었으면 닫을 때 다시 그린다 */
export async function refreshGutter() {
  if (B.saved) return;
  // 그 사이 장을 새로 그리기 시작했으면 버린다
  const fresh = chapterFresh;
  const at = { book: S.place.book, chapter: S.place.chapter };
  const [cm, nt] = await gutterVerses(at);
  if (fresh() && !B.saved) applyGutter(cm, nt);
}
