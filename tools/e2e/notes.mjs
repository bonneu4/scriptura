// 노트를 잃지 않는가: 저장, 닫으면서 저장, 앱이 죽은 뒤, 백업과 되살리기, 복구 파일. 기록과 창 자리도 본다.

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { open } from './app.mjs';
import { ok } from './report.mjs';

const VERSE = 'verse:43003016';

export async function run() {
  let app = await open('notes');
  const body = async target => (await app.call('note_get', { target }))?.body;

  // 화면에서 쓴다: 절 번호를 눌러 연구 칸을 열고, 노트 단추로
  const write = async (verse, text) => {
    await app.view('bible');
    await app.click(`.v[data-v="${verse}"] .vn`);
    await app.press('#panel', '노트 쓰기');
    await app.type('#panel .note-text', text);
  };
  await write(1, '저장을 마친 글');
  ok(await app.until(`!!document.querySelector('#panel .note-status.ok')`), '노트가 저절로 저장된다');
  await app.kill();
  app = await open('notes');
  ok(await body('verse:1001001') === '저장을 마친 글', '저장한 뒤 앱이 죽어도 노트가 남는다');

  await write(2, '저장하기 전에 닫은 글');
  await app.close();
  app = await open('notes');
  ok(await body('verse:1001002') === '저장하기 전에 닫은 글', '치자마자 창을 닫아도 저장된다');

  // 백업 → 되살리기
  await app.call('note_save', { target: VERSE, label: '', body: '백업 전 노트' });
  await app.call('user_backup', { stamp: '2026-01-01-0000-01', auto: false });
  await app.call('note_save', { target: VERSE, label: '', body: '백업 뒤 노트' });
  const backup = 'Scriptura-노트-백업-2026-01-01-0000-01.db';
  const dialog = 'dialog.dlg-restore[open]';
  ok((await app.call('backup_list')).some(b => b.name === backup), '백업 목록');
  await app.view('settings');
  ok(await app.press('#view-settings', '백업 되살리기…'), '설정의 「백업 되살리기…」');
  ok(await app.click(`${dialog} [role=radio][title="${backup}"]`), '되살리기 대화상자의 백업 목록');
  await app.shot('restore-dialog');
  await app.click(`${dialog} .dlg-foot .btn.danger`);
  ok(await app.toast('되살렸어요', 10000), '되살린 뒤 창을 다시 읽고 알린다');
  ok(await body(VERSE) === '백업 전 노트', '노트가 백업 때로 돌아갔다');
  ok((await app.call('backup_list')).some(b => b.name.includes('되살리기전')), '「되살리기 전」 백업');

  // 복구 파일, 기록, 우리말 오류
  const rescue = await app.call('note_rescue', { items: [{ what: '노트 · 요 3:16', text: '못 저장한 글' }], stamp: '2026-01-01-0000-02', when: '시험' });
  ok(existsSync(rescue) && readFileSync(rescue, 'utf8').includes('못 저장한 글'), '복구 파일');
  await app.call('log_write', { level: '오류', msg: '시험 기록' });
  const log = join(app.dir, 'logs', 'scriptura.log');
  ok(existsSync(log) && readFileSync(log, 'utf8').includes('시험 기록'), '기록 파일');
  const { error = '' } = await app.call('entry', { id: '없는자료', key: 'x', hl: null });
  ok(/[가-힣]/.test(error), `오류가 우리말: ${error}`);

  // 창 자리: 닫으면 적고, 다음에 그 자리로 연다
  await app.close();
  const geo = join(app.dir, 'window.json');
  ok(existsSync(geo), '창 자리 기록(window.json)');
  writeFileSync(geo, JSON.stringify({ ...JSON.parse(readFileSync(geo, 'utf8')), x: 140, y: 90, max: false }));
  app = await open('notes');
  const at = `[window.screenX * devicePixelRatio, window.screenY * devicePixelRatio]`;
  ok(await app.until(`(([x, y]) => Math.abs(x - 140) < 20 && Math.abs(y - 90) < 20)(${at})`), `창 자리를 되돌렸다(${(await app.js(at)).map(Math.round)})`);
  await app.close();
}
