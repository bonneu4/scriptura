// DOM 도우미. 화면은 모두 이것으로 짓는다(HTML 글을 받아 넣지 않는다).

import { icon, type IconName } from './icons';
import { T, locale } from '../i18n';

export const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;

/** 요소 하나. 단추는 type=button 으로 만든다(양식 안에서 저절로 제출하지 않게) */
export function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls = '', txt = ''): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (e instanceof HTMLButtonElement) e.type = 'button';
  if (cls) e.className = cls;
  if (txt) e.textContent = txt;
  return e;
}

export function h<K extends keyof HTMLElementTagNameMap>(tag: K, cls: string, ...kids: (Node | string | null | undefined | false)[]): HTMLElementTagNameMap[K] {
  const e = el(tag, cls);
  for (const k of kids) if (k !== null && k !== undefined && k !== false) e.append(k);
  return e;
}

export type BtnOpts = {
  icon?: IconName;
  /** 단추 글. 없으면 아이콘 단추(정사각). 빈 글('')이면 글 칸만 두고 나중에 채운다 */
  text?: string | undefined;
  /** 마우스를 올리면 보일 설명. 단축키는 key 로 */
  title?: string | undefined;
  key?: string;
  /** 모양: btn 에 더할 클래스(primary, secondary, ghost, danger, sm …) */
  cls?: string;
  onClick?: (e: MouseEvent) => void;
  pressed?: boolean;
  disabled?: boolean;
};

/** 단추 하나. 모양은 styles/components.css 의 .btn */
export function btn(o: BtnOpts): HTMLButtonElement {
  const hasText = o.text !== undefined;
  const b = el('button', `btn${hasText ? '' : ' icon'}${o.cls ? ` ${o.cls}` : ''}`);
  if (o.icon) b.append(icon(o.icon));
  if (hasText) b.append(el('span', 'btn-t', o.text));
  const tip = [o.title, o.key ? `(${o.key})` : ''].filter(Boolean).join(' ');
  if (tip) b.title = tip;
  if (!hasText && o.title) b.setAttribute('aria-label', o.title);
  if (o.pressed !== undefined) b.setAttribute('aria-pressed', String(o.pressed));
  if (o.disabled) b.disabled = true;
  if (o.onClick) b.addEventListener('click', o.onClick);
  return b;
}

export function setLabel(b: HTMLElement, text: string) {
  const t = b.querySelector('.btn-t');
  if (t) t.textContent = text;
}

/** 바로 고치는 제목 칸(모음). Enter 나 칸을 떠나면 onChange */
export function titleInput(value: string, label: string, onChange: (v: string) => void): HTMLInputElement {
  const t = el('input', 'doc-title-in');
  t.value = value;
  t.spellcheck = false;
  t.setAttribute('aria-label', label);
  t.addEventListener('keydown', e => { if (e.key === 'Enter') t.blur(); });
  t.addEventListener('change', () => onChange(t.value));
  return t;
}

export function select(options: { value: string; label: string }[], value: string, onChange: (v: string) => void, title = ''): HTMLSelectElement {
  const s = el('select', 'select');
  if (title) s.title = title;
  for (const o of options) {
    const opt = el('option', '', o.label);
    opt.value = o.value;
    opt.selected = o.value === value;
    s.append(opt);
  }
  s.addEventListener('change', () => onChange(s.value));
  return s;
}

/** 목록 + 글로 나눈 화면(노트, 모음): 왼쪽 목록 칸(머리 top, 목록 list), 오른쪽 글 칸 doc */
export function splitView(id: string, top?: HTMLElement): { split: HTMLElement; list: HTMLElement; doc: HTMLElement } {
  const list = el('div', 'list-items');
  list.id = `${id}-list`;
  const doc = el('div', 'doc');
  doc.id = `${id}-doc`;
  const col = h('div', 'list-col', top ?? null, list);
  return { split: h('div', 'split', col, doc), list, doc };
}

/** 불러오는 중 표시: delay 가 지나도 안 끝나면 target 에 .loading 을 붙인다(빨리 끝나면 깜박이지 않게). 돌려준 함수로 끝낸다.
 *  같은 칸에 다시 부르면 앞의 것은 물러난다(늦게 끝나도 새 표시를 건드리지 않는다) */
export function busy(target: HTMLElement, delay = 200): () => void {
  window.clearTimeout(busyTimer.get(target));
  const t = window.setTimeout(() => { target.classList.add('loading'); target.setAttribute('aria-busy', 'true'); }, delay);
  busyTimer.set(target, t);
  return () => {
    if (busyTimer.get(target) !== t) return;
    busyTimer.delete(target);
    window.clearTimeout(t);
    target.classList.remove('loading');
    target.removeAttribute('aria-busy');
  };
}
const busyTimer = new WeakMap<HTMLElement, number>();

