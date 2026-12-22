// 떠 있는 것들: 팝오버(단추 아래에 붙는 판), 알림(toast), 대화상자.
// 팝오버와 대화상자는 열린 동안 Tab 이 그 안에서만 돌고, 닫으면 연 단추로 포커스를 되돌린다.

import { el, btn } from './dom';
import { icon, type IconName } from './icons';
import { call } from '../api';
import { T } from '../i18n';
import { LOG_LEVEL } from '../i18n/values';

/** 떠 있는 상자를 r 아래에(자리가 없으면 위에) gap 만큼 띄워 놓는다. left 는 창 안으로 당긴다 */
export function placeBy(box: HTMLElement, r: DOMRect, left: number, gap: number) {
  box.style.left = `${Math.max(8, Math.min(left, window.innerWidth - box.offsetWidth - 8))}px`;
  const below = r.bottom + gap + box.offsetHeight < window.innerHeight;
  box.style.top = `${below ? r.bottom + gap : r.top - box.offsetHeight - gap}px`;
}

type Pop = { el: HTMLElement; anchor: HTMLElement; close: () => void };
let current: Pop | null = null;

export type PopOpts = {
  /** 단추의 왼쪽(start)이나 오른쪽(end)에 맞춘다 */
  align?: 'start' | 'end';
  cls?: string;
  label?: string;
  role?: 'dialog' | 'menu';
};

const FOCUSABLE = 'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])';

