// 화면 언어. 글은 언어마다 한 파일(원본 ko.ts)에 두고 지금 언어의 것이 T. 바꾸면 창을 다시 읽으므로 T 는 시작할 때 정한다.
// 언어를 더하려면 Lang, LANGS, 문구 파일, 코어의 lang.rs 에 더한다. 자료의 글은 옮기지 않는다(자료에 적힌 값은 values.ts).
// localStorage 'lang': ko | en. 없으면 운영체제 언어가 ko 면 ko, 아니면 en.

import { ko } from './ko';
import { en } from './en';
import type { Book } from '../api';
import { KIND } from './values';

export type Lang = 'ko' | 'en';
export type Messages = typeof ko;

/** 고를 수 있는 언어. 이름은 그 언어 자체로 적는다 */
export const LANGS: { value: Lang; label: string }[] = [{ value: 'ko', label: '한국어' }, { value: 'en', label: 'English' }];

function initial(): Lang {
  const saved = localStorage.getItem('lang');
  if (saved === 'ko' || saved === 'en') return saved;
  return navigator.language.toLowerCase().startsWith('ko') ? 'ko' : 'en';
}

const current: Lang = initial();

export const lang = (): Lang => current;

/** 언어를 저장한다(적용은 창을 다시 읽은 뒤) */
export const saveLang = (l: Lang) => localStorage.setItem('lang', l);

export const T: Messages = current === 'en' ? en : ko;

export const locale = () => (current === 'en' ? 'en-US' : 'ko-KR');

export const num = (n: number) => n.toLocaleString(locale());

export const bookName = (b: Book) => (current === 'en' ? b.en_name : b.ko_name);

/** 성구 표기에 쓰는 책 이름: 시편 23:1, Psalm 23:1 */
export const citeName = (b: Book) => (current === 'en' && b.code === 'PSA' ? 'Psalm' : bookName(b));

/** 짧은 책 이름: 요, John, 1 Cor(코어의 Book::abbr 와 같다) */
export const bookAbbr = (b: Book) => (current === 'en' ? b.en_abbr.replace(/^(\d)/, '$1 ') : b.ko_abbr);

/** 장 하나의 이름: 요한복음 3장, 시편 23편, John 3, Psalm 23(코어의 chapter_label 과 같다) */
export const chapterLabel = (b: Book, chapter: number) =>
  current === 'en' ? `${citeName(b)} ${chapter}` : `${b.ko_name} ${chapter}${b.code === 'PSA' ? '편' : '장'}`;

let langNames: { loc: string; f: Intl.DisplayNames } | undefined;
/** 모르는 언어 코드는 그대로 */
export function langName(code: string): string {
  try {
    if (langNames?.loc !== locale()) langNames = { loc: locale(), f: new Intl.DisplayNames([locale()], { type: 'language' }) };
    return langNames.f.of(code) ?? code;
  } catch { return code; }
}

/** 자료 종류(자료에 적힌 값) → 화면에 보일 이름 */
export function kindName(kind: string): string {
  const names: Record<string, string> = {
    [KIND.version]: T.kind.version, [KIND.original]: T.kind.original, [KIND.commentary]: T.kind.commentary,
    [KIND.dictionary]: T.kind.dictionary, [KIND.reference]: T.kind.reference, [KIND.literature]: T.kind.literature, [KIND.book]: T.kind.book,
  };
  return names[kind] ?? kind;
}

document.documentElement.lang = current;
