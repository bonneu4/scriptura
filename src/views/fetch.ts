// 자료 받기: 서재 안에서 목록을 보고 받는다(shelf.ts 가 이 화면을 그린다).
// 인터넷은 이 화면을 열 때(openList)와 받을 때만 쓴다. 받기는 한 번에 하나씩, 누른 차례로 하고, 화면을 떠나도 이어진다.

import { listen } from '@tauri-apps/api/event';
import { call, type CatalogLine, type Progress } from '../api';
import { el, h, btn, empty, field, segmented } from '../ui/dom';
import { icon } from '../ui/icons';
import { dialog, toast } from '../ui/overlay';
import { dropImages } from '../render';
import { setLibrary } from '../state';
import { openImport } from './import';
import { T, kindName, locale, num } from '../i18n';
import { KIND } from '../i18n/values';

const KINDS: { value: string; label: string; kinds: string[] }[] = [
  { value: '', label: T.fetch.all, kinds: [] },
  ...[KIND.commentary, KIND.dictionary, KIND.literature, KIND.book].map(k => ({ value: k, label: kindName(k), kinds: [k] })),
  { value: 'bible', label: T.fetch.bible, kinds: [KIND.version, KIND.original, KIND.reference] },
];

let lines: CatalogLine[] = [];
let loading = false;
let error = '';
let kind = '';
let query = '';
/** 이번에 받은 것 */
const got = new Set<string>();
/** 받을 차례(앞의 것이 받는 중) */
const queue: { id: string; title: string; replace: boolean }[] = [];
/** 받는 중인 것의 받은 바이트와 전체, 그만두기를 눌렀나 */
let at = { done: 0, total: 0 };
let stopping = false;
let list: HTMLElement | null = null;

const mb = (n: number) => `${(n / 1048576).toLocaleString(locale(), { maximumFractionDigits: 1, minimumFractionDigits: 1 })}MB`;

export async function openList() {
  if (loading) return;
  loading = true;
  error = '';
  paint();
  try {
    lines = await call('catalog');
    got.clear();
  } catch (e) {
    lines = [];
    error = String(e);
  }
  loading = false;
  paint();
}

/** 화면 틀을 만든다(이미 있으면 목록만 다시 그린다. 거르는 칸의 글과 포커스가 남게) */
export function renderFetch(v: HTMLElement, back: () => void) {
  if (list && v.contains(list)) { paint(); return; }
  const f = field(T.fetch.filter, 'search', 'shelf-find');
  f.input.value = query;
  f.input.addEventListener('input', () => { query = f.input.value; paint(); });
  const crumb = el('button', 'crumb', T.fetch.shelf);
  crumb.addEventListener('click', back);
  const bar = h('header', 'bar', btn({ icon: 'arrowLeft', title: T.fetch.toShelf, cls: 'ghost', onClick: back }),
    h('span', 'crumbs', crumb, icon('chevronRight', 'crumb-sep'), el('span', 'crumb cur', T.fetch.title)), el('span', 'grow'), f.box);
  const kinds = segmented(KINDS, kind, k => { kind = k; paint(); });
  kinds.setAttribute('aria-label', T.fetch.kinds);
  list = el('div', 'fetch-list');
  list.setAttribute('aria-live', 'polite');
  // 만드는 사람이 쓰는 길
  const folder = h('div', 'folder-line', icon('folderOpen'), el('span', '', T.fetch.own),
    btn({ text: T.fetch.fromFolder, cls: 'ghost sm', onClick: () => openImport() }));
  v.replaceChildren(bar, h('div', 'scroll', h('div', 'room', kinds, list, folder)));
  paint();
}

function paint() {
  if (!list?.isConnected) return;
  if (loading) { list.replaceChildren(h('p', 'notice busy', icon('refresh'), el('span', '', T.fetch.loading))); return; }
  if (error) {
    list.replaceChildren(h('div', 'notice bad', icon('alert'), el('span', '', error), btn({ icon: 'refresh', text: T.fetch.retry, cls: 'sm secondary', onClick: () => void openList() })));
    return;
  }
  // 목록을 다시 그려도 누르던 카드의 단추에 포커스를 둔다
  const focused = list.contains(document.activeElement) ? (document.activeElement as HTMLElement).closest<HTMLElement>('.fcard')?.dataset.id : undefined;
  const q = query.trim().toLowerCase();
  const kinds = KINDS.find(k => k.value === kind)!.kinds;
  const shown = lines.filter(l => (!kinds.length || kinds.includes(l.kind)) && (!q || `${l.title}\n${l.about}`.toLowerCase().includes(q)));
  if (!shown.length) list.replaceChildren(empty('download', lines.length ? T.fetch.noMatch : T.fetch.noneYet));
  else list.replaceChildren(h('div', 'fetch-grid', ...shown.map(card)));
  if (focused) list.querySelector<HTMLElement>(`.fcard[data-id="${CSS.escape(focused)}"] button`)?.focus();
}

