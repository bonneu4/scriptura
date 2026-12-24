import { readFileSync } from 'node:fs';
import { beforeAll, expect, it, vi } from 'vitest';

type Args = { item?: number; body?: string };
/** 모음 하나에 내 글 하나. full = 저장할 때마다 실패한다 */
const db = vi.hoisted(() => ({ body: '저장된 글', full: false, saves: [] as string[] }));
vi.mock('../api', () => ({
  call: async (cmd: string, args?: Args) => {
    if (cmd === 'collect_list') return { current: 1, list: [{ id: 1, title: '설교', count: 1, updated: 1 }] };
    if (cmd === 'collect_items') return [{ id: 7, kind: 'memo', label: '내 글', preview: '', body: db.body }];
    if (cmd === 'collect_memo') {
      if (db.full) throw '디스크가 가득 찼어요';
      db.body = args!.body!;
      db.saves.push(db.body);
      return null;
    }
    if (cmd === 'note_rescue') return '복구.md';
    return null;
  },
}));

import { renderCollect } from './collect';

const area = () => document.querySelector<HTMLTextAreaElement>('.it-memo')!;
const type = (text: string) => { area().value = text; area().dispatchEvent(new Event('input')); };
const wait = (ms: number) => new Promise(r => setTimeout(r, ms));

beforeAll(() => {
  const html = readFileSync('index.html', 'utf8');
  document.body.innerHTML = html.slice(html.indexOf('<body>') + 6, html.indexOf('</body>')).replace(/<script[\s\S]*?<\/script>/g, '');
});

it('저장하지 못한 내 글은 모음을 다시 그려도 남고, 저장할 수 있게 되면 저장된다', async () => {
  await renderCollect();
  expect(area().value).toBe('저장된 글');
  db.full = true;
  type('새로 쓴 긴 글');
  area().dispatchEvent(new Event('blur'));
  await wait(20);
  await renderCollect();
  expect(area().value).toBe('새로 쓴 긴 글');
  db.full = false;
  area().dispatchEvent(new Event('blur'));
  await wait(20);
  expect(db.saves).toEqual(['새로 쓴 긴 글']);
  await renderCollect();
  expect(area().value).toBe('새로 쓴 긴 글');
});
