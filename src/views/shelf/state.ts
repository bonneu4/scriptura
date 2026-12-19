// 서재가 나눠 쓰는 것: 지금 보는 곳(책장, 자료 받기, 목차, 열람실)과 여는 함수, 선반 나누기, 읽던 곳.

import type { Info } from '../../api';
import { T } from '../../i18n';
import { KIND, SHELF, SHELF_HUE } from '../../i18n/values';
import { nav } from '../../nav';
import { S, getJSON, infoOf, setJSON, shelfRank } from '../../state';

export type Mode = { at: 'shelf' } | { at: 'fetch' } | { at: 'toc'; id: string; group: string; q: string } | { at: 'read'; id: string; key: string; group: string };

export const V = {
  mode: { at: 'shelf' } as Mode,
  /** 책장을 정리하는 중인가 */
  arranging: false,
  /** 다시 그린 뒤 포커스를 돌려줄 곳: 책 ID 와 그 칸 안의 단추 */
  refocus: null as { id: string; sel: string } | null,
};

// ── 열기 ──

/** 서재 보기를 열고 그린다(이미 열려 있으면 다시 그린다) */
function show(mode: Mode, arranging = false) {
  V.mode = mode;
  V.arranging = arranging;
  nav.showView('shelf');
}
export const openShelf = () => show({ at: 'shelf' }, V.arranging);
export const openBook = (id: string) => show({ at: 'toc', id, group: '', q: '' });
export const openRead = (id: string, key: string) => show({ at: 'read', id, key, group: '' }, V.arranging);
export const showFetch = () => show({ at: 'fetch' });

// ── 읽던 곳 ──

/** 읽던 곳: 자료 ID → 항목 */
type ReadAt = { key: string; title: string; pos: number; total: number; t: number };
export const readAts = () => getJSON<Record<string, ReadAt>>('readAt', {});
export function saveReadAt(id: string, r: ReadAt) {
  setJSON('readAt', { ...readAts(), [id]: r });
}
export function forgetReadAt(id: string) {
  const all = readAts();
  delete all[id];
  setJSON('readAt', all);
}

// ── 선반 ──

export const HUES: Record<string, string> = SHELF_HUE;
export const STUDY: string = SHELF.study;
export const OTHER: string = SHELF.other;
/** 선반 이름을 화면에: 앱이 정한 두 선반만 옮기고, 자료의 갈래와 사용자가 지은 이름은 그대로 */
export const shelfLabel = (name: string) => (name === STUDY ? T.shelf.study : name === OTHER ? T.shelf.other : name);
const KINDS: string[] = [KIND.commentary, KIND.dictionary, KIND.literature, KIND.book];

export const readable = (i: Info) => KINDS.includes(i.kind) && i.items > 0;
export const homeShelf = (i: Info) => (i.kind !== KIND.book ? STUDY : i.series || OTHER);
/** 꽂힌 선반: 사용자가 옮겼으면 그 선반 */
export const shelfOf = (i: Info) => i.shelf || homeShelf(i);

/** 선반들: 성경 연구 → 갈래 → 그 밖의 책.
 *  서재에서 차례를 정한 적이 없으면 책은 자료에 적힌 차례(series_order)로, 정한 뒤로는 서가 순서대로 꽂는다 */
export function shelves(): [string, Info[]][] {
  const by = new Map<string, Info[]>();
  for (const i of S.lib.items.filter(readable)) {
    const s = shelfOf(i);
    by.set(s, [...(by.get(s) ?? []), i]);
  }
  const arranged = S.lib.arranged;
  if (!arranged) for (const list of by.values()) list.sort((a, b) => (a.kind === KIND.book && b.kind === KIND.book ? a.series_order - b.series_order : 0));
  const first = (list: Info[]) => (arranged ? Math.min(...list.map(i => shelfRank(i.id))) : Math.min(...list.map(i => i.series_order)));
  const rank = (name: string, list: Info[]) => (name === STUDY ? -Infinity : name === OTHER ? Infinity : first(list));
  return [...by].sort((a, b) => rank(...a) - rank(...b));
}

/** 책 id 를 선반 to 의 at 번째 자리(그 선반 안 차례, 그 책을 뺀 차례)로 옮긴 서가 차례와 옮긴 선반들. 없는 선반이면 그 밖의 책 앞에 새로 둔다 */
export function moved(id: string, to: string, at: number): { order: string[]; shelf: Record<string, string> } {
  const i = infoOf(id)!;
  const sv = shelves().map(([name, list]): [string, Info[]] => [name, list.filter(x => x.id !== id)]);
  let target = sv.find(([name]) => name === to);
  if (!target) {
    target = [to, []];
    const k = sv.findIndex(([name]) => name === OTHER);
    sv.splice(k < 0 ? sv.length : k, 0, target);
  }
  target[1].splice(Math.min(at, target[1].length), 0, i);
  // 서가 순서: 서재에 없는 자료(역본 등)는 앞에 그대로, 그 뒤에 선반 차례대로
  const onShelf = sv.flatMap(([, list]) => list.map(x => x.id));
  const set = new Set(onShelf);
  const order = [...S.lib.items.filter(x => !set.has(x.id)).map(x => x.id), ...onShelf];
  const shelf = Object.fromEntries(S.lib.items.filter(x => x.shelf && x.id !== id).map(x => [x.id, x.shelf]));
  if (to !== homeShelf(i)) shelf[id] = to;
  return { order, shelf };
}