function card(l: CatalogLine): HTMLElement {
  const meta = [l.items ? T.fetch.entries(num(l.items)) : '', mb(l.size), T.fetch.made(l.made)].filter(Boolean).join(' · ');
  const c = h('article', 'fcard',
    h('div', 'fc-head', el('h2', 'fc-t', l.title), el('span', 'pill plain', kindName(l.kind))),
    l.about ? el('p', 'fc-about', l.about) : null,
    el('p', 'fc-meta', meta),
    el('p', 'fc-meta', l.license),
    h('div', 'fc-act', ...actions(l)));
  c.dataset.id = l.id;
  c.title = T.fetch.source(l.source);
  return c;
}

function actions(l: CatalogLine): (HTMLElement | null)[] {
  const n = queue.findIndex(x => x.id === l.id);
  if (n === 0) {
    const bar = el('progress', 'fc-bar');
    const label = el('span', 'fc-state', '');
    bar.setAttribute('aria-label', T.fetch.getting(l.title));
    showProgress(bar, label);
    return [bar, label, btn({ icon: 'x', text: T.fetch.stop, cls: 'sm ghost', disabled: stopping || (at.total > 0 && at.done >= at.total), onClick: () => { stopping = true; void call('fetch_cancel'); paint(); } })];
  }
  if (n > 0) return [el('span', 'fc-state', T.fetch.waiting), btn({ icon: 'x', text: T.fetch.stop, cls: 'sm ghost', onClick: () => { queue.splice(n, 1); paint(); } })];
  if (got.has(l.id)) return [h('span', 'fc-state ok', icon('check'), T.fetch.got)];
  if (l.status === 'have') return [h('span', 'fc-state ok', icon('check'), T.fetch.have)];
  if (l.status === 'update_app') return [h('span', 'fc-state', icon('info'), T.fetch.updateApp)];
  if (l.status === 'newer') return [btn({ icon: 'download', text: T.fetch.getNew, cls: 'sm secondary', onClick: () => confirmReplace(l) })];
  return [btn({ icon: 'download', text: T.fetch.get, cls: 'sm primary', onClick: () => add(l, false) })];
}

function showProgress(bar: HTMLProgressElement, label: HTMLElement) {
  bar.max = at.total || 1;
  bar.value = at.done;
  label.textContent = at.total && at.done >= at.total ? T.fetch.checking : `${mb(at.done)} / ${mb(at.total)}`;
}

function confirmReplace(l: CatalogLine) {
  const run = btn({ icon: 'download', text: T.fetch.getNew, cls: 'primary' });
  const d = dialog(T.fetch.getNew, h('div', 'form-col', el('p', '', T.fetch.replaceSub(l.title))),
    { actions: [btn({ text: T.fetch.close, cls: 'ghost', onClick: () => d.close() }), run] });
  run.addEventListener('click', () => { d.close(); add(l, true); });
}

function add(l: CatalogLine, replace: boolean) {
  if (queue.some(x => x.id === l.id)) return;
  queue.push({ id: l.id, title: l.title, replace });
  if (queue.length === 1) void drain();
  else paint();
  list?.querySelector<HTMLElement>(`.fcard[data-id="${CSS.escape(l.id)}"] button`)?.focus();
}

async function drain() {
  for (let job = queue[0]; job; job = queue[0]) {
    const { id, title, replace } = job;
    at = { done: 0, total: lines.find(l => l.id === id)?.size ?? 0 };
    stopping = false;
    paint();
    try {
      const lib = await call('fetch_start', { id, replace });
      queue.shift();
      if (lib) {
        got.add(id);
        const line = lines.find(l => l.id === id);
        if (line) line.status = 'have';
        dropImages();
        setLibrary(lib);
        toast(T.fetch.done(title));
      }
    } catch (e) {
      queue.shift();
      toast(`${title}: ${e}`, { bad: true });
    }
    paint();
  }
}

// 받는 중에는 그 카드의 막대와 글만 바꾼다
void listen<Progress>('fetch', e => {
  if (queue[0]?.id !== e.payload.id) return;
  at = e.payload;
  const c = list?.querySelector<HTMLElement>(`.fcard[data-id="${CSS.escape(e.payload.id)}"]`);
  const bar = c?.querySelector('progress');
  if (!c || !bar) return;
  showProgress(bar, c.querySelector<HTMLElement>('.fc-state')!);
  if (at.done >= at.total) c.querySelector<HTMLButtonElement>('button')!.disabled = true;
}).catch(() => {});
