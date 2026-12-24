// 서재: 책장 → 책 목차 → 열람실. 사전·문헌·서재의 책·주석을 책처럼 읽는다. 자료 받기(fetch.ts)와 정리도 여기서 한다.
// 책장은 manifest 의 series 마다 선반 하나(주석·사전·문헌·책 모두). series 가 없으면 「그 밖의 책」. 종류로 선반을 짐작하지 않는다.
// 정리에서 다른 선반으로 옮기면 그 선반에 꽂는다(서재 설정, 사용자 데이터 파일). 역본·원어분석·참조는 서재에 꽂지 않는다.
// 선반 표지 색은 이름 표 없이 이름에서 정하고(shelf/state.ts shelfHues), 사용자가 정리에서 바꿀 수 있다.
// 차례와 앞뒤 항목은 코어가 정한다(toc, toc_read). 읽던 곳은 화면 상태라 localStorage 'readAt' 에 둔다.
// 나머지는 views/shelf/ 에 있다: 책장(cases), 정리(arrange), 목차(toc), 열람실(read), 나눠 쓰는 상태와 여는 함수(state).

import { on } from '../events';
import { S, infoOf } from '../state';
import { $ } from '../ui/dom';
import { openList, renderFetch } from './fetch';
import { renderShelf } from './shelf/cases';
import { renderRead } from './shelf/read';
import { openShelf, showFetch, V } from './shelf/state';
import { renderToc } from './shelf/toc';

export function renderShelfView() {
  const v = $('view-shelf');
  if ((V.mode.at === 'toc' || V.mode.at === 'read') && !infoOf(V.mode.id)) V.mode = { at: 'shelf' };
  const mode = V.mode;
  v.dataset.at = mode.at;
  if (mode.at === 'toc') renderToc(v, mode);
  else if (mode.at === 'read') void renderRead(v, mode);
  else if (mode.at === 'fetch') renderFetch(v, openShelf);
  else renderShelf(v);
}
on('library', () => { if (S.view === 'shelf') renderShelfView(); });

/** 자료 받기 화면을 열고 목록을 받는다 */
export function openFetch() {
  showFetch();
  void openList();
}
