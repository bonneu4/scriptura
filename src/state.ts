// 화면 상태: 책 표, 자료 서가(서재), 지금 위치, 이동 기록, 화면 설정.
// 브라우저 저장(localStorage)에는 화면 상태만 둔다. 연구 노트·모음은 사용자 데이터 파일(코어)에 있다.
//
// localStorage 열쇠는 이 파일과 화면 코드의 getJSON·flag 호출에 있다. 뜻이 코드에 드러나지 않는 것:
//   searches  지난 검색(최근 것부터, 최대 20)    recent  최근 본 곳(성구 표기, 최대 8)
//   readAt    서재에서 읽던 곳(자료 ID → 항목)
//   rescued   창을 닫을 때 저장하지 못한 글을 남긴 복구 파일(다음에 열 때 한 번 알린다)

import type { Book, Info, LibraryView } from './api';
import { emit } from './events';
import { T, bookAbbr, bookName, chapterLabel } from './i18n';
import { KIND } from './i18n/values';

/** 본문 위치. from..to = 강조할 절(이 장 안), hl = 표시할 검색어 */
export type Place = { book: number; chapter: number; from?: number | undefined; to?: number | undefined; hl?: string };

export type View = 'bible' | 'notes' | 'collect' | 'shelf' | 'settings';

export const S = {
  books: [] as Book[],
  lib: { dir: '', items: [], problems: [], arranged: false, hue: {} } as LibraryView,
  place: loadPlace(),
  back: [] as Place[],
  forward: [] as Place[],
  openVerse: null as number | null,
  view: 'bible' as View,
  /** 검색 칸이 열려 있나 */
  list: flag('list'),
};

// ── 저장 ──

export function getJSON<T>(key: string, fallback: T): T {
  try {
    const v = localStorage.getItem(key);
    return v === null ? fallback : (JSON.parse(v) as T);
  } catch {
    return fallback;
  }
}
export const setJSON = (key: string, v: unknown) => localStorage.setItem(key, JSON.stringify(v));
export function flag(key: string) { return localStorage.getItem(key) === '1'; }
export const setFlag = (key: string, on: boolean) => localStorage.setItem(key, on ? '1' : '0');

function loadPlace(): Place {
  const p = getJSON<{ book?: unknown; chapter?: unknown }>('place', {});
  if (Number.isInteger(p.book) && Number.isInteger(p.chapter)) return { book: p.book as number, chapter: p.chapter as number };
  return { book: 1, chapter: 1 };
}

// ── 책과 절 ──

/** 책 표의 책. 틀린 번호이거나 책 표를 읽지 못했으면 없다 */
export const bookOf = (n: number) => S.books[n - 1];
export const bookNameOf = (n: number) => { const b = bookOf(n); return b ? bookName(b) : ''; };
/** 장 수 표기: 50장, 150편, 50 chapters */
export const chapterCount = (b: Book, n: number | string = b.chapters) => T.state.chapters(String(n), b.code === 'PSA');
export const anchorOf = (book: number, chapter: number, verse: number) => book * 1_000_000 + chapter * 1_000 + verse;
export const split = (a: number) => ({ book: Math.floor(a / 1_000_000), chapter: Math.floor(a / 1_000) % 1_000, verse: a % 1_000 });
export const lastVerse = (book: number, chapter: number) => bookOf(book)?.verses[chapter - 1] ?? 1;

/** 앞뒤 장. 권의 끝에서는 다음 권으로 넘어가고, 창세기 앞과 계시록 뒤는 없다 */
export function adjacentChapter(book: number, chapter: number, d: 1 | -1): { book: number; chapter: number } | null {
  const here = bookOf(book);
  if (!here) return null;
  const to = chapter + d;
  if (to >= 1 && to <= here.chapters) return { book, chapter: to };
  const next = bookOf(book + d);
  return next ? { book: book + d, chapter: d < 0 ? next.chapters : 1 } : null;
}

/** "요한복음 3장", "John 3" */
export const chapterName = (book: number, chapter: number) => { const b = bookOf(book); return b ? chapterLabel(b, chapter) : ''; };
/** "3:16", "3:16-18", "3:16-4:2" */
export function cvLabel(from: number, to = from): string {
  const a = split(from), b = split(to);
  const head = `${a.chapter}:${a.verse}`;
  if (from === to) return head;
  return a.chapter === b.chapter ? `${head}-${b.verse}` : `${head}-${b.chapter}:${b.verse}`;
}

/** "요 3:16" 또는 "요 3:16-18" (영어 "John 3:16") */
export function refLabel(from: number, to = from): string {
  const bk = bookOf(split(from).book);
  return bk ? `${bookAbbr(bk)} ${cvLabel(from, to)}` : '';
}

