// 공개용 자료 묶음: 자료 서가의 파일을 그대로 복사하고(VACUUM INTO), 머리말의 출처·저작권 칸만 고친다.
//   node tools/public-data.mjs data [깨끗한 서가 폴더]   (data 는 git 밖. 비어 있어야 한다)
//   깨끗한 서가 폴더: oshb·tr 를 공개 자료만으로 만들어(변환기 --clean) 넣은 서가. 있으면 oshb·tr 는 거기서 가져온다.
// 서가의 원본 파일은 읽기만 한다. 결과는 GitHub 릴리스 등에 따로 올린다(저장소에는 넣지 않는다).
import { DatabaseSync } from 'node:sqlite';
import { existsSync, mkdirSync, readdirSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { libraryDir } from './paths.mjs';

const out = process.argv[2] && resolve(process.argv[2]);
const cleanLib = process.argv[3] && resolve(process.argv[3]);
if (!out) { console.error('쓰는 법: node tools/public-data.mjs <빈 폴더>'); process.exit(2); }
if (existsSync(out) && readdirSync(out).length) { console.error(`비어 있지 않은 폴더예요: ${out}`); process.exit(2); }
mkdirSync(out, { recursive: true });

const TEXT_LICENSE = '저작자 본느. CC BY-NC-SA 4.0';
const SETS = {
  oshb: { clean: true },
  tr: { clean: true },
  krv: { source: '개역한글판(대한성서공회, 1961)', license: '퍼블릭 도메인(대한성서공회 공시: 저작재산권 2011년 12월 31일 소멸)' },
  kjv: { source: 'King James Version', license: '퍼블릭 도메인' },
  tsk: { source: 'Treasury of Scripture Knowledge', license: '원문은 퍼블릭 도메인' },
  eword: {}, // 머리말의 출처·저작권은 내보내기 도구가 이미 적었다
  jusuk: { title: '성경 주석', source: '성경 주석', license: TEXT_LICENSE },
  dic: { title: '성경 사전', source: '성경 사전', license: TEXT_LICENSE },
};

const lib = libraryDir();
for (const [id, meta] of Object.entries(SETS)) {
  const from = join(meta.clean && cleanLib ? cleanLib : lib, `${id}.scriptura`), to = join(out, `${id}.scriptura`);
  const src = new DatabaseSync(from, { readOnly: true });
  src.exec(`VACUUM INTO '${to.replaceAll("'", "''")}'`);
  src.close();
  const db = new DatabaseSync(to);
  const up = db.prepare('UPDATE meta SET v = ? WHERE k = ?');
  for (const [k, v] of Object.entries(meta)) if (k !== 'clean') up.run(v, k);
  const ok = db.prepare('PRAGMA integrity_check').get().integrity_check;
  db.close();
  console.log(`${id.padEnd(8)} ${(statSync(to).size / 1e6).toFixed(1).padStart(6)}MB  ${ok}`);
}
