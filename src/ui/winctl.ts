// 창 틀: 기본 제목표시줄이 없어(tauri.conf.json decorations=false) 창 단추와 창 끌기를 화면이 맡는다.
// 위 막대와 화면·칸 머리의 빈 곳을 끌면 창을 옮기고 두 번 누르면 최대화한다. 닫기는 main.ts 의 onCloseRequested 가 저장한 뒤 닫는다.

import { getCurrentWindow } from '@tauri-apps/api/window';
import { el, btn } from './dom';
import { icon } from './icons';
import { T } from '../i18n';

const DRAG = '.topbar, .bar, .colhead, .p-top';
const NO_DRAG = 'button, input, select, textarea, a, label, [contenteditable], [role="button"], .cmd, .no-drag';

export function initWindowControls() {
  const win = getCurrentWindow();
  const max = btn({ icon: 'winMax', title: T.win.maximize, cls: 'wc', onClick: () => void win.toggleMaximize() });
  const box = el('div', 'winctl');
  box.append(
    btn({ icon: 'winMin', title: T.win.minimize, cls: 'wc', onClick: () => void win.minimize() }),
    max,
    btn({ icon: 'winClose', title: T.win.close, cls: 'wc wc-close', onClick: () => void win.close() }),
  );
  document.body.append(box);

  const paint = async () => {
    const on = await win.isMaximized().catch(() => false);
    max.replaceChildren(icon(on ? 'winRestore' : 'winMax'));
    max.title = on ? T.win.restore : T.win.maximize;
    max.setAttribute('aria-label', max.title);
    document.documentElement.classList.toggle('maximized', on);
  };
  void paint();
  void win.onResized(() => void paint()).catch(() => {});

  document.addEventListener('mousedown', e => {
    if (e.button !== 0) return;
    const t = e.target as HTMLElement;
    if (!t.closest(DRAG) || t.closest(NO_DRAG)) return;
    if (e.detail === 2) void win.toggleMaximize();
    else void win.startDragging();
  });
}
