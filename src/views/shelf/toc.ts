// 책 목차: 묶음 탭과 항목 목록. 목차 화면과 열람실의 목차 칸이 함께 쓴다.

import { call, type EntryLine, type EntryList } from '../../api';
import { T, kindName, langName, num } from '../../i18n';
import { KIND } from '../../i18n/values';
import { infoOf } from '../../state';
import { btn, debounce, el, field, h } from '../../ui/dom';
import { icon } from '../../ui/icons';
import { fail } from '../../ui/overlay';
import { Pager, newest } from '../../ui/paging';
import { cover } from './cover';
import { openRead, openShelf, OTHER, readAts, shelfLabel, STUDY, type Mode } from './state';

/** 목차를 한 번에 받는 수(코어 LIST_STEP 과 같다) */
export const STEP = 100;

type TocOpts = { group: string; q: string; start?: number; current?: string; compact?: boolean; onGroup: (g: string) => void };

/** 묶음 탭들. 묶음 없는 항목이 있으면 「전체」 탭(빈 묶음 = 책 전체)을 앞에 둔다: 묶음 탭에서는 그 항목들이 보이지 않는다 */
function groupTabs(id: string, named: [string, number][]): [string, number][] {
  const total = infoOf(id)?.items ?? 0;
  const rest = total - named.reduce((s, [, n]) => s + n, 0);
  return named.length > 0 && rest > 0 ? [['', total], ...named] : named;
}

/** 목차의 항목 한 줄. readKey = 읽던 항목 */
function tocRow(it: EntryLine, n: number, o: TocOpts, readKey: string | undefined): HTMLElement {
  const a = h('button', o.compact ? 'ri' : 'ti', el('span', 'ti-n', String(n)), el('span', 'ti-t', it.title));
  a.dataset.key = it.key;
  a.title = o.q && it.preview ? `${it.title}\n${it.preview}` : it.title;
  if (it.key === o.current) { a.classList.add('on'); a.setAttribute('aria-current', 'true'); }
  if (it.key === readKey) { a.classList.add('at'); a.append(h('span', 'ti-mark', icon('bookmarkPlus'))); }
  return a;
}

/** 목차 목록(묶음 탭 + 항목들 + 앞 보기·더 보기). 목차 화면과 열람실의 목차 칸이 함께 쓴다.
 *  start = 처음 펼칠 자리(묶음 안 offset). 찾는 말이 있으면 묶음을 가리지 않고 책 전체에서 찾는다 */
