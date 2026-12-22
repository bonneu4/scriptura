import { beforeEach, expect, it } from 'vitest';
import type { Info, Kind } from '../../api';
import { HUE } from '../../i18n/values';
import { S } from '../../state';
import { moved, shelfHues, shelves } from './state';

const item = (id: string, kind: Kind, o: Partial<Info> = {}): Info => ({
  id, kind, title: id, language: 'ko', direction: 'ltr', source: '', license: '', made: '', morph: '', about: '', items: 1, on: true, series: '', series_order: 0, shelf: '', ...o,
});
const look = () => shelves().map(([name, list]) => `${name}: ${list.map(i => i.id).join(' ')}`);
const arrange = (order: string[], shelf: Record<string, string>) => {
  S.lib = { ...S.lib, arranged: true, items: order.map(id => ({ ...S.lib.items.find(i => i.id === id)!, shelf: shelf[id] ?? '' })) };
};

beforeEach(() => {
  S.lib = {
    dir: '', problems: [], arranged: false, hue: {},
    items: [
      item('krv', '역본', { items: 0 }), item('jusuk', '주석', { series: '성경 연구' }), item('dic', '사전', { series: '성경 연구' }),
      item('fruit', '문헌', { series: '신앙 일반' }), item('novel', '책', { series: '문학', series_order: 3 }),
      item('b2', '책', { series: '설교', series_order: 2 }), item('b1', '책', { series: '설교', series_order: 1 }),
      item('loose', '문헌'), item('etc', '책'), item('empty', '책', { items: 0 }),
    ],
  };
});

it('선반은 종류가 아니라 자료의 series 가 정한다. 값이 없으면 종류와 상관없이 그 밖의 책이 맨 뒤', () => {
  expect(look()).toEqual(['성경 연구: jusuk dic', '신앙 일반: fruit', '설교: b1 b2', '문학: novel', '그 밖의 책: loose etc']);
});

it('같은 선반 안에서 옮긴다. 서재에 없는 자료는 차례를 지킨다', () => {
  const m = moved('dic', '성경 연구', 0);
  expect(m).toEqual({ order: ['krv', 'empty', 'dic', 'jusuk', 'fruit', 'b1', 'b2', 'novel', 'loose', 'etc'], shelf: {} });
  arrange(m.order, m.shelf);
  expect(look()[0]).toBe('성경 연구: dic jusuk');
});

it('다른 선반으로 옮기고, 원래 선반으로 되돌리면 옮긴 표시가 없어진다', () => {
  const away = moved('etc', '설교', 1);
  expect(away.shelf).toEqual({ etc: '설교' });
  arrange(away.order, away.shelf);
  expect(look()).toEqual(['성경 연구: jusuk dic', '신앙 일반: fruit', '설교: b1 etc b2', '문학: novel', '그 밖의 책: loose']);
  expect(moved('etc', '그 밖의 책', Infinity).shelf).toEqual({});
});

it('새 선반은 그 밖의 책 앞에 생긴다', () => {
  const m = moved('b1', '읽는 중', Infinity);
  arrange(m.order, m.shelf);
  expect(look()).toEqual(['성경 연구: jusuk dic', '신앙 일반: fruit', '설교: b2', '문학: novel', '읽는 중: b1', '그 밖의 책: loose etc']);
});

it('선반 색: 같은 선반이면 늘 같은 색이고, 선반이 여럿이어도 겹치지 않는다', () => {
  const a = shelfHues();
  expect(shelfHues()).toEqual(a);
  const colors = [...a.values()];
  expect(colors).toHaveLength(5);
  expect(new Set(colors).size).toBe(5);
  expect(colors.every(c => HUE.includes(c))).toBe(true);
});

it('선반 색: 사용자가 고른 색이 먼저고, 모르는 색 이름은 기본 색을 쓴다', () => {
  const base = shelfHues();
  const other = HUE.find(h => h !== base.get('문학'))!;
  S.lib = { ...S.lib, hue: { 문학: other, 설교: 'nope' } };
  const h = shelfHues();
  expect(h.get('문학')).toBe(other);
  expect(HUE.includes(h.get('설교')!)).toBe(true);
  expect(new Set(h.values()).size).toBe(5);
});

it('선반 색: 선반이 색 수보다 많으면 겹쳐도 모두 색이 있다', () => {
  S.lib = { ...S.lib, items: Array.from({ length: 9 }, (_, n) => item(`s${n}`, '책', { series: `선반${n}` })) };
  const h = shelfHues();
  expect(h.size).toBe(9);
  expect([...h.values()].every(c => HUE.includes(c))).toBe(true);
});
