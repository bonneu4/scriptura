// 판 번호를 모든 곳에 같게 적는다: package.json, src-tauri/tauri.conf.json, 크레이트 셋(core, library, scriptura)과 Cargo.lock.
//   node tools/version.mjs            지금 판과, 곳마다 다르면 그 곳
//   node tools/version.mjs 0.8.0      0.8.0 으로 바꾼다

import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(fileURLToPath(import.meta.url), '..', '..');
const crates = ['crates/core/Cargo.toml', 'crates/library/Cargo.toml', 'src-tauri/Cargo.toml'];
const names = { 'crates/core/Cargo.toml': 'scriptura-core', 'crates/library/Cargo.toml': 'scriptura-library', 'src-tauri/Cargo.toml': 'scriptura' };
const read = p => readFileSync(join(root, p), 'utf8');

const now = {
  'package.json': JSON.parse(read('package.json')).version,
  'src-tauri/tauri.conf.json': JSON.parse(read('src-tauri/tauri.conf.json')).version,
  ...Object.fromEntries(crates.map(p => [p, /^version = "([^"]+)"/m.exec(read(p))?.[1]])),
};
const lock = read('Cargo.lock');
for (const [p, n] of Object.entries(names)) now[`Cargo.lock (${n})`] = new RegExp(`name = "${n}"\\r?\\nversion = "([^"]+)"`).exec(lock)?.[1];

const want = process.argv[2];
if (!want) {
  const values = new Set(Object.values(now));
  if (values.size === 1) console.log(`판 ${[...values][0]}`);
  else for (const [p, v] of Object.entries(now)) console.log(`${v}  ${p}`);
  process.exit(values.size === 1 ? 0 : 1);
}
if (!/^\d+\.\d+\.\d+$/.test(want)) {
  console.error(`판 번호는 0.8.0 처럼 써 주세요: ${want}`);
  process.exit(2);
}

const json = p => {
  const s = read(p);
  writeFileSync(join(root, p), s.replace(/("version":\s*")[^"]+(")/, `$1${want}$2`));
};
json('package.json');
json('src-tauri/tauri.conf.json');
for (const p of crates) writeFileSync(join(root, p), read(p).replace(/^version = "[^"]+"/m, `version = "${want}"`));
let l = lock;
for (const n of Object.values(names)) l = l.replace(new RegExp(`(name = "${n}"\\r?\\nversion = ")[^"]+(")`), `$1${want}$2`);
writeFileSync(join(root, 'Cargo.lock'), l);
console.log(`판 번호를 바꿨어요: ${want}`);
