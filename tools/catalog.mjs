// 자료 받기에 올릴 파일과 목록(catalog.json)을 빈 폴더에 만든다. 자료 파일은 읽기만 한다. 올리는 것은 사람이 한다(docs/DEVELOPMENT.md).
//
//   node tools/catalog.mjs <빈 폴더> [--from <자료 폴더, 기본 data>] [--prev <지난 catalog.json>]
//                          [--tag <릴리스 이름, 기본 data-오늘>] [--app <이 자료를 읽는 가장 낮은 앱 판>] [--base <파일 주소 앞부분>]
//
// --prev 를 주면 바뀌지 않은 자료는 옛 주소를 그대로 써서 다시 올리지 않는다. 목록의 차례와 손으로 적은 소개(about)도 이어받고,
// 이번 폴더에 없는 자료는 그대로 둔다. 자료를 고쳤으면 만든 날(made)도 바꿔야 한다(앱은 made 로 새 판을 안다).

import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { DatabaseSync } from 'node:sqlite';
import { gzipSync } from 'node:zlib';

const root = join(fileURLToPath(import.meta.url), '..', '..');
const fail = msg => { console.error(msg); process.exit(1); };
const args = process.argv.slice(2);
const opt = name => {
  const i = args.indexOf(`--${name}`);
  if (i < 0) return undefined;
  const [, v] = args.splice(i, 2);
  if (v === undefined) fail(`--${name} 뒤에 값을 주세요.`);
  return v;
};
const from = opt('from') ?? join(root, 'data');
const prevFile = opt('prev');
const now = new Date();
const today = [now.getFullYear(), now.getMonth() + 1, now.getDate()].map(n => String(n).padStart(2, '0')).join('-');
const tag = opt('tag') ?? `data-${today}`;
const app = opt('app');
const base = opt('base') ?? `https://github.com/bonneu4/scriptura-data/releases/download/${tag}/`;
const out = args[0];
if (!out || args.length > 1) fail('만들 곳(빈 폴더) 하나를 주세요: node tools/catalog.mjs <빈 폴더>');
if (existsSync(out) && readdirSync(out).length) fail(`빈 폴더가 아니에요: ${out}`);

const FORMAT = 'scriptura-catalog/1';
const prev = prevFile ? JSON.parse(readFileSync(prevFile, 'utf8')) : { format: FORMAT, items: [] };
if (prev.format !== FORMAT) fail(`지난 목록의 형식을 몰라요: ${prev.format}`);
const sha = b => createHash('sha256').update(b).digest('hex');

function read(file) {
  const db = new DatabaseSync(file, { readOnly: true });
  const meta = Object.fromEntries(db.prepare('SELECT k, v FROM meta').all().map(r => [r.k, r.v]));
  const count = sql => db.prepare(sql).get().n;
  const items = ['사전', '문헌', '책'].includes(meta.kind) ? count('SELECT count(*) AS n FROM entry')
    : meta.kind === '주석' ? count('SELECT (SELECT count(*) FROM note) + (SELECT count(*) FROM intro) AS n') : 0;
  db.close();
  return { meta, items };
}

const built = new Map();
const uploads = [];
mkdirSync(out, { recursive: true });
for (const name of readdirSync(from).filter(n => n.endsWith('.scriptura')).sort()) {
  const file = join(from, name);
  const { meta, items } = read(file);
  const { id, made } = meta;
  if (!/^[a-z0-9]+$/.test(id ?? '') || !/^\d{4}-\d{2}-\d{2}$/.test(made ?? '')) fail(`${name}: id 나 만든 날(made, YYYY-MM-DD)이 잘못됐어요.`);
  if (built.has(id)) fail(`${name}: id '${id}'인 자료가 두 개예요.`);
  const raw = readFileSync(file);
  const raw_sha256 = sha(raw);
  const old = prev.items.find(i => i.id === id);
  if (old && old.made > made) fail(`${name}: 올린 판(${old.made})보다 옛 판(${made})이에요.`);
  let pack;
  if (old && old.made === made) {
    if (old.raw_sha256 !== raw_sha256) fail(`${name}: 자료가 바뀌었는데 만든 날이 그대로예요(${made}). made 를 바꿔 다시 만드세요.`);
    pack = { size: old.size, sha256: old.sha256, url: old.url };
  } else {
    const gz = gzipSync(raw, { level: 9 });
    const upload = `${id}-${made}.scriptura.gz`;
    writeFileSync(join(out, upload), gz);
    uploads.push(upload);
    pack = { size: gz.length, sha256: sha(gz), url: base + upload };
  }
  built.set(id, {
    id, title: meta.title, kind: meta.kind, language: meta.language, series: meta.series ?? '',
    about: meta.about || old?.about || '', items, made, source: meta.source, license: meta.license,
    format: meta.format, app: app ?? old?.app ?? '', ...pack, raw_sha256,
  });
}
if (!built.size) fail(`자료 파일(*.scriptura)이 없어요: ${from}`);

// 지난 목록의 차례를 지키고, 새 자료는 뒤에
const known = new Set(prev.items.map(i => i.id));
const list = [...prev.items.map(i => built.get(i.id) ?? i), ...[...built.values()].filter(i => !known.has(i.id))];
writeFileSync(join(out, 'catalog.json'), `${JSON.stringify({ format: FORMAT, items: list }, null, 2)}\n`);

console.log(`목록: ${join(out, 'catalog.json')} (${list.length}개)`);
if (uploads.length) console.log(`${base} 에 올릴 파일 ${uploads.length}개:\n  ${uploads.join('\n  ')}`);
else console.log('새로 올릴 파일은 없어요.');
const bare = list.filter(i => !i.about).map(i => i.id);
if (bare.length) console.log(`소개(about)가 빈 자료: ${bare.join(', ')}`);
