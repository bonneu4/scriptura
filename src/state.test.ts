import { readFileSync } from 'node:fs';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Book } from './api';

/** Rust 쪽(crates/core/tests/shared.rs)과 함께 보는 사례 */
const cases = JSON.parse(readFileSync('crates/core/tests/shared.json', 'utf8')) as {
  books: Omit<Book, 'verses'>[];
  spans: { from: number; to: number; ko: string; en: string }[];
  chapters: { book: number; chapter: number; ko: string; en: string }[];
  strong: { good: string[]; bad: string[] };
};

/** 화면 언어는 불러올 때 정해지므로 언어마다 새로 불러온다 */
async function load(lang: 'ko' | 'en', stored: Record<string, unknown> = {}) {
  vi.resetModules();
  localStorage.clear();
  localStorage.setItem('lang', lang);
  for (const [k, v] of Object.entries(stored)) localStorage.setItem(k, JSON.stringify(v));
  const m = await import('./state');
  for (const b of cases.books) m.S.books[b.num - 1] = { ...b, verses: [] };
  return m;
}

beforeEach(() => localStorage.clear());

describe.each(['ko', 'en'] as const)('표기(%s)', lang => {
  it('성구와 장 이름이 코어와 같다', async () => {
    const { refLabel, chapterName } = await load(lang);
    for (const s of cases.spans) expect(refLabel(s.from, s.to)).toBe(s[lang]);
    for (const c of cases.chapters) expect(chapterName(c.book, c.chapter)).toBe(c[lang]);
  });
});

it('Strong 번호인지 코어와 똑같이 본다', async () => {
  const { isStrong } = await load('ko');
  for (const s of cases.strong.good) expect(isStrong(s), s).toBe(true);
  for (const s of cases.strong.bad) expect(isStrong(s), s).toBe(false);
});

it('입력한 Strong 번호를 바른 꼴로 바꾼다', async () => {
  const { parseStrong } = await load('ko');
  expect(['h7225', ' G26 ', 'H07225', 'h1254a'].map(parseStrong)).toEqual(['H7225', 'G26', 'H7225', 'H1254A']);
  expect(['H', 'H0', '26', 'G26 사랑', 'H1254AB'].map(parseStrong)).toEqual([null, null, null, null, null]);
});

it('앞뒤 장: 권의 끝을 넘고, 성경의 처음과 끝에서 멈춘다', async () => {
  const { adjacentChapter } = await load('ko');
  expect(adjacentChapter(43, 3, 1)).toEqual({ book: 43, chapter: 4 });
  expect(adjacentChapter(1, 50, 1)).toEqual({ book: 2, chapter: 1 });
  expect(adjacentChapter(2, 1, -1)).toEqual({ book: 1, chapter: 50 });
  expect(adjacentChapter(1, 1, -1)).toBeNull();
  expect(adjacentChapter(66, 22, 1)).toBeNull();
});

it('절 ID 를 만들고 나눈다', async () => {
  const { anchorOf, split } = await load('ko');
  expect(anchorOf(43, 3, 16)).toBe(43003016);
  expect(split(19119176)).toEqual({ book: 19, chapter: 119, verse: 176 });
});

it('저장된 위치가 깨졌으면 창세기 1장에서 연다', async () => {
  expect((await load('ko', { place: { book: 43, chapter: 3 } })).S.place).toEqual({ book: 43, chapter: 3 });
  expect((await load('ko', { place: { book: '43' } })).S.place).toEqual({ book: 1, chapter: 1 });
});

it('최근 본 곳: 같은 장은 하나만, 최대 8', async () => {
  const { pushRecent, recents } = await load('ko');
  for (let c = 1; c <= 10; c++) pushRecent({ book: 43, chapter: c });
  pushRecent({ book: 43, chapter: 5, verse: 2 });
  const got = recents();
  expect(got).toHaveLength(8);
  expect(got[0]).toEqual({ book: 43, chapter: 5, verse: 2 });
  expect(got.filter(r => r.chapter === 5)).toHaveLength(1);
});
