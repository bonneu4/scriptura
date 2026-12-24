// 저절로 저장되는 글 칸(노트, 모음의 내 글). 치다 잠깐 멈추면 저장하고, 칸을 떠나면 바로 저장한다.
// 한 칸의 저장은 하나씩 차례로 한다(늦게 끝난 앞 저장이 새 글을 덮지 않게). 실패한 글은 복구 파일에 남기고 다음 flushEdits 에서 다시 저장한다.
// 같은 글(key)을 새 칸이 이어받으면(다시 그렸을 때) 저장하지 못한 글은 새 칸이 맡고, 옛 칸은 더 저장하지 않는다.

import { forgetUnsaved, markDirty, markSaved, rescueUnsaved } from './unsaved';

export type AutosaveOpts<R> = {
  /** 어느 글인가(note:<대상>, memo:<조각 ID>)와 복구 파일에 적을 이름 */
  key: string;
  what: string;
  /** 마지막으로 친 뒤 저장하기까지(밀리초) */
  delay: number;
  /** 저장돼 있는 글. 칸의 글(read)이 이것과 다르면 저장하지 못한 글을 이어받은 것이다 */
  saved: string;
  read: () => string;
  write: (text: string) => Promise<R>;
  /** 저장한 뒤 처음 쳤다 */
  editing?: () => void;
  done?: (text: string, r: R) => void;
  /** 고쳤다가 저장하기 전에 되돌려서 저장할 것이 없다 */
  unchanged?: (text: string) => void;
  /** 저장하지 못했다. 복구 파일에 남긴 뒤 그 경로로 한 번 더 부른다 */
  failed: (e: unknown, rescued: string | null) => void;
};

/** 저장을 기다리는 칸(글마다 하나)과 지금 하는 저장 */
const pending = new Map<string, { save: () => Promise<void>; stop: () => void }>();
const running = new Set<Promise<void>>();

export class Autosave<R> {
  private saved: string;
  private timer = 0;
  private writing: Promise<void> | null = null;
  /** 저장한 뒤로 글을 쳤는가 */
  private touched = false;

  constructor(private o: AutosaveOpts<R>) {
    this.saved = o.saved;
    if (o.read() !== this.saved) this.edit();
  }

  /** 글을 쳤다 */
  edit() {
    markDirty(this.o.key, this.o.what, this.o.read());
    if (!this.touched) { this.touched = true; this.o.editing?.(); }
    const before = pending.get(this.o.key);
    if (before !== this) { before?.stop(); pending.set(this.o.key, this); }
    this.stop();
    this.timer = window.setTimeout(() => void this.save(), this.o.delay);
  }

  /** 다른 칸에서 저장한 글 */
  adopt(text: string) { this.saved = text; }

  /** 기다리는 저장을 그만둔다 */
  stop() { window.clearTimeout(this.timer); }

  /** 지금 저장한다(바뀐 것이 없으면 하지 않는다) */
  async save() {
    this.stop();
    if (pending.get(this.o.key) === this) pending.delete(this.o.key);
    // 앞의 저장이 끝난 뒤에 저장한 글과 견준다(저장하는 동안 되돌린 글도 놓치지 않게)
    while (this.writing) await this.writing;
    const text = this.o.read();
    if (text === this.saved) {
      if (!this.touched) return;
      this.touched = false;
      markSaved(this.o.key, text);
      this.o.unchanged?.(text);
      return;
    }
    const p = this.write(text);
    this.writing = p;
    running.add(p);
    try { await p; } finally { running.delete(p); this.writing = null; }
  }

  private async write(text: string) {
    this.touched = false;
    let r: R;
    try {
      r = await this.o.write(text);
    } catch (e) {
      // 그 사이 새 칸이 이어받았으면 그 칸이 저장한다
      if (!pending.has(this.o.key)) pending.set(this.o.key, this);
      this.o.failed(e, null);
      void rescueUnsaved().then(p => { if (p && this.o.read() === text) this.o.failed(e, p); }, () => {});
      return;
    }
    this.saved = text;
    markSaved(this.o.key, text);
    this.o.done?.(text, r);
  }
}

/** 저장하지 않은 글을 모두 저장하고, 하던 저장도 끝나기를 기다린다. 실패해도 던지지 않는다(남은 글은 hasUnsaved 로 안다) */
export async function flushEdits() {
  await Promise.all([...pending.values()].map(a => a.save()));
  await Promise.all(running);
}

/** 글이 없어졌다(모음에서 뺐다): 더 저장하지 않는다 */
export function dropEdit(key: string) {
  pending.get(key)?.stop();
  pending.delete(key);
  forgetUnsaved(key);
}
