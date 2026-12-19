// 자료 받기: 임시 서가와 내 컴퓨터의 시험 서버로 본다(새 판 받기가 옛 시험 자료 하나를 휴지통으로 옮긴다).

import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';
import { open, root, T } from './app.mjs';
import { ok } from './report.mjs';

const ITEMS = [['e2ea', '받기 시험'], ['e2eb', '틀린 파일'], ['e2ec', '새 앱 자료'], ['e2ed', '느린 자료']];

/** 시험 자료 파일들을 앱의 자료 넣기로 만든다: src1 = 네 개, src2 = e2ea 의 새 판 */
async function makeData() {
  const library = join(T, 'prep');
  for (const d of ['prep', 'src1', 'src2']) mkdirSync(join(T, d), { recursive: true });
  const app = await open('prep-app', { library });
  const make = async (id, title, made, to) => {
    const dir = join(T, 'im', `${id}-${made}`);
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, 'manifest.json'), JSON.stringify({ format: 'scriptura/1', id, kind: '사전', title, language: 'ko', source: '시험', license: '시험', made, about: `${title}의 소개 글` }));
    writeFileSync(join(dir, 'data.jsonl'), JSON.stringify({ key: 'a', title: '가', body: `${made} 판의 글` }));
    const { error } = await app.call('import_run', { dir, confirm: true, replace: true });
    if (error) throw new Error(error);
    copyFileSync(join(library, `${id}.scriptura`), join(T, to, `${id}.scriptura`));
  };
  for (const [id, title] of ITEMS) await make(id, title, '2026-01-01', 'src1');
  await make('e2ea', '받기 시험', '2026-02-01', 'src2');
  await app.close();
}

/** 목록 하나(catalog. 없으면 500)와 올린 파일들을 주는 서버. 느린 자료는 조금씩 보낸다(그만두기 시험) */
async function serve() {
  const site = { catalog: null, url: '', close: () => { server.close(); server.closeAllConnections(); } };
  const server = createServer((req, res) => {
    if (req.url === '/catalog.json') {
      if (!site.catalog) res.writeHead(500);
      res.end(site.catalog ? JSON.stringify(site.catalog) : undefined);
      return;
    }
    const [, dir, name = ''] = req.url.split('/');
    const path = join(T, dir, name);
    if (!existsSync(path)) { res.writeHead(404); res.end(); return; }
    const body = readFileSync(path);
    if (!name.startsWith('e2ed')) { res.end(body); return; }
    res.writeHead(200, { 'content-length': body.length });
    const step = Math.ceil(body.length / 100);
    let at = 0;
    const t = setInterval(() => { res.write(body.subarray(at, at += step)); if (at >= body.length) { clearInterval(t); res.end(); } }, 100);
    res.on('close', () => clearInterval(t));
  });
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  site.url = `http://127.0.0.1:${server.address().port}`;
  return site;
}

/** tools/catalog.mjs 로 올릴 파일과 목록을 만든다. 하나는 체크섬이 틀리고, 하나는 새 앱이 필요하다 */
function catalog(site, out, src, extra = []) {
  const r = spawnSync(process.execPath, [join(root, 'tools', 'catalog.mjs'), join(T, out), '--from', join(T, src), '--base', `${site.url}/${out}/`, ...extra], { encoding: 'utf8' });
  ok(r.status === 0, `목록 도구(${out}) ${r.stderr}`);
  const list = JSON.parse(readFileSync(join(T, out, 'catalog.json'), 'utf8'));
  list.items.find(i => i.id === 'e2eb').sha256 = '0'.repeat(64);
  list.items.find(i => i.id === 'e2ec').app = '99.0.0';
  return list;
}

export async function run() {
  await makeData();
  const site = await serve();
  const before = catalog(site, 'cat1', 'src1');
  const after = catalog(site, 'cat2', 'src2', ['--prev', join(T, 'cat1', 'catalog.json')]);

  const library = join(T, 'dl');
  mkdirSync(library);
  const files = () => readdirSync(library).sort().join(',');
  const app = await open('dl-app', { library, env: { SCRIPTURA_CATALOG: `${site.url}/catalog.json` } });
  const card = id => `.fcard[data-id="${id}"]`;
  const state = (id, text) => app.until(`(document.querySelector('${card(id)} .fc-act')?.textContent ?? '').includes(${JSON.stringify(text)})`);

  ok(await app.press('#view-bible', '자료 받기'), '빈 서가의 성경 화면에 「자료 받기」');
  ok(await app.until(`!!document.querySelector('.fetch-list .notice.bad')`), '목록을 받지 못하면 안내');
  await app.shot('fetch-offline');
  site.catalog = before;
  await app.press('.fetch-list', '다시');
  ok(await app.until(`document.querySelectorAll('.fcard').length === ${ITEMS.length}`), '「다시」로 목록 네 개');
  ok(await state('e2ea', '받기'), '새 자료는 「받기」');
  ok(await state('e2ec', '앱을 새 판으로'), '새 앱이 필요한 자료');
  for (const theme of ['light', 'sepia', 'dark']) {
    await app.js(`document.documentElement.dataset.theme = ${JSON.stringify(theme)}`);
    await app.shot(`${theme}-fetch`);
  }

  await app.press(card('e2ea'), '받기');
  ok(await app.toast('받았어요: 받기 시험'), '받았다는 알림');
  ok(await state('e2ea', '받았어요'), '카드가 「받았어요」');
  ok(files() === 'e2ea.scriptura', `서가에 그 파일만: ${files()}`);
  const made = async () => (await app.call('library')).items.find(i => i.id === 'e2ea')?.made;
  ok(await made() === '2026-01-01', '서가에 들어갔다');

  await app.press(card('e2eb'), '받기');
  ok(await app.toast('목록과 달라요'), '틀린 파일은 우리말 오류');
  ok(files() === 'e2ea.scriptura', `틀린 파일은 남지 않는다: ${files()}`);

  await app.press(card('e2ed'), '받기');
  ok(await app.until(`document.querySelector('${card('e2ed')} progress')?.value > 0`), '받는 중 막대');
  await app.shot('fetch-progress');
  await app.press(card('e2ed'), '그만');
  ok(await app.until(`document.querySelector('${card('e2ed')} .fc-act')?.textContent === '받기'`), '그만두면 「받기」로');
  ok(files() === 'e2ea.scriptura', `그만둔 조각은 남지 않는다: ${files()}`);

  site.catalog = after;
  await app.click('#view-shelf .bar .btn[aria-label="서재로"]');
  ok(await app.until(`!!document.querySelector('.cover')`), '받은 책이 서재에 꽂혔다');
  await app.shot('fetch-shelf');
  await app.press('#view-shelf .bar', '자료 받기');
  ok(await app.press(card('e2ea'), '새 판 받기'), '새 판이 나오면 「새 판 받기」');
  await app.press('dialog[open] .dlg-foot', '새 판 받기');
  ok(await state('e2ea', '받았어요'), '새 판을 받았다');
  ok(await made() === '2026-02-01', '서가의 것이 새 판');
  ok(files() === 'e2ea.scriptura', `옛 파일은 서가에서 빠졌다: ${files()}`);
  await app.close();
  site.close();
}
