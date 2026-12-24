// 앱 틀: 위 막대(이동, 입력 칸, 화면, 검색 칸, 본문 단추, 보기·설정) | 검색 칸 | 작업 화면 | 연구 칸.
// 위 막대는 아이콘만 둔다(이름과 단축키는 가리키면 나온다). 연구 칸은 닫지 않는다(설정 화면에서만 숨는다).
// 넓은 창에서는 연구 칸을 둘로 나눌 수 있다(panel/frame.ts).

import { call } from './api';
import { flushEdits } from './autosave';
import { on } from './events';
import { T } from './i18n';
import { setTwo } from './panel/frame';
import { S, flag, originals, recentName, recents, setFlag, type View } from './state';
import { $, el } from './ui/dom';
import { icon, type IconName } from './ui/icons';
import { menu, popover } from './ui/overlay';
import { newest } from './ui/paging';
import { goRecent, moveHistory, showBible, toggleInterlinear } from './views/bible';
import { ilOn } from './views/bible/state';
import { renderCollect } from './views/collect';
import { renderNotes } from './views/notes';
import { renderSearch } from './views/search';
import { renderSettings, viewPopover } from './views/settings';
import { renderShelfView } from './views/shelf';

/** 위 막대의 화면 단추(차례대로). key 는 단축키 */
export const VIEWS: { view: View; icon: IconName; label: string; key: string }[] = [
  { view: 'bible', icon: 'bookOpen', label: T.shell.bible, key: 'Ctrl+1' },
  { view: 'notes', icon: 'notebook', label: T.shell.notes, key: 'Ctrl+3' },
  { view: 'collect', icon: 'layers', label: T.shell.collect, key: 'Ctrl+4' },
  { view: 'shelf', icon: 'library', label: T.shell.shelf, key: 'Ctrl+5' },
];

/** 보기를 열 때 그리는 것(성경 보기는 이동할 때 그리고, 열 때는 본문 모양이 바뀌었을 때만) */
const RENDER: Partial<Record<View, () => unknown>> = {
  bible: showBible, notes: renderNotes, collect: renderCollect, shelf: renderShelfView, settings: renderSettings,
};

/** 위 막대에서 상태가 바뀌는 단추들 */
const top = {} as {
  back: HTMLButtonElement; fwd: HTMLButtonElement; recent: HTMLButtonElement; list: HTMLButtonElement;
  split: HTMLButtonElement; il: HTMLButtonElement; collect: HTMLButtonElement;
};

const PANEL = { min: 300, max: 680, def: 400, css: '--panel-w', key: 'panelW' };
const LIST = { min: 280, max: 640, def: 380, css: '--list-w', key: 'listW' };

/** index.html 의 틀에 이름을 붙인다(화면 언어로) */
function nameFrame() {
  const L = T.shell;
  const name = (id: string, label: string, title?: string) => {
    const e = $(id);
    e.setAttribute('aria-label', label);
    if (title) e.title = title;
  };
  name('listpane', L.list);
  name('list-grip', L.listWidth, L.dragWidth);
  name('list-sel', L.picked);
  name('panel', L.panel);
  name('splitter', L.panelWidth, L.dragWidth);
  name('panel2', L.panel2);
}

/** cmd = 위 막대의 입력 칸(palette.ts 가 만든다) */
export function initShell(cmd: { box: HTMLElement; mini: HTMLElement }) {
  nameFrame();
  buildTop(cmd);
  for (const s of [PANEL, LIST]) {
    const w = Number(localStorage.getItem(s.key));
    if (w >= s.min && w <= s.max) document.documentElement.style.setProperty(s.css, `${w}px`);
  }
  initGrip($('splitter'), PANEL, 'right');
  initGrip($('list-grip'), LIST, 'left');
  setList(S.list);
  wide.addEventListener('change', applySplit);
  applySplit();
  on('library', () => void refreshTop());
  on('collection', () => void refreshTop());
  on('place', paintPlace);
}

// ── 위 막대 ─────────────────────────────────────

function tb(name: IconName, label: string, key: string, onClick: (b: HTMLButtonElement) => void): HTMLButtonElement {
  const b = el('button', 'tb');
  b.append(icon(name));
  b.title = key ? `${label} (${key})` : label;
  b.setAttribute('aria-label', label);
  b.addEventListener('click', () => onClick(b));
  return b;
}

