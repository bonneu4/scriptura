// 책 표지.

import type { Info } from '../../api';
import { T, num } from '../../i18n';
import { el, h } from '../../ui/dom';
import { openBook, readAts, shelfHues, shelfOf } from './state';

/** 표지 폭에 한 줄로 들지 않는 낱말이 있나(로마자는 한글의 반 남짓 폭). 있으면 글자를 줄여 낱말이 끊기지 않게 한다 */
const longWord = (title: string) => title.split(/\s+/).some(w => w.length - .44 * (w.match(/[!-\u024f]/g)?.length ?? 0) > 5.5);

/** size: 빈 글 = 누르면 책을 여는 표지, big = 목차 화면, mini = 이어 읽기, grab = 정리 중에 끄는 표지 */
export function cover(i: Info, size: '' | 'big' | 'mini' | 'grab' = '') {
  const hue = shelfHues().get(shelfOf(i)) ?? 'slate';
  const frame = h('span', 'c-frame', el('span', 'c-orn'));
  if (size !== 'mini') frame.append(el('span', `c-t${longWord(i.title) ? ' long' : ''}`, i.title), el('span', 'c-n', T.shelf.entries(num(i.items))));
  const c = h(size === '' ? 'button' : 'span', `cover c-${hue}${size ? ` ${size}` : ''}${i.on ? '' : ' off'}`, frame);
  if (readAts()[i.id] && size !== 'mini') c.classList.add('reading');
  if (size === '' || size === 'grab') c.title = i.on ? i.title : T.shelf.off(i.title);
  if (size === '') c.addEventListener('click', () => openBook(i.id));
  return c;
}
