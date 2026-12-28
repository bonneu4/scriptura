// 실제 앱 시험. 디버그 빌드를 임시 경로로 띄워(CLAUDE.md 「시험」) 화면을 누르고 명령을 부른다.
//
//   npx tauri build --debug --no-bundle      (먼저, PowerShell 에서)
//   node tools/e2e.mjs                       모두. 실패가 있으면 끝 코드 1
//   node tools/e2e.mjs notes fetch           고른 이야기만(tools/e2e/ 의 파일 이름)
//
// 자료 서가는 실제 서가를 읽기만 한다(자료 받기만 임시 서가). 노트·보관·화면 설정은 임시 폴더(%TEMP%\scriptura-e2e)에.
// 화면은 그 폴더의 shots\ 에 남는다(사람이 본다).

import { join } from 'node:path';
import { prepare, T } from './e2e/app.mjs';
import { finish, ok } from './e2e/report.mjs';

const STORIES = ['speed', 'notes', 'english', 'fetch', 'align'];

const trouble = prepare();
if (trouble) {
  console.error(trouble);
  process.exit(2);
}
const picked = process.argv.slice(2);
for (const name of STORIES.filter(s => !picked.length || picked.includes(s))) {
  console.log(`\n── ${name}`);
  const { run } = await import(`./e2e/${name}.mjs`);
  // 한 이야기가 도중에 멈춰도 나머지를 본다
  await run().catch(e => ok(false, `${name} 이 멈췄다: ${e.stack ?? e}`));
}
console.log(`\n화면: ${join(T, 'shots')}`);
process.exit(finish());
