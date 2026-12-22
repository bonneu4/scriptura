// 자료와 사용자 데이터에 적힌 값. 화면 언어와 상관없이 늘 이대로 쓴다(옮기면 자료와 맞지 않는다).
// 화면에 보일 때는 kindName(index.ts) 처럼 지금 언어의 이름으로 바꾼다.

/** 자료 종류(manifest 의 kind) */
export const KIND = {
  version: '역본',
  original: '원어분석',
  commentary: '주석',
  dictionary: '사전',
  reference: '참조',
  literature: '문헌',
  book: '책',
} as const;

/** 서재 선반 이름 가운데 앱이 아는 것. 선반은 자료의 series 값이 정하고, 값이 없으면 other.
 *  study 는 영어 화면에서 이름을 옮겨 보이는 데만 쓴다(선반을 가르는 데는 쓰지 않는다) */
export const SHELF = {
  study: '성경 연구',
  other: '그 밖의 책',
} as const;

/** 선반 표지 빛깔(tokens.css 의 --cover-*, views.css 의 .c-*). 사용자 데이터에 이 이름으로 저장된다 */
export const HUE = ['umber', 'navy', 'emerald', 'wine', 'plum', 'slate'] as const;
export type Hue = (typeof HUE)[number];

/** 백업 파일 이름에 든 표지(코어의 keep.rs 가 붙인다) */
export const BACKUP_MARK = {
  auto: '-자동-',
  hand: '-백업-',
  beforeRestore: '-되살리기전-',
  beforeUpgrade: '-올리기전-',
  damaged: '-손상-',
} as const;

export const LOG_LEVEL = { error: '오류', notice: '알림' } as const;

/** 기록(logs)에만 남기는 글. 기록은 옮기지 않는다 */
export const LOG_TEXT = { unhandled: '처리하지 않은 거부', autoBackup: '자동 백업' } as const;

