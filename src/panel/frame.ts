// 연구 칸의 틀: 탭(연구·단어·노트)과 고정·앞뒤 절 → 제목(돌아가기)과 동작 단추 → 본문.
// 칸 안에서 다른 글을 열면(push) 제목 앞의 돌아가기로 앞 화면에 돌아온다.
// 칸은 하나이거나 둘이다(위 막대의 「연구 칸 둘」). 둘이면 첫 칸은 연구, 둘째 칸은 단어와 노트를 맡는다.
// 고정(압정)하면 본문에서 다른 절을 골라도 연구 탭이 따라가지 않는다(따라가기는 study.ts 의 follow).

import { $, el, h, btn, empty, segmented } from '../ui/dom';
import { icon, type IconName } from '../ui/icons';
import { S, getJSON, setJSON } from '../state';
import { T } from '../i18n';

export type Tab = 'study' | 'word' | 'note';
export type Mode = 'root' | 'push' | 'replace';

/** 칸의 화면 하나. verse = 절 연구면 그 절 */
type Page = { tab: Tab; render: () => void; verse: number | null };
type Col = { head: string; body: string; tab: Tab; cur: Page | null; stack: Page[]; title: HTMLElement | null };

const COLS: [Col, Col] = [
  { head: 'p-head', body: 'p-body', tab: 'study', cur: null, stack: [], title: null },
  { head: 'p-head2', body: 'p-body2', tab: 'word', cur: null, stack: [], title: null },
];
let two = false;
let pin = false;
const last: Record<Tab, Page | null> = { study: null, word: null, note: null };

const colOf = (t: Tab) => COLS[two && t !== 'study' ? 1 : 0];
export const bodyOf = (t: Tab) => $(colOf(t).body);
export const tabShown = (t: Tab) => colOf(t).tab === t;
/** 연구 탭에 보이는 것: 절이면 그 절, 다른 글이면 'other', 연구 탭이 아니거나 비었으면 null */
export const studyPage = (): number | 'other' | null => {
  const c = COLS[0];
  return c.tab !== 'study' || !c.cur ? null : c.cur.verse ?? 'other';
};

function run(c: Col, p: Page) {
  c.cur = p;
  c.tab = p.tab;
  last[p.tab] = p;
  if (p.verse !== null) S.openVerse = p.verse;
  p.render();
}

/** 화면 하나를 연다. root = 기록을 비우고, push = 돌아올 수 있게, replace = 지금 화면을 바꾼다 */
export function page(tab: Tab, render: () => void, mode: Mode = 'root', verse: number | null = null) {
  const c = colOf(tab);
  if (mode === 'push' && c.cur) c.stack.push(c.cur);
  if (mode === 'root') c.stack = [];
  run(c, { tab, render, verse });
}

/** 지금은 다른 탭이 보일 때, 연구 탭을 누르면 나올 절만 바꿔 둔다 */
export function rememberVerse(verse: number, render: () => void) {
  last.study = { tab: 'study', render, verse };
}

function goBack(c: Col) {
  const prev = c.stack.pop();
  if (prev) run(c, prev);
}

/** 탭을 누르거나 칸을 나눌 때: 그 탭에서 마지막으로 본 것(없으면 안내) */
function openTab(t: Tab) {
  const p = last[t];
  if (p) page(t, p.render, 'root', p.verse);
  else blank(t);
}

export type FrameOpts = {
  tab: Tab;
  title: string | Node;
  /** 제목 옆 작은 글(성구 ID, 자료 이름) */
  sub?: string;
  /** 제목 칸에 언어·방향을 붙일 때 */
  titleLang?: (e: HTMLElement) => void;
  stepper?: { prev: () => void; next: () => void };
  actions?: HTMLElement[];
};

/** 제목을 나중에 바꾼다(Strong 번호로 연 단어 연구에서 원형을 읽은 뒤) */
export const setTitle = (text: string) => { const t = colOf('word').title; if (tabShown('word') && t) t.textContent = text; };

/** 머리를 채우고, 비운 본문 칸을 돌려준다. 불러오는 사이 다른 탭으로 옮겼으면 화면에 붙지 않은 칸을 준다 */
export function frame(o: FrameOpts): HTMLElement {
  const c = colOf(o.tab);
  if (c.tab !== o.tab) return el('div');
  const line = h('div', 'p-top', tabs(c), el('span', 'grow'));
  if (o.tab === 'study') line.append(pinButton());
  if (o.stepper) {
    line.append(btn({ icon: 'chevronLeft', title: T.frame.prevVerse, key: ',', cls: 'ghost sm', onClick: o.stepper.prev }),
      btn({ icon: 'chevronRight', title: T.frame.nextVerse, key: '.', cls: 'ghost sm', onClick: o.stepper.next }));
  }
  const parts: HTMLElement[] = [line];
  if (o.title) {
    const t = el('h2', 'p-title');
    c.title = t;
    t.append(o.title);
    o.titleLang?.(t);
    const titles = h('div', 'p-titles', t);
    if (o.sub) titles.append(el('span', 'p-sub', o.sub));
    const row = el('div', 'p-row');
    if (c.stack.length) row.append(btn({ icon: 'arrowLeft', title: T.frame.back, cls: 'ghost sm', onClick: () => goBack(c) }));
    row.append(titles);
    const top = h('div', 'p-main', row);
    if (o.actions?.length) top.append(h('div', 'p-acts', ...o.actions));
    if (o.tab === 'study') top.prepend(pinNote());
    parts.push(top);
  }
  // 머리를 새로 지어도 누르던 단추(탭, 앞뒤 절)에 포커스를 둔다
  const head = $(c.head);
  const at = document.activeElement instanceof HTMLElement && head.contains(document.activeElement) ? document.activeElement.title : '';
  head.replaceChildren(...parts);
  if (at) [...head.querySelectorAll<HTMLElement>('button')].find(b => b.title === at)?.focus({ preventScroll: true });
  const body = $(c.body);
  body.replaceChildren();
  body.scrollTop = 0;
  return body;
}

