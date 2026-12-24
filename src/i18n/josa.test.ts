import { expect, it } from 'vitest';
import { josa, withJosa } from './josa';

it('한글은 받침으로 고른다', () => {
  expect(['떡', '물', '보리'].map(w => withJosa(w, '을/를'))).toEqual(['떡을', '물을', '보리를']);
  expect(['떡', '물', '보리'].map(w => josa(w, '으로/로'))).toEqual(['으로', '로', '로']);
});

it('숫자는 읽는 소리로 고른다', () => {
  expect(['요 3:15', '요 3:16', '요 3:10', '시 100', '0'].map(w => josa(w, '을/를'))).toEqual(['를', '을', '을', '을', '을']);
  expect(['3:1', '3:7', '3:8', '3:3', '3:2'].map(w => josa(w, '으로/로'))).toEqual(['로', '로', '로', '으로', '로']);
});

it('끝의 따옴표와 괄호는 건너뛴다', () => {
  expect(josa("'떡'", '이/가')).toBe('이');
  expect(josa('「보리」', '은/는')).toBe('는');
});

it('영문은 받침 없는 것으로 본다', () => {
  expect(josa('John', '을/를')).toBe('를');
  expect(josa('', '과/와')).toBe('와');
});
