// 아직 저장하지 못한 글(노트, 모음의 내 글). 고치면 적고, 저장하면 지운다(autosave.ts 가 부른다).
// 저장에 실패하거나 창을 닫을 때 남은 글이 있으면 보관 폴더의 복구 폴더에 마크다운으로 남긴다(note_rescue).
// 복구 파일은 앱을 띄운 때마다 하나: 남길 때마다 남은 글 전부로 덮어쓴다.

import { call } from './api';
import { stampNow } from './ui/dom';

/** 열쇠(노트는 note:<대상>, 내 글은 memo:<항목 ID>) → 무엇의 글인지와 지금 글 */
const dirty = new Map<string, { what: string; text: string }>();
const session = stampNow();

export function markDirty(key: string, what: string, text: string) {
  dirty.set(key, { what, text });
}

/** 저장했다: 저장한 글이 지금 글과 같으면 잊는다(저장하는 동안 또 고쳤으면 남긴다) */
export function markSaved(key: string, text: string) {
  if (dirty.get(key)?.text === text) dirty.delete(key);
}

export const hasUnsaved = () => dirty.size > 0;

/** 저장하지 못한 글. 같은 글을 다시 열 때 저장된 글 대신 이것부터 보인다 */
export const unsavedText = (key: string): string | undefined => dirty.get(key)?.text;

export const forgetUnsaved = (key: string) => { dirty.delete(key); };

/** 남은 글을 복구 파일에 쓴다. 돌려주는 값 = 파일 경로(남은 글이 없으면 null). closing = 창을 닫거나 다시 읽으며 남김(다음에 열 때 알린다) */
export async function rescueUnsaved(closing = false): Promise<string | null> {
  if (!dirty.size) return null;
  const path = await call('note_rescue', { items: [...dirty.values()], stamp: session.stamp, when: stampNow().when });
  if (closing) localStorage.setItem('rescued', path);
  return path;
}

/** 지난번에 남긴 복구 파일(한 번만 알린다) */
export function takeRescued(): string | null {
  const p = localStorage.getItem('rescued');
  localStorage.removeItem('rescued');
  return p;
}
