// 책 표지.

import type { Info } from '../../api';
import { T, num } from '../../i18n';
import { el, h } from '../../ui/dom';
import { openBook, readAts, shelfHues, shelfOf } from './state';

/** size: 빈 글 = 누르면 책을 여는 표지, big = 목차 화면, mini = 이어 읽기, grab = 정리 중에 끄는 표지 */
export function cover(i: Info, size: '' | 'big' | 'mini' | 'grab' = '') {
  const hue = shelfHues().get(shelfOf(i)) ?? 'slate';
  const frame = h('span', 'c-frame', el('span', 'c-orn'));
  if (size !== 'mini') frame.append(el('span', 'c-t', i.title), el('span', 'c-n', T.shelf.entries(num(i.items))));
  const c = h(size === '' ? 'button' : 'span', `cover c-${hue}${size ? ` ${size}` : ''}${i.on ? '' : ' off'}`, frame);
  if (readAts()[i.id] && size !== 'mini') c.classList.add('reading');
  if (size === '' || size === 'grab') c.title = i.on ? i.title : T.shelf.off(i.title);
  if (size === '') c.addEventListener('click', () => openBook(i.id));
  return c;
}
