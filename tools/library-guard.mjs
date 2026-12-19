// 자료 서가 지키기: 되살릴 수 없는 자료 파일(.scriptura, data/salvage)이 깨지거나 없어지지 않았는지 보고, 다른 곳에 사본을 둔다.
// 앱 밖 도구다(앱은 자료를 읽기만 한다). 자료 파일은 읽기만 한다. Node 24 내장 기능만 쓴다.
//
//   node tools/library-guard.mjs                 지난번 체크섬과 견준다(바뀐 것, 없어진 것, 새 것)
//   node tools/library-guard.mjs --save          견준 뒤 지금 체크섬을 기록한다(자료를 넣거나 바꾼 뒤)
//   node tools/library-guard.mjs --copy <폴더>    <폴더>에 사본을 맞춘다(다르거나 없는 파일만 복사하고 체크섬으로 확인한다)
//
// 자료 서가와 보관 폴더는 앱과 같은 자리(tools/paths.mjs). 체크섬 기록: <보관 폴더>/자료 점검/체크섬.json
// 끝 코드: 0 = 모두 같음, 1 = 바뀌거나 없어진 파일이 있음, 2 = 잘못 부름

import { createHash } from 'node:crypto';
import { createReadStream, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync, copyFileSync, renameSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { dataDir, keepDir, libraryDir } from './paths.mjs';

const library = libraryDir();
const salvage = join(dataDir(), 'salvage');

const keep = await keepDir();
const record = join(keep, '자료 점검', '체크섬.json');

const args = process.argv.slice(2);
const save = args.includes('--save');
const ci = args.indexOf('--copy');
const copyTo = ci >= 0 ? args[ci + 1] : null;
if ((ci >= 0 && !copyTo) || args.some((a, i) => a.startsWith('--') && !['--save', '--copy'].includes(a)) || args.filter(a => !a.startsWith('--')).length > (copyTo ? 1 : 0)) {
  console.error('사용법: node tools/library-guard.mjs [--save] [--copy <폴더>]');
  process.exit(2);
}

/** 지킬 파일들: 이름(묶음/상대 경로) → 실제 경로 */
function files() {
  const out = new Map();
  if (!existsSync(library)) {
    console.error(`자료 서가가 없어요: ${library}`);
    process.exit(2);
  }
  for (const f of readdirSync(library)) if (f.endsWith('.scriptura')) out.set(`library/${f}`, join(library, f));
  const walk = dir => {
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      const p = join(dir, e.name);
      if (e.isDirectory()) walk(p);
      else out.set(`salvage/${relative(salvage, p).replaceAll('\\', '/')}`, p);
    }
  };
  if (existsSync(salvage)) walk(salvage);
  return out;
}

const sha = path => new Promise((ok, bad) => {
  const h = createHash('sha256');
  createReadStream(path).on('data', d => h.update(d)).on('end', () => ok(h.digest('hex'))).on('error', bad);
});

const now = new Map();
const list = files();
let bytes = 0;
const t = Date.now();
for (const [name, path] of list) {
  const size = statSync(path).size;
  bytes += size;
  now.set(name, { size, sha: await sha(path) });
}
console.log(`파일 ${now.size}개, ${(bytes / 1024 ** 3).toFixed(2)}GB 확인 (${((Date.now() - t) / 1000).toFixed(1)}초)`);

let bad = false;
const before = existsSync(record) ? new Map(Object.entries(JSON.parse(readFileSync(record, 'utf8')).files)) : null;
if (!before) console.log(`지난 기록이 없어요(${record}). --save 로 기록해 주세요.`);
else {
  const changed = [...now].filter(([n, v]) => before.has(n) && before.get(n).sha !== v.sha).map(([n]) => n);
  const missing = [...before.keys()].filter(n => !now.has(n));
  const added = [...now.keys()].filter(n => !before.has(n));
  for (const [label, names] of [['바뀐 파일', changed], ['없어진 파일', missing], ['새 파일', added]]) {
    if (!names.length) continue;
    console.log(`${label} ${names.length}개`);
    for (const n of names) console.log(`  ${n}`);
  }
  bad = changed.length > 0 || missing.length > 0;
  if (!changed.length && !missing.length && !added.length) console.log('지난 기록과 모두 같아요.');
  else if (bad) console.log('자료를 일부러 바꾸거나 지운 게 아니면 사본에서 되살려 주세요. 일부러 한 것이면 --save 로 새로 기록해요.');
}

if (save) {
  mkdirSync(dirname(record), { recursive: true });
  const tmp = `${record}.tmp`;
  writeFileSync(tmp, JSON.stringify({ made: new Date().toISOString(), library, files: Object.fromEntries(now) }, null, 1) + '\n');
  renameSync(tmp, record);
  console.log(`기록했어요: ${record}`);
}

if (copyTo) {
  let copied = 0;
  for (const [name, path] of list) {
    const dst = join(copyTo, ...name.split('/'));
    if (existsSync(dst) && statSync(dst).size === now.get(name).size && await sha(dst) === now.get(name).sha) continue;
    mkdirSync(dirname(dst), { recursive: true });
    const tmp = `${dst}.copying`;
    copyFileSync(path, tmp);
    if (await sha(tmp) !== now.get(name).sha) {
      console.error(`복사본이 원본과 달라요: ${dst}`);
      bad = true;
      continue;
    }
    renameSync(tmp, dst);
    copied++;
    console.log(`  복사 ${name}`);
  }
  console.log(`사본: ${copyTo} (새로 복사 ${copied}개)`);
}
process.exit(bad ? 1 : 0);
