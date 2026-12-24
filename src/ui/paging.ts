// 목록 부품: "더 보기" 단추와 늦게 온 응답 버리기.

import { el } from './dom';
import { T, num } from '../i18n';

/** "더 보기" 단추. set(보인 수, 모두)로 남은 수를 알리고 다 보이면 숨는다. 누르면 onMore(불러오는 동안 누를 수 없다) */
export class Pager {
  readonly btn = el('button', 'more-btn');
  shown = 0;
  total = 0;

  /** count = 남은 수를 적는 말(T.paging.verses 등) */
  constructor(private count: (n: string) => string, onMore: () => unknown) {
    this.btn.hidden = true;
    this.btn.addEventListener('click', async () => {
      this.btn.disabled = true;
      try { await onMore(); } finally { this.btn.disabled = false; }
    });
  }

  set(shown: number, total: number) {
    this.shown = shown;
    this.total = total;
    this.btn.hidden = shown >= total;
    this.btn.textContent = T.paging.more(this.count(num(total - shown)));
  }
}

/** 늦게 온 응답 버리기. const turn = newest(); … const fresh = turn(); await …; if (!fresh()) return;
 *  turn() 을 부를 때마다 앞에서 받은 fresh() 는 false 가 된다 */
export function newest(): () => () => boolean {
  let n = 0;
  return () => {
    const mine = ++n;
    return () => mine === n;
  };
}