/** 잠깐 멈추면 한 번 부른다(칠 때마다 찾거나 저장하지 않게). now() = 기다리지 않고 바로(기다리는 것이 있을 때만) */
export function debounce(f: () => void, ms: number): { run: () => void; now: () => void } {
  let timer = 0;
  return {
    run() { window.clearTimeout(timer); timer = window.setTimeout(() => { timer = 0; f(); }, ms); },
    now() { if (!timer) return; window.clearTimeout(timer); timer = 0; f(); },
  };
}

const ARROW_KEYS: Record<string, IconName> = { Up: 'arrowUp', Down: 'arrowDown', Left: 'arrowLeft', Right: 'arrowRight' };

/** 단축키 표시. 화살표 키는 'Up', 'Down', 'Left', 'Right' 로 쓴다 */
export function kbd(...keys: string[]): DocumentFragment {
  const f = document.createDocumentFragment();
  for (const k of keys) {
    const a = ARROW_KEYS[k];
    const b = el('kbd', a ? 'kbd-ic' : '', a ? '' : k);
    if (a) { b.append(icon(a)); b.setAttribute('aria-label', T.dom.arrows[k] ?? k); }
    f.append(b);
  }
  return f;
}

export function segmented<T extends string>(items: { value: T; label: string; count?: string; title?: string }[], value: T, onPick: (v: T) => void, cls = ''): HTMLElement {
  // 하나를 고르는 묶음(radiogroup). Tab 으로는 고른 것 하나에만 들어가고, 화살표로 옮겨 고른다
  const box = el('div', `seg${cls ? ` ${cls}` : ''}`);
  box.setAttribute('role', 'radiogroup');
  const pick = (b: HTMLElement, v: T) => {
    for (const x of box.children) {
      x.setAttribute('aria-checked', String(x === b));
      (x as HTMLElement).tabIndex = x === b ? 0 : -1;
    }
    onPick(v);
  };
  for (const it of items) {
    const b = el('button');
    b.setAttribute('role', 'radio');
    b.setAttribute('aria-checked', String(it.value === value));
    b.tabIndex = it.value === value ? 0 : -1;
    if (it.title) b.title = it.title;
    b.append(el('span', '', it.label));
    if (it.count) b.append(el('span', 'n', it.count));
    b.addEventListener('click', () => pick(b, it.value));
    b.addEventListener('keydown', e => {
      const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
      if (!d) return;
      e.preventDefault();
      e.stopPropagation();
      const bs = [...box.children] as HTMLElement[];
      const i = (bs.indexOf(b) + d + bs.length) % bs.length;
      const to = bs[i], item = items[i];
      if (!to || !item) return;
      to.focus();
      pick(to, item.value);
    });
    box.append(b);
  }
  return box;
}

export function toggle(on: boolean, label: string, onChange: (on: boolean) => void): HTMLButtonElement {
  const s = el('button', 'switch');
  s.setAttribute('role', 'switch');
  s.setAttribute('aria-checked', String(on));
  s.setAttribute('aria-label', label);
  s.title = on ? T.dom.turnOff : T.dom.turnOn;
  s.addEventListener('click', () => {
    const now = s.getAttribute('aria-checked') !== 'true';
    s.setAttribute('aria-checked', String(now));
    s.title = now ? T.dom.turnOff : T.dom.turnOn;
    onChange(now);
  });
  return s;
}

export function empty(iconName: IconName, title: string, sub = '', action?: HTMLElement): HTMLElement {
  const box = el('div', 'empty');
  const ic = el('div', 'empty-ic');
  ic.append(icon(iconName));
  box.append(ic, el('p', 'empty-t', title));
  if (sub) box.append(el('p', 'empty-s', sub));
  if (action) box.append(action);
  return box;
}

export function field(placeholder: string, iconName?: IconName, cls = ''): { box: HTMLElement; input: HTMLInputElement } {
  const box = el('label', `field${cls ? ` ${cls}` : ''}`);
  if (iconName) box.append(icon(iconName));
  const input = el('input');
  input.type = 'text';
  input.spellcheck = false;
  input.placeholder = placeholder;
  input.setAttribute('aria-label', placeholder);
  box.append(input);
  return { box, input };
}

/** 지역 시각: 파일 이름(20261201-103015)과 사람이 읽을 시각 */
export function stampNow(): { stamp: string; when: string } {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, '0');
  return {
    stamp: `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`,
    when: d.toLocaleString(locale(), { dateStyle: 'long', timeStyle: 'short' }),
  };
}

export const timeText = (ms: number) => new Date(ms).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' });

/** 오늘이면 시각만, 아니면 날짜만 */
export function shortTime(ms: number): string {
  const d = new Date(ms);
  const now = new Date();
  if (d.toDateString() === now.toDateString()) return d.toLocaleTimeString(locale(), { hour: 'numeric', minute: '2-digit' });
  return d.toLocaleDateString(locale(), { month: 'long', day: 'numeric' });
}
