import { beforeEach, describe, expect, it, vi } from 'vitest';

const rescue = vi.hoisted(() => vi.fn(async (_cmd: string, _args: unknown): Promise<unknown> => '복구.md'));
vi.mock('./api', () => ({ call: rescue }));

import { Autosave, dropEdit, flushEdits } from './autosave';
import { hasUnsaved, unsavedText } from './unsaved';

/** 손으로 끝내는 저장: 부른 차례대로 ok 나 no 를 부른다 */
function disk() {
  const calls: { text: string; ok: () => void; no: (e: string) => void }[] = [];
  let stored = '';
  return {
    calls,
    get stored() { return stored; },
    write: (text: string) => new Promise<void>((ok, no) => calls.push({ text, ok: () => { stored = text; ok(); }, no })),
  };
}

function box(d: ReturnType<typeof disk>, o: { key?: string; saved?: string; text?: string | undefined } = {}) {
  const b = { text: o.text ?? o.saved ?? '', log: [] as string[] };
  const auto = new Autosave<void>({
    key: o.key ?? 'note:a', what: '노트', delay: 400, saved: o.saved ?? '',
    read: () => b.text,
    write: d.write,
    editing: () => b.log.push('고치는 중'),
    done: t => b.log.push(`저장: ${t}`),
    unchanged: () => b.log.push('그대로'),
    failed: (e, path) => b.log.push(path ? `복구: ${path}` : `실패: ${e}`),
  });
  return Object.assign(b, { auto, type(t: string) { b.text = t; auto.edit(); } });
}

const settle = () => vi.advanceTimersByTimeAsync(0);

beforeEach(() => {
  vi.useFakeTimers();
  for (const k of ['note:a', 'note:b']) dropEdit(k);
  rescue.mockClear();
});

describe('Autosave', () => {
  it('치다 멈추면 마지막 글만 한 번 저장한다', async () => {
    const d = disk(), b = box(d);
    b.type('가');
    await vi.advanceTimersByTimeAsync(300);
    b.type('가나');
    await vi.advanceTimersByTimeAsync(399);
    expect(d.calls).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(1);
    expect(d.calls.map(c => c.text)).toEqual(['가나']);
    expect(hasUnsaved()).toBe(true);
    d.calls[0]!.ok();
    await settle();
    expect(hasUnsaved()).toBe(false);
    expect(b.log).toEqual(['고치는 중', '저장: 가나']);
  });

  it('저장하는 동안 또 고치면 앞 저장이 끝난 뒤에 저장한다', async () => {
    const d = disk(), b = box(d);
    b.type('가');
    void b.auto.save();
    await settle();
    b.type('가나');
    void b.auto.save();
    await settle();
    expect(d.calls).toHaveLength(1);
    d.calls[0]!.ok();
    await settle();
    expect(d.calls.map(c => c.text)).toEqual(['가', '가나']);
    expect(hasUnsaved()).toBe(true);
    d.calls[1]!.ok();
    await settle();
    expect(d.stored).toBe('가나');
    expect(hasUnsaved()).toBe(false);
  });

  it('고쳤다가 되돌리면 저장하지 않는다', async () => {
    const d = disk(), b = box(d, { saved: '가' });
    b.type('가나');
    b.type('가');
    await flushEdits();
    expect(d.calls).toHaveLength(0);
    expect(hasUnsaved()).toBe(false);
    expect(b.log).toEqual(['고치는 중', '그대로']);
  });

  it('실패하면 복구 파일에 남기고 다음 flushEdits 에서 다시 저장한다', async () => {
    const d = disk(), b = box(d);
    b.type('가');
    void b.auto.save();
    await settle();
    d.calls[0]!.no('디스크가 가득 찼어요');
    await settle();
    expect(b.log).toEqual(['고치는 중', '실패: 디스크가 가득 찼어요', '복구: 복구.md']);
    expect(rescue.mock.calls[0]?.[1]).toMatchObject({ items: [{ what: '노트', text: '가' }] });
    expect(unsavedText('note:a')).toBe('가');
    const flushed = flushEdits();
    await settle();
    d.calls[1]!.ok();
    await flushed;
    expect(d.stored).toBe('가');
    expect(hasUnsaved()).toBe(false);
  });

  it('flushEdits 는 이미 하던 저장도 기다린다', async () => {
    const d = disk(), b = box(d);
    b.type('가');
    void b.auto.save();
    await settle();
    let done = false;
    const flushed = flushEdits().then(() => { done = true; });
    await settle();
    expect(done).toBe(false);
    d.calls[0]!.ok();
    await flushed;
    expect(hasUnsaved()).toBe(false);
  });

  it('다시 그린 칸이 저장하지 못한 글을 이어받고, 옛 칸의 글이 새 글을 덮지 않는다', async () => {
    const d = disk(), old = box(d);
    old.type('쓰던 글');
    void old.auto.save();
    await settle();
    d.calls[0]!.no('잠김');
    await settle();
    // 화면을 다시 그렸다: 저장된 글은 비어 있지만 쓰던 글부터 보인다
    const now = box(d, { saved: '', text: unsavedText('note:a') });
    now.type('쓰던 글에 더 씀');
    const flushed = flushEdits();
    await settle();
    expect(d.calls.slice(1).map(c => c.text)).toEqual(['쓰던 글에 더 씀']);
    d.calls[1]!.ok();
    await flushed;
    await flushEdits();
    await vi.advanceTimersByTimeAsync(1000);
    expect(d.calls).toHaveLength(2);
    expect(d.stored).toBe('쓰던 글에 더 씀');
  });

  it('뺀 글은 더 저장하지 않는다', async () => {
    const d = disk(), b = box(d);
    b.type('가');
    dropEdit('note:a');
    await vi.advanceTimersByTimeAsync(1000);
    await flushEdits();
    expect(d.calls).toHaveLength(0);
    expect(hasUnsaved()).toBe(false);
  });

  it('여러 글을 함께 저장하고, 하나가 실패해도 나머지는 저장한다', async () => {
    const d = disk(), a = box(d), b = box(d, { key: 'note:b' });
    a.type('가');
    b.type('나');
    const flushed = flushEdits();
    await settle();
    d.calls[0]!.no('실패');
    d.calls[1]!.ok();
    await flushed;
    expect(unsavedText('note:a')).toBe('가');
    expect(unsavedText('note:b')).toBeUndefined();
  });
});
