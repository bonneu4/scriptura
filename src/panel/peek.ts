// 참조 미리 보기: 성구 칩을 가리키면 그 절의 본문을 쪽지로 보인다.

import { call, type PeekView } from '../api';
import { T } from '../i18n';
import { partsFrag } from '../render';
import { firstVersion, langOf } from '../state';
import { el, h } from '../ui/dom';
import { placeBy } from '../ui/overlay';

let peekBox: HTMLElement | null = null;
let peekTimer = 0;

/** 칩을 가리키면 from 부터 to 까지(앞 몇 절)를 보인다 */
export function hoverPeek(chip: HTMLElement, from: number, to: number) {
  chip.addEventListener('mouseenter', () => {
    window.clearTimeout(peekTimer);
    peekTimer = window.setTimeout(() => void showPeek(chip, from, to), 280);
  });
  chip.addEventListener('mouseleave', () => {
    window.clearTimeout(peekTimer);
    peekTimer = window.setTimeout(hidePeek, 120);
  });
  // 누르면 패널을 다시 그려 칩이 없어지므로 mouseleave 가 오지 않는다. 누를 때 바로 닫는다
  chip.addEventListener('pointerdown', hidePeek);
}

function hidePeek() {
  window.clearTimeout(peekTimer);
  peekBox?.remove();
  peekBox = null;
}

async function showPeek(chip: HTMLElement, from: number, to: number) {
  const id = firstVersion();
  if (!id || !chip.isConnected) return;
  let p: PeekView;
  try { p = await call('peek', { id, from, to }); } catch { return; }
  if (!chip.isConnected || !chip.matches(':hover')) return;
  peekBox?.remove();
  const box = el('div', 'peek');
  const t = el('p', 'peek-t');
  langOf(t, id);
  t.append(partsFrag(p.parts));
  if (p.more) t.append(' …');
  box.append(h('div', 'peek-h', el('b', '', p.label), el('span', '', T.study.peekHint)), t);
  document.body.append(box);
  const r = chip.getBoundingClientRect();
  placeBy(box, r, r.left + r.width / 2 - box.offsetWidth / 2, 8);
  peekBox = box;
}