/** root 안에서 포커스를 받을 수 있는 것들(보이는 것만) */
export const focusables = (root: HTMLElement) =>
  [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(x => x.offsetParent !== null || x === document.activeElement);

/** Tab · Shift+Tab 이 root 안에서만 돌게 한다(keydown 에서 부른다) */
export function trapTab(e: KeyboardEvent, root: HTMLElement) {
  if (e.key !== 'Tab') return;
  const f = focusables(root);
  const first = f[0], last = f.at(-1);
  if (!first || !last) { e.preventDefault(); return; }
  const at = document.activeElement as HTMLElement | null;
  if (e.shiftKey && (at === first || !root.contains(at))) { e.preventDefault(); last.focus(); }
  else if (!e.shiftKey && (at === last || !root.contains(at))) { e.preventDefault(); first.focus(); }
}

/** 단추 아래에 판을 연다. 같은 단추로 다시 누르면 닫는다. 밖을 누르거나 Esc 로 닫는다 */
export function popover(anchor: HTMLElement, content: HTMLElement, o: PopOpts = {}) {
  if (current && current.anchor === anchor) { current.close(); return; }
  current?.close();
  const box = el('div', `popover${o.cls ? ` ${o.cls}` : ''}`);
  box.setAttribute('role', o.role ?? 'dialog');
  if (o.label) box.setAttribute('aria-label', o.label);
  box.append(content);
  document.body.append(box);
  // 여는 쪽이 포커스를 옮기지 않았으면 판의 첫 것으로
  requestAnimationFrame(() => { if (box.isConnected && !box.contains(document.activeElement)) focusables(box)[0]?.focus(); });
  const place = () => {
    const r = anchor.getBoundingClientRect();
    const w = box.offsetWidth;
    let left = o.align === 'end' ? r.right - w : r.left;
    left = Math.max(8, Math.min(left, window.innerWidth - w - 8));
    box.style.left = `${left}px`;
    box.style.top = `${r.bottom + 6}px`;
    box.style.maxHeight = `${window.innerHeight - r.bottom - 18}px`;
  };
  place();
  anchor.setAttribute('aria-expanded', 'true');
  const outside = (e: PointerEvent) => {
    const t = e.target as Node;
    if (!box.contains(t) && !anchor.contains(t)) close();
  };
  const key = (e: KeyboardEvent) => {
    if (e.key === 'Escape') { e.stopPropagation(); e.preventDefault(); close(); }
    else if (box.contains(document.activeElement)) trapTab(e, box);
  };
  const close = () => {
    if (!box.isConnected) return;
    // 판 안에 포커스가 있었으면(고르거나 Esc 로 닫을 때) 연 단추로 되돌린다. 밖을 눌러 닫으면 누른 곳에 둔다
    const inside = box.contains(document.activeElement) || document.activeElement === document.body;
    box.remove();
    if (inside && anchor.isConnected) anchor.focus({ preventScroll: true });
    anchor.setAttribute('aria-expanded', 'false');
    document.removeEventListener('pointerdown', outside, true);
    document.removeEventListener('keydown', key, true);
    window.removeEventListener('resize', close);
    if (current?.el === box) current = null;
  };
  setTimeout(() => document.addEventListener('pointerdown', outside, true));
  document.addEventListener('keydown', key, true);
  window.addEventListener('resize', close);
  current = { el: box, anchor, close };
}

/** 메뉴 한 줄. confirm 을 주면 첫 번째 누름에 그 글로 바뀌고 두 번째 누름에 한다(지우기).
 *  swatch = 아이콘 대신 표지 색 점(views.css 의 .c-<이름>), on = 지금 고른 줄 */
export type MenuItem = { icon?: IconName; swatch?: string; on?: boolean; text: string; run: () => void; danger?: boolean; confirm?: string };

export function menu(anchor: HTMLElement, items: MenuItem[]) {
  const box = el('div', 'menu');
  box.addEventListener('keydown', e => {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const bs = [...box.querySelectorAll<HTMLElement>('.menu-i')];
    const i = bs.indexOf(document.activeElement as HTMLElement);
    bs[(i + (e.key === 'ArrowDown' ? 1 : -1) + bs.length) % bs.length]?.focus();
  });
  for (const it of items) {
    const b = el('button', `menu-i${it.danger ? ' danger' : ''}`);
    b.setAttribute('role', 'menuitem');
    const t = el('span', '', it.text);
    b.append(it.swatch ? el('i', `swatch c-${it.swatch}`) : icon(it.icon!), t);
    if (it.on) { b.setAttribute('aria-current', 'true'); b.append(icon('check', 'menu-on')); }
    let armed = !it.confirm;
    b.addEventListener('click', () => {
      if (!armed) { armed = true; t.textContent = it.confirm!; return; }
      closePopover();
      it.run();
    });
    box.append(b);
  }
  popover(anchor, box, { align: 'end', role: 'menu' });
}

export function closePopover() {
  current?.close();
}

export const popoverOpen = () => current !== null;

// ── 알림 ──

let toastTimer = 0;
/** 흐려지는 시간(components.css 의 .toast transition)보다 조금 길게 */
const TOAST_OUT = 350;

/** 화면 아래에 잠깐 알린다. action = 단추 하나(예: 모음 보기) */
export function toast(msg: string, o: { action?: { label: string; run: () => void }; icon?: IconName; bad?: boolean } = {}) {
  document.querySelector('.toast')?.remove();
  window.clearTimeout(toastTimer);
  const t = el('div', `toast${o.bad ? ' bad' : ''}`);
  t.setAttribute('role', 'status');
  t.append(icon(o.icon ?? (o.bad ? 'alert' : 'check')), el('span', 'toast-t', msg));
  if (o.action) {
    const a = o.action;
    t.append(btn({ text: a.label, cls: 'sm', onClick: () => { t.remove(); a.run(); } }));
  }
  document.body.append(t);
  // 움직임을 줄인 설정에서는 transitionend 가 오지 않으므로 시간으로 지운다
  const hideIn = (ms: number) => {
    toastTimer = window.setTimeout(() => {
      t.classList.add('out');
      toastTimer = window.setTimeout(() => t.remove(), TOAST_OUT);
    }, ms);
  };
  hideIn(o.bad ? 6000 : 3200);
  t.addEventListener('mouseenter', () => { window.clearTimeout(toastTimer); t.classList.remove('out'); });
  t.addEventListener('mouseleave', () => hideIn(2000));
}

/** 실패 알림(.catch(fail)). what = 무엇을 못 했는지(예: '글을 불러오지 못했어요'). 기록(logs)에도 남긴다 */
export const fail = (e: unknown, what?: string) => {
  const msg = what ? `${what}: ${e}` : String(e);
  void call('log_write', { level: LOG_LEVEL.notice, msg }).catch(() => {});
  toast(msg, { bad: true });
};

export async function copyText(text: string, done: string) {
  try {
    await navigator.clipboard.writeText(text);
    toast(done, { icon: 'copy' });
  } catch (e) {
    toast(T.overlay.copyFailed(String(e)), { bad: true });
  }
}

// ── 대화상자 ──

/** 대화상자를 연다. body 안의 단추로 닫으려면 돌려준 close 를 부른다.
 *  canClose 가 false 를 돌려주는 동안은 닫기 단추·Esc·바깥 누르기로 닫히지 않는다(예: 자료를 넣는 중) */
export function dialog(title: string, body: HTMLElement, o: { sub?: string; cls?: string; actions?: HTMLElement[]; onClose?: () => void; canClose?: () => boolean } = {}) {
  const d = el('dialog', `dlg${o.cls ? ` ${o.cls}` : ''}`);
  const head = el('div', 'dlg-head');
  const titles = el('div', 'dlg-titles');
  titles.append(el('h2', 'dlg-title', title));
  if (o.sub) titles.append(el('p', 'dlg-sub', o.sub));
  const may = () => o.canClose?.() ?? true;
  const close = () => { if (may()) d.close(); };
  d.addEventListener('cancel', e => { if (!may()) e.preventDefault(); });
  head.append(titles, btn({ icon: 'x', title: T.overlay.close, cls: 'ghost sm', onClick: close }));
  d.append(head, body);
  if (o.actions?.length) {
    const foot = el('div', 'dlg-foot');
    foot.append(...o.actions);
    d.append(foot);
  }
  d.addEventListener('close', () => { d.remove(); o.onClose?.(); });
  d.addEventListener('click', e => { if (e.target === d) close(); });
  document.body.append(d);
  d.showModal();
  return { el: d, close };
}

export const dialogOpen = () => document.querySelector('dialog[open]') !== null;
