// 다른 화면이나 칸을 여는 일. 화면끼리 서로 가져오면 순환이 생기므로 여는 일은 여기로 부르고, 몸통은 main.ts 가 시작할 때 잇는다.
// 화면 쪽에서 부르는 것만 둔다(위 막대와 입력 칸은 화면들을 바로 가져온다).

import type { AddReq, Block, EntryView, Hit } from './api';
import type { Mode } from './panel/frame';
import type { Place, View } from './state';

/** 가운데에서 크게 읽는 글. id = 그림이 담긴 자료, add = 모음에 담을 때 보낼 것 */
export type Doc = { title: string; source: string; sub?: string | undefined; blocks: Block[]; id?: string; add?: (quote: string | null) => AddReq };

export type Nav = {
  showView: (v: View) => void;
  /** 연구 칸에 무엇을 열 때: 설정 화면이면 성경 화면으로 돌아가 연구 칸을 보인다 */
  revealPanel: () => void;
  /** 검색 칸을 열고 닫는다. focus = 열 때 결과(없으면 위 입력 칸)로 포커스 */
  setList: (open: boolean, focus?: boolean) => void;

  // 본문
  go: (p: Place, record?: boolean) => void;
  goAnchor: (from: number, to?: number) => void;
  /** 글 속 링크("ref:…", "item:…")를 따라간다. mode = 자료 항목을 연구 칸에 여는 방법 */
  followLink: (link: string, mode?: Mode) => void;
  /** 연구 칸에서 앞뒤 절로 옮겼을 때 본문도 따라간다 */
  followVerse: (anchor: number) => void;
  openDoc: (d: Doc) => void;
  /** 검색 결과의 index 째로 가고, 본문 머리에 앞뒤 결과 단추를 보인다 */
  setHitNav: (query: string, hits: Hit[], index: number) => void;

  // 연구 칸
  showVerse: (anchor: number) => void;
  showEntry: (e: EntryView) => void;
  openEntry: (id: string, key: string) => Promise<void>;

  // 검색 칸, 노트, 서재
  runStrong: (strong: string) => Promise<void>;
  openNotesTag: (tag: string) => void;
  openFetch: () => void;
};

export const nav = {} as Nav;

export const setNav = (n: Nav) => { Object.assign(nav, n); };
