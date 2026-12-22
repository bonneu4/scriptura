// 성경 주석 원고("<책> 주석.md", "<책> 서론.md", "<책> 연구.md")를 Scriptura 중간 형식(주석)으로 쓴다. 원본은 읽기만 한다.
//
// 사용법 (Node 24): node tools/convert/knowledge-commentary.mjs <원고 폴더> <출력 폴더>
//   결과: <출력 폴더>/jusuk/manifest.json, data.jsonl
//
// 원본 구조
//   - 머리말(frontmatter)의 author 는 읽지 않는다(화면에 글쓴이 줄을 두지 않는다).
//   - 주석: "## N장"(시편은 "## N편") 아래 문단마다 "**1:3 표제어.** 본문" 또는 "**1:2~3** 본문".
//     범위: 1:2~3, 8:34~9:1(장을 넘음), 9:43, 45, 47(쉼표: 처음부터 끝까지를 범위로 하고 표기는 그대로 둔다)
//   - 서론, 연구: 책 하나에 글 하나. "역대기 연구"는 역대상·역대하 둘에 붙인다.
// 레코드
//   {"from":"JHN 1:2","to":"JHN 1:3","label":"1:2~3","title":"","body":"…"}
//   {"book":"JHN","part":"서론","title":"요한복음 서론","body":"…"}

