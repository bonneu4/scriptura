// 열람실: 항목 하나를 책처럼 읽는다. 왼쪽에 목차 칸, 아래에 앞 편·다음 편.

import { call, type EntryLine, type EntryView, type Info, type Near, type ReadView } from '../../api';
import { collectBtn } from '../../collecting';
import { T, num } from '../../i18n';
import { KIND } from '../../i18n/values';
import { nav } from '../../nav';
import { entryNote } from '../../panel/entry';
import { noteButton } from '../../panel/note';
import { blocksFrag, parseItemLink } from '../../render';
import { getJSON, infoOf, setJSON } from '../../state';
import { btn, el, h } from '../../ui/dom';
import { icon } from '../../ui/icons';
import { newest } from '../../ui/paging';
import { openBook, openRead, openShelf, readable, saveReadAt, V, type Mode } from './state';
import { STEP, tocList } from './toc';

/** 열람실의 목차 칸을 펼쳤나 */
let tocOpen = getJSON('readToc', true);
/** 지금 읽는 항목의 앞뒤(단축키 [ ] 가 쓴다) */
let near: Near | null = null;

const readSeq = newest();

export async function renderRead(v: HTMLElement, m: ReadMode) {
  const i = infoOf(m.id)!;
  const fresh = readSeq();
  // 이 글을 읽기 전까지 [ ] 는 아무것도 하지 않는다(앞 글 자리로 옮겨 가지 않게)
  near = null;
  let r: ReadView | null;
  try {
    r = await call('toc_read', { id: m.id, key: m.key });
  } catch (e) {
    if (!fresh()) return;
    v.replaceChildren(h('div', 'scroll', h('div', 'room', el('p', 'notice bad', T.shelf.readFailed(String(e))))));
    return;
  }
  if (!fresh() || V.mode !== m) return;
  if (!r) { v.replaceChildren(h('div', 'scroll', h('div', 'room', el('p', 'notice bad', T.shelf.notFound(i.title))))); return; }
  const e = r.entry;
  near = r.near;
  if (r.near) saveReadAt(m.id, { key: e.key, title: e.title, pos: r.near.pos, total: r.near.total, t: Date.now() });
  // 목차 칸은 지금 읽는 항목의 묶음을 펼친다
  m.group = e.group;
  const side = tocSide(i, m, r.near);
  const body = el('div', 'leaf-body');
  body.append(blocksFrag(e.blocks, onLink, e.id));
  const scroll = h('div', 'scroll', leaf(i, r, body));
  v.replaceChildren(readBar(i, e, side, body), h('div', 'read-split', side, h('div', 'read-main', scroll)));
  scroll.scrollTop = 0;
}

type ReadMode = Extract<Mode, { at: 'read' }>;

/** 왼쪽의 목차 칸. 지금 읽는 항목이 있는 쪽부터 펼친다 */
function tocSide(i: Info, m: ReadMode, at: Near | null): HTMLElement {
  const start = at ? Math.floor((at.in_group - 1) / STEP) * STEP : 0;
  const t = tocList(m.id, { group: m.group, q: '', start, current: m.key, compact: true, onGroup: g => { m.group = g; } });
  const back = btn({ icon: 'arrowLeft', title: T.shelf.toToc, cls: 'ghost', onClick: () => openBook(m.id) });
  const side = h('aside', 'toc-side', h('div', 'ts-head', back, h('div', 'ts-t', el('b', '', i.title), el('span', '', T.shelf.entries(num(i.items))))), t.box);
  side.hidden = !tocOpen;
  return side;
}

/** 머리: 목차 칸 여닫기, 책장 › 책 › 글, 노트와 담기 */
function readBar(i: Info, e: EntryView, side: HTMLElement, body: HTMLElement): HTMLElement {
  const tg = btn({ icon: 'listTree', title: T.shelf.tocPane, cls: 'ghost', pressed: tocOpen, onClick: () => {
    tocOpen = !tocOpen;
    setJSON('readToc', tocOpen);
    side.hidden = !tocOpen;
    tg.setAttribute('aria-pressed', String(tocOpen));
  } });
  const crumb = (text: string, go: () => void) => {
    const c = el('button', 'crumb', text);
    c.addEventListener('click', go);
    return c;
  };
  return h('header', 'bar', tg,
    h('span', 'crumbs', crumb(T.shelf.title, () => openShelf()), icon('chevronRight', 'crumb-sep'), crumb(i.title, () => openBook(i.id)), icon('chevronRight', 'crumb-sep'), el('span', 'crumb cur', e.title)),
    el('span', 'grow'),
    // 주석 문단의 키는 자료를 다시 넣으면 바뀔 수 있어 노트를 달지 않는다(절 노트를 쓴다)
    i.kind !== KIND.commentary ? noteButton(entryNote(e)) : null,
    collectBtn(() => body, q => ({ kind: 'entry', id: i.id, key: e.key, quote: q }), T.shelf.collect));
}

/** 읽는 글 한 장: 제목, 본문, 앞 편·다음 편 */
function leaf(i: Info, { entry: e, near: at }: ReadView, body: HTMLElement): HTMLElement {
  const head = h('header', 'leaf-head', el('div', 'leaf-src', [e.source, e.group].filter(Boolean).join(' · ')), el('h1', 'leaf-t', e.title), el('div', 'leaf-orn'),
    at ? el('div', 'leaf-pos', `${num(at.pos)} / ${num(at.total)}`) : null,
    i.kind === KIND.dictionary && e.aliases.length ? el('div', 'leaf-al', e.aliases.join(' · ')) : null);
  return h('article', 'leaf', head, body, h('nav', 'turn', turn(e, at?.prev ?? null, 'prev'), turn(e, at?.next ?? null, 'next')));
}

function turn(e: EntryView, l: EntryLine | null, dir: 'prev' | 'next'): HTMLElement {
  const label = dir === 'prev' ? T.shelf.prev : T.shelf.next;
  if (!l) return h('span', `turn-b ${dir} off`, h('span', 'turn-t', el('em', '', label), el('span', '', dir === 'prev' ? T.shelf.first : T.shelf.last)));
  const b = h('button', `turn-b ${dir}`, h('span', 'turn-t', el('em', '', `${label}${l.group && l.group !== e.group ? ` · ${l.group}` : ''}`), el('span', '', l.title)));
  if (dir === 'prev') b.prepend(icon('chevronLeft')); else b.append(icon('chevronRight'));
  b.title = `${label} (${dir === 'prev' ? '[' : ']'})`;
  b.addEventListener('click', () => openRead(e.id, l.key));
  return b;
}

/** 글 속 링크: 항목 링크는 열람실에서 열고, 성구 링크는 성경으로 */
function onLink(link: string) {
  const item = parseItemLink(link);
  if (item && infoOf(item.id) && readable(infoOf(item.id)!)) { openRead(item.id, item.key); return; }
  nav.followLink(link);
}

/** 앞 편·다음 편([ ]) */
export function shelfStep(d: -1 | 1) {
  if (V.mode.at !== 'read') return;
  const l = d < 0 ? near?.prev : near?.next;
  if (l) openRead(V.mode.id, l.key);
}