const sep = () => el('span', 'tsep');

function buildTop(cmd: { box: HTMLElement; mini: HTMLElement }) {
  top.back = tb('arrowLeft', T.shell.back, T.shell.backKey, () => moveHistory('back'));
  top.fwd = tb('arrowRight', T.shell.forward, T.shell.forwardKey, () => moveHistory('forward'));
  top.recent = tb('history', T.shell.recent, '', b => openRecents(b));
  top.recent.classList.add('dd');
  top.recent.append(icon('chevronDown', 'c'));
  top.recent.setAttribute('aria-haspopup', 'menu');

  const views = VIEWS.map(v => {
    const b = tb(v.icon, v.label, v.key, () => showView(v.view));
    b.dataset.view = v.view;
    return b;
  });
  top.collect = views.find(b => b.dataset.view === 'collect')!;

  top.list = tb('textSearch', T.shell.list, 'Ctrl+2', () => setList(!S.list, true));
  top.split = tb('panels2', T.shell.split, 'Ctrl+Shift+2', () => setSplit(!isSplit()));
  top.il = tb('languages', T.shell.interlinear, 'I', () => toggleInterlinear());

  const aa = tb('type', T.shell.view, '', b => popover(b, viewPopover(), { align: 'end', cls: 'pop-view', label: T.shell.viewShort }));
  aa.setAttribute('aria-haspopup', 'dialog');
  const set = tb('settings', T.shell.settings, 'Ctrl+,', () => showView('settings'));
  set.dataset.view = 'settings';

  const bar = $('topbar');
  bar.setAttribute('aria-label', T.shell.topbar);
  bar.append(top.back, top.fwd, top.recent, sep(), cmd.box, cmd.mini, sep(), ...views, sep(), top.list, top.split, sep(), top.il,
    el('span', 'grow'), aa, set);
}

function openRecents(anchor: HTMLElement) {
  menu(anchor, recents().slice(0, 8).map(r => ({
    icon: 'bookOpen' as IconName,
    text: recentName(r),
    run: () => goRecent(r),
  })));
}

/** 본문을 옮기거나 원어 보기를 바꾼 뒤: 뒤로·앞으로, 최근 본 곳, 원어 단추 */
function paintPlace() {
  top.back.disabled = S.back.length === 0;
  top.fwd.disabled = S.forward.length === 0;
  top.recent.disabled = recents().length === 0;
  top.il.hidden = originals().length === 0;
  top.il.setAttribute('aria-pressed', String(ilOn()));
}

const topSeq = newest();

/** 모음 단추의 설명(지금 모음)을 다시 그린다(모음·자료가 바뀐 뒤) */
export async function refreshTop() {
  const fresh = topSeq();
  const col = await call('collect_list').catch(() => null);
  if (!fresh()) return;
  const cur = col?.list.find(c => c.id === col.current);
  top.collect.title = cur ? T.shell.collectNow(cur.title, cur.count) : T.shell.collectKey;
}

// ── 보기 바꾸기 ─────────────────────────────────

export function showView(v: View) {
  const was = S.view;
  if (was !== v) void flushEdits();
  S.view = v;
  localStorage.setItem('view', v);
  for (const sec of document.querySelectorAll<HTMLElement>('#main > .view')) sec.hidden = sec.dataset.view !== v;
  for (const b of document.querySelectorAll<HTMLElement>('#topbar [data-view]')) {
    if (b.dataset.view === v) b.setAttribute('aria-current', 'page');
    else b.removeAttribute('aria-current');
  }
  const panel = v !== 'settings';
  $('app').classList.toggle('with-panel', panel);
  $('panel').hidden = !panel;
  $('panel2').hidden = !panel || !isSplit();
  if (was === v && v === 'bible') return;
  void RENDER[v]?.();
}

/** 연구 칸에 무엇을 열 때: 설정 화면이면 성경 화면으로 돌아가 연구 칸을 보인다 */
export function revealPanel() {
  if (S.view === 'settings') showView('bible');
}

// ── 검색 칸 ─────────────────────────────────────

