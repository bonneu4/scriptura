// 성경 보기: 이동(장·절·기록), 크게 보기(자료 글을 가운데에서 읽기).
// 나머지는 views/bible/ 에 있다: 장 그리기와 여백 표시(chapter), 본문 머리와 검색 결과 사이 이동(bar),
// 절 고르기와 동작 막대(select), 이동 판과 역본 고르기(pickers), 나눠 쓰는 상태(state).

import type { Passage } from '../api';
import { collectBtn } from '../collecting';
import { on } from '../events';
import { T } from '../i18n';
import { nav, type Doc } from '../nav';
import { openEntry } from '../panel/entry';
import { blank, type Mode } from '../panel/frame';
import { follow } from '../panel/study';
import { onPrefs } from '../prefs';
import { blocksFrag, parseItemLink } from '../render';
import { S, adjacentChapter, anchorOf, bookOf, pushRecent, setFlag, split, type Place, type Recent } from '../state';
import { $, btn, el, h } from '../ui/dom';
import { icon } from '../ui/icons';
import { updateBar } from './bible/bar';
import { refreshGutter, renderChapter } from './bible/chapter';
import { openNavigator, openVersions } from './bible/pickers';
import { onReaderClick, onReaderDblClick, renderActBar } from './bible/select';
import { B, ilOn, reader, scroller } from './bible/state';

// ── 이동 ────────────────────────────────────────

export function go(p: Place, record = true) {
  if (record && (p.book !== S.place.book || p.chapter !== S.place.chapter || p.from !== S.place.from)) {
    S.back.push(S.place);
    S.forward.length = 0;
  }
  S.place = p;
  B.stale = false;
  B.sel = p.from !== undefined ? { from: p.from, to: Math.min(p.to ?? p.from, 999) } : null;
  B.anchorVerse = p.from ?? null;
  pushRecent({ book: p.book, chapter: p.chapter, verse: p.from });
  nav.showView('bible');
  void renderChapter();
  if (p.from !== undefined) follow(anchorOf(p.book, p.chapter, p.from));
}

/** 기준 절 범위로 이동(그 장으로 가서 범위를 강조) */
export function goAnchor(from: number, to = from) {
  const a = split(from), b = split(to);
  go({ book: a.book, chapter: a.chapter, from: a.verse, to: b.chapter === a.chapter ? b.verse : 999 });
}

/** 코어가 읽은 성구로 간다(장이면 그 장, 절이면 그 범위) */
export function goPassage(p: Passage) {
  if (p.kind === 'chapter') go({ book: p.book, chapter: p.chapter });
  else goAnchor(anchorOf(p.start.book, p.start.chapter, p.start.verse), anchorOf(p.end.book, p.end.chapter, p.end.verse));
}

export const goRecent = (r: Recent) => go({ book: r.book, chapter: r.chapter, from: r.verse, to: r.verse });

/** 앞뒤 장. 권의 끝에서는 다음 권으로 넘어간다 */
export function step(d: 1 | -1) {
  const next = adjacentChapter(S.place.book, S.place.chapter, d);
  if (next) go(next);
}

export function moveHistory(dir: 'back' | 'forward') {
  const from = dir === 'back' ? S.back : S.forward;
  const to = dir === 'back' ? S.forward : S.back;
  const p = from.pop();
  if (!p) return;
  to.push(S.place);
  go(p, false);
}

/** 성구·자료 링크를 따라간다(글 속 링크). mode = 자료 항목을 연구 칸에 여는 방법 */
export function followLink(link: string, mode: Mode = 'root') {
  if (link.startsWith('ref:')) {
    const [a, b] = link.slice(4).split('-').map(Number);
    if (a) goAnchor(a, b);
    return;
  }
  const item = parseItemLink(link);
  if (item) void openEntry(item.id, item.key, mode);
}

// ── 도구 막대 ───────────────────────────────────

