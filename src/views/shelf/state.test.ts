import { beforeEach, expect, it } from 'vitest';
import type { Info, Kind } from '../../api';
import { S } from '../../state';
import { moved, shelves } from './state';

const item = (id: string, kind: Kind, o: Partial<Info> = {}): Info => ({
  id, kind, title: id, language: 'ko', direction: 'ltr', source: '', license: '', made: '', morph: '', about: '', items: 1, on: true, series: '', series_order: 0, shelf: '', ...o,
});
const look = () => shelves().map(([name, list]) => `${name}: ${list.map(i => i.id).join(' ')}`);
const arrange = (order: string[], shelf: Record<string, string>) => {
  S.lib = { ...S.lib, arranged: true, items: order.map(id => ({ ...S.lib.items.find(i => i.id === id)!, shelf: shelf[id] ?? '' })) };
};

beforeEach(() => {
  S.lib = {
    dir: '', problems: [], arranged: false,
    items: [
      item('krv', '역본', { items: 0 }), item('jusuk', '주석'), item('dic', '사전'),
      item('b2', '책', { series: '설교', series_order: 2 }), item('b1', '책', { series: '설교', series_order: 1 }),
      item('etc', '책'), item('empty', '책', { items: 0 }),
    ],
  };
});

it('성경 연구가 맨 앞, 그 밖의 책이 맨 뒤. 갈래 안은 자료에 적힌 차례', () => {
  expect(look()).toEqual(['성경 연구: jusuk dic', '설교: b1 b2', '그 밖의 책: etc']);
});

it('같은 선반 안에서 옮긴다. 서재에 없는 자료는 차례를 지킨다', () => {
  const m = moved('dic', '성경 연구', 0);
  expect(m).toEqual({ order: ['krv', 'empty', 'dic', 'jusuk', 'b1', 'b2', 'etc'], shelf: {} });
  arrange(m.order, m.shelf);
  expect(look()[0]).toBe('성경 연구: dic jusuk');
});

it('다른 선반으로 옮기고, 원래 선반으로 되돌리면 옮긴 표시가 없어진다', () => {
  const away = moved('etc', '설교', 1);
  expect(away.shelf).toEqual({ etc: '설교' });
  arrange(away.order, away.shelf);
  expect(look()).toEqual(['성경 연구: jusuk dic', '설교: b1 etc b2']);
  expect(moved('etc', '그 밖의 책', Infinity).shelf).toEqual({});
});

it('새 선반은 그 밖의 책 앞에 생긴다', () => {
  const m = moved('b1', '읽는 중', Infinity);
  arrange(m.order, m.shelf);
  expect(look()).toEqual(['성경 연구: jusuk dic', '설교: b2', '읽는 중: b1', '그 밖의 책: etc']);
});