// ── 자료 ──

/** 자료 서가를 바꾼다(넣기, 다시 읽기, 서재 정리). 본문, 위 막대, 서재가 듣고 다시 그린다 */
export function setLibrary(lib: LibraryView) {
  S.lib = lib;
  emit('library');
}

/** 본문 칸에 보일 수 있는 자료: 역본과 원어분석(원문 본문) */
export const bibles = (): Info[] => S.lib.items.filter(i => i.on && (i.kind === KIND.version || i.kind === KIND.original));
export const originals = (): Info[] => S.lib.items.filter(i => i.on && i.kind === KIND.original);
export const comments = (): Info[] => S.lib.items.filter(i => i.on && i.kind === KIND.commentary);
export const infoOf = (id: string) => S.lib.items.find(i => i.id === id);
export const titleOf = (id: string) => infoOf(id)?.title ?? id;

/** 역본(차례대로). 저장된 것 중 지금 있는 것만, 하나도 없으면 첫 역본 */
export function shownIds(): string[] {
  const have = new Set(bibles().map(b => b.id));
  const ids = getJSON<string[]>('versions', []).filter(id => have.has(id));
  return ids.length ? ids : bibles().slice(0, 1).map(b => b.id);
}

/** 첫 역본(원어분석이 아닌 것). 미리 보기, 대응 번역어, 복사에 쓴다 */
export const firstVersion = () => shownIds().find(id => infoOf(id)?.kind === KIND.version) ?? bibles().find(b => b.kind === KIND.version)?.id;

/** 검색할 역본: 고른 것이 없으면 보이는 첫 역본 */
export function searchId(): string | undefined {
  const saved = localStorage.getItem('search');
  if (saved && bibles().some(b => b.id === saved)) return saved;
  return shownIds()[0];
}

/** 자료의 언어와 쓰는 방향을 붙인다(히브리어는 오른쪽에서 왼쪽, 글꼴은 lang 으로 고른다) */
export function langOf(e: HTMLElement, id: string) {
  const info = infoOf(id);
  if (!info) return;
  e.lang = info.language;
  e.dir = info.direction === 'rtl' ? 'rtl' : 'ltr';
}

/** Strong 번호로 원어 언어를 정한다(H 히브리어, G 헬라어) */
export function langStrong(e: HTMLElement, strong: string) {
  e.lang = strong.startsWith('H') ? 'hbo' : 'grc';
  e.dir = strong.startsWith('H') ? 'rtl' : 'ltr';
}

/** Strong 번호인 키만 화면에 보인다(그 밖의 키는 자료 안의 일련번호). 세분 글자 하나가 붙을 수 있다(H1254A) */
export const isStrong = (key: string) => /^[HG][1-9]\d*[A-Z]?$/.test(key);

/** 입력이 Strong 번호(H7225, g26, H07225, h1254a)면 바른 꼴로, 아니면 null */
export function parseStrong(q: string): string | null {
  const m = q.trim().match(/^([HGhg])0*([1-9]\d*)([A-Za-z]?)$/);
  if (!m) return null;
  const [, letter = '', number = '', sub = ''] = m;
  return `${letter.toUpperCase()}${number}${sub.toUpperCase()}`;
}

/** 자료 서가 순서(서재 정리에서 정한 차례, 정하지 않았으면 한국어 먼저)로 매기는 차례 */
export function shelfRank(id: string): number {
  const i = S.lib.items.findIndex(x => x.id === id);
  return i < 0 ? S.lib.items.length : i;
}

export const byShelf = (gloss: Record<string, string>) => Object.entries(gloss).sort((a, b) => shelfRank(a[0]) - shelfRank(b[0]));

/** 좁은 창이라 검색 칸이 본문을 덮고 있는가(shell.css 의 폭과 같다) */
export const listCovers = () => S.list && window.matchMedia('(max-width: 1100px)').matches;

// ── 최근 본 곳 ──

export type Recent = { book: number; chapter: number; verse?: number | undefined };

export function pushRecent(r: Recent) {
  const list = getJSON<Recent[]>('recent', []).filter(x => !(x.book === r.book && x.chapter === r.chapter));
  list.unshift(r);
  setJSON('recent', list.slice(0, 8));
}
export const recentName = (r: Recent) => T.state.recent(chapterName(r.book, r.chapter), r.verse);
export const recents = () => getJSON<Recent[]>('recent', []).filter(r => r.chapter <= (bookOf(r.book)?.chapters ?? 0));