export function initBible() {
  const passage = btn({ text: '', cls: 'ghost passage', title: T.bible.navigator, key: 'G', onClick: () => openNavigator() });
  passage.append(icon('chevronDown', 'chev'));
  passage.setAttribute('aria-haspopup', 'dialog');
  const vers = btn({ text: '', cls: 'ghost versions', title: T.bible.versions, onClick: () => openVersions() });
  vers.append(icon('chevronDown', 'chev'));
  vers.setAttribute('aria-haspopup', 'dialog');
  B.ui = {
    passage,
    vers,
    hits: el('div', 'hitnav'),
  };
  B.ui.hits.hidden = true;
  $('bible-bar').append(passage, el('span', 'sep'), vers, el('span', 'grow'), B.ui.hits);

  // 절 고르기: 누르면 고르고, Shift 로 넓힌다. 글자를 끌어 고른 것은 건드리지 않는다
  reader().addEventListener('click', onReaderClick);
  reader().addEventListener('dblclick', onReaderDblClick);
  // 본문 모양과 대조 방식만 본문을 다시 짓는다(밝기, 글자 크기, 글꼴, 폭은 CSS 로 바뀐다)
  onPrefs(k => {
    if (k !== 'layout' && k !== 'parallel') return;
    if (B.saved) B.saved.stale = true;
    else if (S.view === 'bible') void renderChapter();
    else B.stale = true;
  });
}

/** 성경 화면으로 돌아왔을 때: 그 사이 본문 모양이 바뀌었으면 새로 그린다 */
export function showBible() {
  if (B.stale) void renderChapter();
}

export function setInterlinear(on: boolean) {
  B.interlinear = on;
  setFlag('interlinear', on);
  void renderChapter();
}
/** 성경 보기로 가서 켜고 끈다(위 막대, 명령) */
export function toggleInterlinear() { nav.showView('bible'); setInterlinear(!ilOn()); }

// ── 크게 보기(자료 글을 가운데에서) ─────────────

export function openDoc(d: Doc) {
  nav.showView('bible');
  // 덮기 전 본문을 그대로 두었다가 닫을 때 되돌린다(이미 크게 보기 중이면 처음 본문을 지킨다)
  if (!B.saved) B.saved = { nodes: [...reader().childNodes], scroll: scroller().scrollTop };
  document.getElementById('actbar')?.remove();
  const body = el('div', 'doc-body');
  const top = h('div', 'doc-top', btn({ icon: 'arrowLeft', text: T.bible.toText, title: T.bible.toText, key: 'Esc', cls: 'ghost sm', onClick: () => closeDoc() }), el('span', 'grow'),
    d.add ? collectBtn(() => body, d.add, T.bible.collect) : null);
  body.append(blocksFrag(d.blocks, link => followLink(link), d.id));
  const page = h('article', 'doc-page', top, h('div', 'doc-src', d.source), el('h1', 'doc-title', d.title), d.sub ? el('p', 'doc-sub', d.sub) : null, body);
  reader().replaceChildren(page);
  scroller().scrollTop = 0;
  reader().querySelector('mark')?.scrollIntoView({ block: 'center' });
}

export function closeDoc() {
  if (!B.saved) return false;
  const { nodes, scroll, stale } = B.saved;
  B.saved = null;
  if (stale) {
    void renderChapter();
    return true;
  }
  reader().replaceChildren(...nodes);
  scroller().scrollTop = scroll;
  renderActBar();
  void refreshGutter();
  return true;
}
export const inDoc = () => B.saved !== null;

/** 지금 본문 위치를 다시 그린다 */
function refreshBible() {
  if (B.saved) B.saved.stale = true;
  else if (S.view === 'bible') { void renderChapter(); return; }
  else B.stale = true;
  updateBar();
}

on('library', refreshBible);
// 노트가 생기거나 없어지면 본문의 여백 표시를 다시 그린다
on('note', (target, flipped) => { if (flipped && target.startsWith('verse:')) void refreshGutter(); });

/** 열 때: 저장된 위치를 그린다(draw 가 거짓이면 연구 칸만 비운다. --go 로 곧 다른 곳을 그릴 때) */
export function startBible(draw = true) {
  if (S.place.chapter > (bookOf(S.place.book)?.chapters ?? 0)) S.place = { book: 1, chapter: 1 };
  if (draw) void renderChapter();
  blank('study');
}
