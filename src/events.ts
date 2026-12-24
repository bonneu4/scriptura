// 바뀐 것을 알린다. 바꾼 쪽은 누가 다시 그리는지 모르고, 그리는 쪽이 듣는다(화면끼리 서로 가져오지 않게).
// 알린 자리에서 바로 차례대로 부른다: emit 이 끝나면 다시 그리기를 시작한 뒤다.

import type { Hit } from './api';

type Events = {
  /** 자료 서가(S.lib)가 바뀌었다 */
  library: [];
  /** 노트를 저장했다. flipped = 생기거나 없어졌다 */
  note: [target: string, flipped: boolean];
  /** 모음이나 모음의 조각이 바뀌었다 */
  collection: [];
  /** 본문의 위치, 이동 기록, 원어 보기가 바뀌었다 */
  place: [];
  /** 본문이 검색 결과의 index 째로 옮겼다 */
  hit: [hits: Hit[], index: number];
};

const listeners: { [K in keyof Events]: ((...args: Events[K]) => void)[] } = { library: [], note: [], collection: [], place: [], hit: [] };

export function on<K extends keyof Events>(kind: K, f: (...args: Events[K]) => void) {
  listeners[kind].push(f);
}

export function emit<K extends keyof Events>(kind: K, ...args: Events[K]) {
  for (const f of listeners[kind]) f(...args);
}