export function tocList(id: string, opts: TocOpts) {
  const box = el('div', opts.compact ? 'toc compact' : 'toc');
  const tabs = el('div', 'groups');
  tabs.setAttribute('role', 'tablist');
  const list = el('div', opts.compact ? 'ts-list' : 'toc-list');
  const before = el('button', 'more-btn');
  before.hidden = true;
  const more: Pager = new Pager(T.paging.entries, () => load('more'));
  const count = el('div', 'list-count');
  // 앞 보기는 목록 맨 위(목차 칸은 목록과 함께 스크롤한다)
  if (opts.compact) box.append(tabs, list, more.btn, count); else box.append(tabs, before, list, more.btn, count);
  if (opts.compact) list.append(before);
  /** 불러온 범위: first ≤ offset < more.shown */
  let first = 0;
  const seq = newest();
  let noted = new Set<string>();
  const readKey = opts.compact ? undefined : readAts()[id]?.key;
  const mark = (a: HTMLElement) => {
    if (noted.has(a.dataset.key!) && !a.querySelector('.ti-note')) a.append(icon('pen', 'ti-note'));
  };
  void call('note_items', { id }).then(ks => { noted = new Set(ks); for (const a of list.querySelectorAll<HTMLElement>('[data-key]')) mark(a); }, () => {});
  const row = (it: EntryLine, n: number) => {
    const a = tocRow(it, n, opts, readKey);
    mark(a);
    a.addEventListener('click', () => openRead(id, it.key));
    return a;
  };
  const paint = () => {
    before.hidden = first <= 0;
    before.textContent = T.shelf.before(num(first));
  };
  /** at: 'reset' = 처음부터(start 자리), 'more' = 뒤로 더, 'before' = 앞으로 더 */
  const load = async (at: 'reset' | 'more' | 'before') => {
    const fresh = seq();
    const group = opts.q ? '' : opts.group;
    const offset = at === 'reset' ? (opts.q ? 0 : opts.start ?? 0) : at === 'more' ? more.shown : Math.max(0, first - STEP);
    let page: EntryList;
    try {
      page = await call('toc', { id, query: opts.q, group, offset });
    } catch (e) {
      if (fresh()) count.textContent = T.shelf.tocFailed(String(e));
      return;
    }
    if (!fresh()) return;
    if (at === 'before') {
      const items = page.items.slice(0, first - offset);
      const keep = list.scrollHeight - list.scrollTop;
      const rows = items.map((it, n) => row(it, offset + n + 1));
      // 목차 칸에서는 앞 보기 단추가 목록 안 맨 위에, 목차 화면에서는 목록 바로 위에 있다
      if (opts.compact) before.after(...rows); else list.prepend(...rows);
      list.scrollTop = list.scrollHeight - keep;
      first = offset;
    } else {
      if (at === 'reset') { for (const x of [...list.children]) if (x !== before) x.remove(); first = offset; more.set(offset, page.total); }
      list.append(...page.items.map((it, n) => row(it, more.shown + n + 1)));
      more.set(more.shown + page.items.length, page.total);
    }
    count.textContent = page.total ? '' : opts.q ? T.shelf.noMatch : T.shelf.noItems;
    paint();
    if (at === 'reset' && opts.current) list.querySelector('.on')?.scrollIntoView({ block: 'center' });
  };
  before.addEventListener('click', () => void load('before'));
  const pick = (g: string) => {
    for (const t of tabs.children) t.setAttribute('aria-selected', String((t as HTMLElement).dataset.g === g));
    if (opts.compact) tabs.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
  };
  void call('toc_groups', { id }).then(named => {
    const gs = groupTabs(id, named);
    tabs.hidden = gs.length < 2;
    for (const [g, n] of gs) {
      const t = h('button', 'grp', el('span', '', g || T.shelf.all), el('em', '', num(n)));
      t.setAttribute('role', 'tab');
      t.dataset.g = g;
      t.addEventListener('click', () => { opts.group = g; opts.start = 0; opts.onGroup(g); pick(g); void load('reset'); });
      tabs.append(t);
    }
    // 묶음을 고르지 않았으면 첫 탭(「전체」 탭이 있으면 빈 묶음이라 그대로 전체)
    const first = gs[0]?.[0];
    if (!opts.group && first && gs.length > 1) { opts.group = first; opts.onGroup(first); }
    pick(opts.q ? '' : opts.group);
    void load('reset');
  }, () => { tabs.hidden = true; void load('reset'); });
  return {
    box,
    search(q: string) { opts.q = q; opts.start = 0; pick(q ? '' : opts.group); void load('reset'); },
  };
}

export function renderToc(v: HTMLElement, m: Extract<Mode, { at: 'toc' }>) {
  const i = infoOf(m.id)!;
  const back = btn({ icon: 'arrowLeft', title: T.shelf.toShelf, cls: 'ghost', onClick: () => openShelf() });
  const crumb = el('button', 'crumb', T.shelf.title);
  crumb.addEventListener('click', () => openShelf());
  const f = field(T.shelf.findIn, 'search', 'shelf-find');
  f.input.value = m.q;
  const bar = h('header', 'bar', back, h('span', 'crumbs', crumb, icon('chevronRight', 'crumb-sep'), el('span', 'crumb cur', i.title)), el('span', 'grow'), f.box);
  const at = readAts()[m.id];
  const card = h('aside', 'book-card', cover(i, 'big'), el('h1', 'bk-t', i.title),
    el('div', 'bk-m', `${i.kind === KIND.book ? shelfLabel(i.series || OTHER) : `${shelfLabel(STUDY)} · ${kindName(i.kind)}`} · ${T.shelf.entries(num(i.items))}`), el('div', 'bk-orn'));
  if (at) card.append(btn({ icon: 'bookOpen', text: T.shelf.resumeAt(at.title), cls: 'primary wide', onClick: () => openRead(m.id, at.key) }));
  card.append(btn({ icon: 'listTree', text: T.shelf.fromStart, cls: at ? 'secondary wide' : 'primary wide', onClick: () => void readFirst(m.id) }));
  const dl = el('dl', 'bk-info');
  for (const [k, val] of [[T.shelf.data, `${i.id.toUpperCase()} · ${langName(i.language)}`], [T.shelf.source, i.source], [T.shelf.license, i.license]]) if (val) dl.append(el('dt', '', k), el('dd', '', val));
  card.append(dl);
  const t = tocList(m.id, { group: m.group, q: m.q, onGroup: g => { m.group = g; } });
  const find = debounce(() => t.search(m.q.trim()), 150);
  f.input.addEventListener('input', () => { m.q = f.input.value; find.run(); });
  v.replaceChildren(bar, h('div', 'scroll', h('div', 'toc-wrap', card, t.box)));
}

async function readFirst(id: string) {
  try {
    const page = await call('toc', { id, query: '', group: '', offset: 0 });
    if (page.items[0]) openRead(id, page.items[0].key);
  } catch (e) { fail(e); }
}