import { readFileSync, readdirSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const BOOKS = [
  ['GEN', '창세기'], ['EXO', '출애굽기'], ['LEV', '레위기'], ['NUM', '민수기'], ['DEU', '신명기'], ['JOS', '여호수아'], ['JDG', '사사기'], ['RUT', '룻기'],
  ['1SA', '사무엘상'], ['2SA', '사무엘하'], ['1KI', '열왕기상'], ['2KI', '열왕기하'], ['1CH', '역대상'], ['2CH', '역대하'], ['EZR', '에스라'], ['NEH', '느헤미야'],
  ['EST', '에스더'], ['JOB', '욥기'], ['PSA', '시편'], ['PRO', '잠언'], ['ECC', '전도서'], ['SNG', '아가'], ['ISA', '이사야'], ['JER', '예레미야'],
  ['LAM', '예레미야애가'], ['EZK', '에스겔'], ['DAN', '다니엘'], ['HOS', '호세아'], ['JOL', '요엘'], ['AMO', '아모스'], ['OBA', '오바댜'], ['JON', '요나'],
  ['MIC', '미가'], ['NAM', '나훔'], ['HAB', '하박국'], ['ZEP', '스바냐'], ['HAG', '학개'], ['ZEC', '스가랴'], ['MAL', '말라기'],
  ['MAT', '마태복음'], ['MRK', '마가복음'], ['LUK', '누가복음'], ['JHN', '요한복음'], ['ACT', '사도행전'], ['ROM', '로마서'], ['1CO', '고린도전서'],
  ['2CO', '고린도후서'], ['GAL', '갈라디아서'], ['EPH', '에베소서'], ['PHP', '빌립보서'], ['COL', '골로새서'], ['1TH', '데살로니가전서'], ['2TH', '데살로니가후서'],
  ['1TI', '디모데전서'], ['2TI', '디모데후서'], ['TIT', '디도서'], ['PHM', '빌레몬서'], ['HEB', '히브리서'], ['JAS', '야고보서'], ['1PE', '베드로전서'],
  ['2PE', '베드로후서'], ['1JN', '요한일서'], ['2JN', '요한이서'], ['3JN', '요한삼서'], ['JUD', '유다서'], ['REV', '요한계시록'],
];
const CODE = new Map(BOOKS.map(([c, n]) => [n, [c]]));
// 파일 이름이 책 이름과 다른 것
CODE.set('예레미야 애가', ['LAM']);
CODE.set('역대기', ['1CH', '2CH']);

const [src, out] = process.argv.slice(2);
if (!src || !out) {
  console.error('사용법: knowledge-commentary.mjs <knowledge 폴더> <출력 폴더>');
  process.exit(2);
}

const problems = [];
const records = [];
const skipped = [];

function split(text) {
  const t = text.replace(/\r\n/g, '\n').normalize('NFC');
  const m = t.match(/^---\n([\s\S]*?)\n---\n/);
  const meta = {};
  if (m) for (const line of m[1].split('\n')) {
    const kv = line.match(/^(\w+):\s*(.*)$/);
    if (kv) meta[kv[1]] = kv[2].replace(/^"(.*)"$/, '$1').trim();
  }
  return { meta, body: m ? t.slice(m[0].length) : t };
}

/** 본문 맨 앞의 제목 줄(# …)과 목차를 뗀다 */
function stripHead(body) {
  return body
    .replace(/^\s*#{1,3} .*\n/, '')
    .replace(/^\s*\*\*목차\*\*\s*\n+\[[^\n]*\n/, '')
    .trim();
}

const files = readdirSync(src).filter(f => / (주석|서론|연구)\.md$/.test(f)).sort();
for (const f of files) {
  const [, name, part] = f.match(/^(.*) (주석|서론|연구)\.md$/);
  const codes = CODE.get(name);
  if (!codes) { skipped.push(f); continue; }
  const { meta, body } = split(readFileSync(join(src, f), 'utf8'));

  if (part !== '주석') {
    for (const book of codes) {
      records.push({ book, part, title: meta.title || `${name} ${part}`, body: stripHead(body) });
    }
    continue;
  }

  // 주석: 장 머리를 따라가며 문단마다 범위를 읽는다
  const book = codes[0];
  let chapter = 0;
  for (const blk of body.split(/\n\s*\n/)) {
    const b = blk.trim();
    if (!b) continue;
    const h = b.match(/^## (\d+)(장|편)$/);
    if (h) { chapter = +h[1]; continue; }
    if (/^# /.test(b) || /^\*\*목차\*\*/.test(b) || /^\[1(장|편)\]\(#/.test(b)) continue;
    // **1:3 표제어.** | **1:2~3** | **8:34~9:1** | **9:43, 45, 47**
    const m = b.match(/^\*\*(\d+):(\d+)((?:~\d+(?::\d+)?)|(?:(?:, ?\d+)+))?(?: ([^*]+?))?\*\*\s*/);
    if (!m) { problems.push(`${f}: 절 표기가 없는 문단 "${b.slice(0, 40)}"`); continue; }
    const c = +m[1], v = +m[2];
    let c2 = c, v2 = v;
    if (m[3]?.startsWith('~')) {
      const r = m[3].slice(1).split(':').map(Number);
      if (r.length === 2) [c2, v2] = r; else v2 = r[0];
    } else if (m[3]) {
      v2 = Math.max(...m[3].split(',').map(s => +s.trim()).filter(Boolean));
    }
    if (c !== chapter) problems.push(`${f}: ${c}:${v} 가 ${chapter}${book === 'PSA' ? '편' : '장'} 아래에 있음`);
    if (c2 * 1000 + v2 < c * 1000 + v) problems.push(`${f}: 거꾸로 된 범위 ${m[0]}`);
    const label = `${m[1]}:${m[2]}${m[3] ?? ''}`;
    const title = (m[4] ?? '').trim().replace(/\.$/, '');
    records.push({
      from: `${book} ${c}:${v}`,
      to: `${book} ${c2}:${v2}`,
      label,
      title,
      body: b.slice(m[0].length).trim(),
    });
  }
}

const dir = join(out, 'jusuk');
mkdirSync(dir, { recursive: true });
const manifest = {
  format: 'scriptura/1',
  id: 'jusuk',
  kind: '주석',
  title: '성경 주석',
  language: 'ko',
  direction: 'ltr',
  versification: '기준',
  source: '성경 주석',
  license: '자료 만든 사람의 저작물',
  made: new Date().toISOString().slice(0, 10),
  series: '성경 연구',
};
writeFileSync(join(dir, 'manifest.json'), JSON.stringify(manifest, null, 2) + '\n');
writeFileSync(join(dir, 'data.jsonl'), records.map(r => JSON.stringify(r)).join('\n') + '\n');

const notes = records.filter(r => r.from);
console.log(`주석 문단 ${notes.length}개, 서론·연구 ${records.length - notes.length}개 → ${dir}`);
if (skipped.length) console.log('책이 아니어서 뺀 파일:', skipped.join(', '));
if (problems.length) {
  console.log(`문제 ${problems.length}건`);
  for (const p of problems.slice(0, 30)) console.log('  ' + p);
}
