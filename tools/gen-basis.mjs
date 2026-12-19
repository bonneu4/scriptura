// 기준 장절표(장마다 절 수)를 만든다. 기준 장절 = 개역 장절.
// 개역 중간 형식(data.jsonl)의 절 번호를 세어 crates/core/src/basis.rs 를 쓴다.
// 사용법: node tools/gen-basis.mjs data/intermediate/krv/data.jsonl
import { readFileSync, writeFileSync } from 'node:fs';

const CODES = ['GEN', 'EXO', 'LEV', 'NUM', 'DEU', 'JOS', 'JDG', 'RUT', '1SA', '2SA', '1KI', '2KI', '1CH', '2CH', 'EZR', 'NEH', 'EST', 'JOB', 'PSA', 'PRO', 'ECC', 'SNG', 'ISA', 'JER', 'LAM', 'EZK', 'DAN', 'HOS', 'JOL', 'AMO', 'OBA', 'JON', 'MIC', 'NAM', 'HAB', 'ZEP', 'HAG', 'ZEC', 'MAL',
  'MAT', 'MRK', 'LUK', 'JHN', 'ACT', 'ROM', '1CO', '2CO', 'GAL', 'EPH', 'PHP', 'COL', '1TH', '2TH', '1TI', '2TI', 'TIT', 'PHM', 'HEB', 'JAS', '1PE', '2PE', '1JN', '2JN', '3JN', 'JUD', 'REV'];

const max = new Map(); // "책번호:장" → 마지막 절
for (const line of readFileSync(process.argv[2], 'utf8').split('\n')) {
  if (!line.trim()) continue;
  const m = JSON.parse(line).ref.match(/^(\w{3}) (\d+):(\d+)$/);
  const key = `${CODES.indexOf(m[1]) + 1}:${+m[2]}`;
  max.set(key, Math.max(max.get(key) ?? 0, +m[3]));
}

const rows = [];
for (let b = 1; b <= 66; b++) {
  const counts = [];
  for (let c = 1; max.has(`${b}:${c}`); c++) counts.push(max.get(`${b}:${c}`));
  rows.push(`    // ${CODES[b - 1]} (${counts.length}장)\n    ${counts.join(', ')},`);
}
const total = [...max.values()].length;

writeFileSync(new URL('../crates/core/src/basis.rs', import.meta.url), `//! 기준 장절표: 장마다 절 수. 기준 장절 = 개역 장절.
//! tools/gen-basis.mjs 가 개역 중간 형식에서 만든 파일이다. 손으로 고치지 않는다.

/// 책 순서, 장 순서대로 이어 붙인 절 수 (${total}장)
pub const VERSES: [u8; ${total}] = [
${rows.join('\n')}
];
`);
console.log(`기준 장절표: ${total}장`);