/** 검색 칸을 열고 닫는다. focus = 열 때 결과(없으면 위 입력 칸)로 포커스 */
export function setList(open: boolean, focus = false) {
  S.list = open;
  setFlag('list', open);
  const pane = $('listpane');
  // 닫을 때 칸 안에 포커스가 있었으면 단추로 돌린다
  if (!open && pane.contains(document.activeElement)) top.list.focus({ preventScroll: true });
  pane.hidden = !open;
  $('app').classList.toggle('with-list', open);
  top.list.setAttribute('aria-pressed', String(open));
  if (open) renderSearch(focus);
}

// ── 연구 칸 둘 ──────────────────────────────────

/** 본문, 검색 칸, 연구 칸 둘이 함께 들어갈 만큼 넓은 창 */
const wide = window.matchMedia('(min-width: 1600px)');
let splitOn = flag('split');
export const splitFits = () => wide.matches;
export const isSplit = () => splitOn && wide.matches;

export function setSplit(on: boolean) {
  splitOn = on;
  setFlag('split', on);
  applySplit();
}

/** 켜 둔 채 창을 줄이면 하나로 보이고, 다시 넓히면 둘이 된다 */
function applySplit() {
  const on = isSplit();
  if (!on) void flushEdits();
  $('app').classList.toggle('two', on);
  $('panel2').hidden = !on || S.view === 'settings';
  top.split.hidden = !wide.matches;
  top.split.setAttribute('aria-pressed', String(on));
  setTwo(on);
}

// ── 칸 폭 ───────────────────────────────────────

type Grip = typeof PANEL;
const cssWidth = (g: Grip) => parseInt(getComputedStyle(document.documentElement).getPropertyValue(g.css), 10) || g.def;

function setWidth(g: Grip, w: number, grip: HTMLElement) {
  const v = Math.round(Math.max(g.min, Math.min(g.max, w)));
  document.documentElement.style.setProperty(g.css, `${v}px`);
  localStorage.setItem(g.key, String(v));
  grip.setAttribute('aria-valuenow', String(v));
}

/** 칸 사이 손잡이. side = 칸이 놓인 쪽(오른쪽 연구 칸, 왼쪽 검색 칸). 연구 칸이 둘이면 둘의 폭을 같이 바꾼다 */
function initGrip(grip: HTMLElement, g: Grip, side: 'left' | 'right') {
  grip.setAttribute('aria-valuemin', String(g.min));
  grip.setAttribute('aria-valuemax', String(g.max));
  grip.setAttribute('aria-valuenow', String(cssWidth(g)));
  // 키보드: 칸 쪽으로 누르면 좁게, 반대쪽은 넓게. Home 처음 폭
  grip.addEventListener('keydown', e => {
    const wider = side === 'right' ? 'ArrowLeft' : 'ArrowRight';
    const narrower = side === 'right' ? 'ArrowRight' : 'ArrowLeft';
    const d = e.key === wider ? 20 : e.key === narrower ? -20 : 0;
    if (d) { e.preventDefault(); setWidth(g, cssWidth(g) + d, grip); }
    else if (e.key === 'Home') { e.preventDefault(); setWidth(g, g.def, grip); }
  });
  grip.addEventListener('pointerdown', e => {
    e.preventDefault();
    grip.setPointerCapture(e.pointerId);
    document.body.classList.add('resizing');
    const left = grip.parentElement!.getBoundingClientRect().left;
    const move = (ev: PointerEvent) => {
      const w = side === 'right' ? (window.innerWidth - ev.clientX) / (isSplit() ? 2 : 1) : ev.clientX - left;
      document.documentElement.style.setProperty(g.css, `${Math.max(g.min, Math.min(g.max, w))}px`);
    };
    // 놓을 때도 취소될 때도 포인터 캡처를 잃는다(lostpointercapture). 그때 끝낸다
    const up = () => {
      grip.removeEventListener('pointermove', move);
      grip.removeEventListener('lostpointercapture', up);
      document.body.classList.remove('resizing');
      setWidth(g, cssWidth(g), grip);
    };
    grip.addEventListener('pointermove', move);
    grip.addEventListener('lostpointercapture', up);
  });
  grip.addEventListener('dblclick', () => setWidth(g, g.def, grip));
}

