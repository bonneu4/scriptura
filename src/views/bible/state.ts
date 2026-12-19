// 성경 보기가 나눠 쓰는 상태: 고른 절, 지금 그린 장, 크게 보기로 덮은 본문, 본문 머리의 단추.

import type { ChapterView } from '../../api';
import { $ } from '../../ui/dom';
import { flag, originals } from '../../state';

export const scroller = () => $('bible-scroll');
export const reader = () => $('reader');

export const B = {
  /** 원어 보기(사용자가 켠 것). 실제로 쓰는지는 자료가 있는지에 달렸다(ilOn) */
  interlinear: flag('interlinear'),
  /** 고른 절(이 장 안)과 Shift 로 넓힐 때의 기준 절 */
  sel: null as { from: number; to: number } | null,
  anchorVerse: null as number | null,
  /** 지금 그린 장과 그 줄의 자료들 */
  view: null as ChapterView | null,
  cols: [] as string[],
  /** 장 머리의 절·주석·노트 수 칸 */
  metaEl: null as HTMLElement | null,
  /** 크게 보기로 덮은 본문. stale = 덮인 동안 다른 장을 읽었다(닫을 때 되돌리지 않고 새로 그린다) */
  saved: null as { nodes: Node[]; scroll: number; stale?: boolean } | null,
  /** 다른 화면에 있는 동안 본문 모양이 바뀌었다(성경 화면으로 돌아올 때 새로 그린다) */
  stale: false,
  /** 본문 머리의 단추들(initBible 이 만든다). 뒤로·앞으로, 원어 단추는 위 막대에 있다(shell.ts 의 top) */
  ui: null as unknown as {
    passage: HTMLButtonElement; vers: HTMLButtonElement; hits: HTMLElement;
  },
};

export const ilOn = () => B.interlinear && originals().length > 0;