const TABS: { value: Tab; label: string; title: string }[] = [
  { value: 'study', label: T.frame.study, title: T.frame.studySub },
  { value: 'word', label: T.frame.word, title: T.frame.wordSub },
  { value: 'note', label: T.frame.note, title: T.frame.noteSub },
];

/** 이 칸이 맡은 탭들. 하나뿐이면 이름만 */
function tabs(c: Col): HTMLElement {
  const mine = TABS.filter(t => colOf(t.value) === c);
  const [only, ...others] = mine;
  if (only && !others.length) return el('span', 'p-tab-l', only.label);
  return segmented<Tab>(mine, c.tab, openTab, 'p-tabs');
}

const HELP: Record<Tab, [IconName, string, string]> = {
  study: ['bookOpen', T.frame.helpStudy, T.frame.helpStudySub],
  word: ['languages', T.frame.helpWord, T.frame.helpWordSub],
  note: ['pen', T.frame.helpNote, T.frame.helpNoteSub],
};

export function blank(t: Tab) {
  const c = colOf(t);
  c.cur = null;
  c.stack = [];
  c.tab = t;
  last[t] = null;
  const body = frame({ tab: t, title: '' });
  const [ic, title, sub] = HELP[t];
  body.append(empty(ic, title, sub));
}

// ── 칸 둘 ──

/** 연구 칸을 하나나 둘로. 하나로 합치면 첫 칸은 그대로 두고, 둘째 칸에서 보던 것은 탭을 누르면 나온다 */
export function setTwo(on: boolean) {
  if (two === on) return;
  const was = COLS[0].tab;
  two = on;
  COLS[1].cur = null;
  COLS[1].stack = [];
  $(COLS[1].head).replaceChildren();
  $(COLS[1].body).replaceChildren();
  if (on) {
    openTab('study');
    openTab(was !== 'study' ? was : last.word || !last.note ? 'word' : 'note');
  } else {
    openTab(was);
  }
}

// ── 고정 ──

export const pinned = () => pin;

function pinButton(): HTMLButtonElement {
  const b = btn({ icon: 'pin', title: T.frame.pin, cls: 'ghost sm pin', pressed: pin, onClick: () => {
    pin = !pin;
    b.setAttribute('aria-pressed', String(pin));
    const note = $(COLS[0].head).querySelector<HTMLElement>('.p-pinned');
    if (note) note.hidden = !pin;
  } });
  return b;
}

function pinNote(): HTMLElement {
  const n = h('div', 'p-pinned', icon('pin'), el('span', '', T.frame.pinned));
  n.hidden = !pin;
  return n;
}

// ── 칸의 묶음 카드 ──

/** 접을 수 있는 묶음 카드. 접은 상태는 이름별로 기억한다 */
let cardSeq = 0;

export function card(name: string, iconName: IconName, count?: number | string, iconCls = ''): { box: HTMLElement; body: HTMLElement; head: HTMLElement } {
  const folded = new Set(getJSON<string[]>('folded', []));
  const box = el('section', 'card');
  box.dataset.sec = name;
  const head = el('button', 'card-head');
  head.append(icon(iconName, iconCls), el('span', 'card-t', name));
  if (count !== undefined && count !== '') head.append(el('span', 'badge', String(count)));
  head.append(el('span', 'grow'), icon('chevronDown', 'card-chev'));
  const body = el('div', 'card-body');
  body.id = `card-${++cardSeq}`;
  head.setAttribute('aria-controls', body.id);
  box.append(head, body);
  const setOpen = (shut: boolean) => { box.classList.toggle('folded', shut); head.setAttribute('aria-expanded', String(!shut)); };
  setOpen(folded.has(name));
  head.addEventListener('click', () => {
    const now = new Set(getJSON<string[]>('folded', []));
    const shut = !box.classList.contains('folded');
    setOpen(shut);
    if (shut) now.add(name); else now.delete(name);
    setJSON('folded', [...now]);
  });
  return { box, body, head };
}

export function jumpTo(name: string) {
  const sec = bodyOf('study').querySelector<HTMLElement>(`.card[data-sec="${CSS.escape(name)}"]`);
  if (!sec) return;
  sec.classList.remove('folded');
  sec.querySelector('.card-head')?.setAttribute('aria-expanded', 'true');
  sec.scrollIntoView({ block: 'start', behavior: 'smooth' });
}
