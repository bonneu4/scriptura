// 모음에 담기. 담기 단추는 본문의 동작 막대, 연구 칸, 노트, 주석 카드, 크게 보기에 있다.
// 글자를 골라 두고 누르면 그 부분만 인용으로 담는다. 모음 화면은 views/collect.ts.

import { call, type AddReq } from './api';
import { flushEdits } from './autosave';
import { emit } from './events';
import { T, num } from './i18n';
import { nav } from './nav';
import { S } from './state';
import { btn } from './ui/dom';
import { fail, toast } from './ui/overlay';

/** 모음에 담고 알린다(모음 화면이 보이면 거기 그려지므로 따로 알리지 않는다). 돌려주는 값 = 담았는가 */
export async function collectAdd(req: AddReq): Promise<boolean> {
  await flushEdits();
  try {
    const r = await call('collect_add', { req });
    const quoted = Boolean('quote' in req && req.quote);
    emit('collection');
    if (S.view !== 'collect') toast(T.collect.added(r.title, quoted), { icon: 'bookmarkPlus', action: { label: T.collect.show, run: () => nav.showView('collect') } });
    return true;
  } catch (e) {
    fail(e);
    return false;
  }
}

/** 여러 개를 차례대로 담고 한 번만 알린다. 돌려주는 값 = 모두 담았는가 */
export async function collectMany(reqs: AddReq[]): Promise<boolean> {
  await flushEdits();
  let n = 0, title = '';
  try {
    for (const req of reqs) { title = (await call('collect_add', { req })).title; n++; }
  } catch (e) {
    fail(e, n ? T.collect.stopped(n) : undefined);
  }
  if (n) {
    emit('collection');
    if (n === reqs.length) toast(T.collect.addedMany(title, num(n)), { icon: 'bookmarkPlus', action: { label: T.collect.show, run: () => nav.showView('collect') } });
  }
  return n === reqs.length;
}

/** 글자를 골라 두었으면(scope 안에서) 그 글자를 인용으로 담는 요청 */
export function withQuote(scope: HTMLElement, make: (q: string | null) => AddReq): AddReq {
  const s = window.getSelection();
  let q: string | null = null;
  if (s && !s.isCollapsed && scope.contains(s.anchorNode) && scope.contains(s.focusNode)) q = s.toString().trim() || null;
  return make(q);
}

/** "담기" 단추. 글자를 골라 두고 누르면 그 부분만 인용으로 담는다. text 를 주면 글이 있는 단추 */
export function collectBtn(scope: () => HTMLElement, make: (q: string | null) => AddReq, text?: string): HTMLButtonElement {
  const b = btn({ icon: 'bookmarkPlus', text, title: T.collect.add, cls: text ? 'sm secondary' : 'ghost sm' });
  // 누를 때 고른 글자가 풀리지 않게 한다
  b.addEventListener('pointerdown', e => e.preventDefault());
  b.addEventListener('click', () => void collectAdd(withQuote(scope(), make)));
  return b;
}
