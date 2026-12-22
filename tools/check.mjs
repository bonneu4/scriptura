// 한 번에 검사: CLAUDE.md 규칙 → 화면 타입 검사 → 린트(.oxlintrc.json) → 화면 시험 → clippy(경고도 실패) → Rust 테스트. 하나라도 실패하면 끝 코드 1.
//   npm run check            모두
//   npm run check -- --rules 규칙만(빠르다)
// Rust 는 PowerShell 에서 돌린다(Git Bash 에서는 cargo 가 Git 의 link 를 잡는다).
//
// 규칙(CLAUDE.md 「화면」)
//   CSS: 색·글꼴·크기는 tokens.css 토큰만. tokens.css 밖에서 #색, rgb(), hsl(), 숫자 font-size(토큰에 곱하는 calc(var(--…) * n)는 된다), 글꼴 이름을 쓰지 않는다
//   화면 글: 유니코드 글자 아이콘(화살표, 체크 등)을 쓰지 않는다. "은(는)"처럼 조사를 함께 적지 않는다
//   화면 언어: TS 의 한글 문자열은 src/i18n 에만(화면 글은 ko.ts, 자료 값은 values.ts). en.ts 와 index.html 에는 한글이 없다
//   명령: 이름과 인자가 src-tauri 와 src/api.ts 에서 같다(commands.mjs)
//   (주석은 보지 않는다)

import { readFileSync, readdirSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { commandProblems } from './commands.mjs';

const root = join(fileURLToPath(import.meta.url), '..', '..');
const onlyRules = process.argv.includes('--rules');

const walk = (dir, ext) => readdirSync(dir, { withFileTypes: true }).flatMap(e =>
  e.isDirectory() ? walk(join(dir, e.name), ext) : ext.some(x => e.name.endsWith(x)) ? [join(dir, e.name)] : []);

/** 주석을 뺀 줄들(줄 번호는 그대로). 블록 주석과 // 주석 */
function codeLines(text) {
  let inBlock = false;
  return text.split('\n').map(line => {
    let out = '';
    for (let i = 0; i < line.length; i++) {
      if (inBlock) {
        if (line.startsWith('*/', i)) { inBlock = false; i++; }
        continue;
      }
      if (line.startsWith('/*', i)) { inBlock = true; i++; continue; }
      // 문자열 안의 // (예: https://)는 드물어 줄 머리의 주석만 뺀다
      if (line.startsWith('//', i) && line.slice(0, i).trim() === '') break;
      out += line[i];
    }
    return out;
  });
}

const problems = [];
const report = (file, n, what, line) => problems.push(`${relative(root, file)}:${n + 1}  ${what}\n      ${line.trim().slice(0, 140)}`);

// CSS
for (const f of walk(join(root, 'src', 'styles'), ['.css'])) {
  if (f.endsWith('tokens.css') || f.endsWith('fonts.css')) continue;
  codeLines(readFileSync(f, 'utf8')).forEach((line, n) => {
    if (/#[0-9a-fA-F]{3,8}\b|\b(rgba?|hsla?)\(/.test(line)) report(f, n, '색은 토큰(var(--…))만', line);
    for (const m of line.matchAll(/font-size:\s*([^;}]+)/g)) if (!/^(var\(|calc\(var\(--|inherit|unset)/.test(m[1].trim())) report(f, n, '글자 크기는 --fs-* 토큰만', line);
    for (const m of line.matchAll(/font-family:\s*([^;}]+)/g)) if (!/^(var\(|inherit)/.test(m[1].trim())) report(f, n, '글꼴은 토큰만', line);
  });
}

// 화면 글(TS)과 앱 틀·자료의 화면 글(Rust)
const ICONS = /[←↑→↓↔⇐⇒▲▼◀▶✓✔✕✖✗☰⌘⏎]/;
const JOSA = /\((은|는|이|가|을|를|과|와|으로|으|로|아|야)\)/;
// 화면 시험(*.test.ts)의 글과 Rust 에서 만든 형(types.ts)은 화면 글이 아니다
const sources = [...walk(join(root, 'src'), ['.ts']).filter(f => !f.endsWith('.test.ts') && f !== join(root, 'src', 'types.ts')), ...walk(join(root, 'src-tauri', 'src'), ['.rs']), ...walk(join(root, 'crates'), ['.rs'])];
const i18nDir = join(root, 'src', 'i18n');
// 따옴표 안에 한글이 있는 문자열. 줄 끝 주석(" // …")은 뺀다
const HANGUL_STRING = /(['"`])(?:\\.|(?!\1).)*?[가-힣](?:\\.|(?!\1).)*?\1/;
for (const f of sources) {
  const inI18n = f.startsWith(i18nDir);
  codeLines(readFileSync(f, 'utf8')).forEach((line, n) => {
    if (f.endsWith('.ts') && ICONS.test(line)) report(f, n, '유니코드 글자 아이콘 대신 icons.ts 의 선 아이콘(화살표 키는 kbd)', line);
    if (JOSA.test(line)) report(f, n, '조사를 함께 적지 않는다(받침에 맞는 조사 하나만)', line);
    if (f.endsWith('.ts') && !inI18n && HANGUL_STRING.test(line.replace(/\s\/\/\s.*$/, ''))) report(f, n, '화면 글은 src/i18n 의 문구 파일에(자료 값은 values.ts)', line);
  });
}
for (const f of [join(i18nDir, 'en.ts'), join(root, 'index.html')]) {
  readFileSync(f, 'utf8').split('\n').forEach((line, n) => {
    if (/[가-힣]/.test(line)) report(f, n, '한글은 ko.ts 에만(영어 문구 파일과 index.html 에는 쓰지 않는다)', line);
  });
}

// 명암: 글 색은 세 밝기의 네 바탕(page, canvas, raised, sunken)에서 모두 4.5:1 이상(tokens.css 의 값으로 계산).
// 위 막대 가죽, 강조 단추, 떠 있는 막대의 글도 그 바탕에서 본다
const TEXT = ['--ink', '--ink-2', '--muted', '--faint', '--accent', '--gold-ink', '--ok', '--bad'];
const GROUNDS = ['--page', '--canvas', '--raised', '--sunken'];
const PAIRS = [
  [['--leather-ink', '--leather-muted', '--leather-gold'], ['--leather', '--leather-2']],
  [['--accent-ink'], ['--accent']],
  [['--pill-ink', '--pill-ok', '--pill-bad'], ['--pill-dark']],
];
{
  const tokensFile = join(root, 'src', 'styles', 'tokens.css');
  const css = readFileSync(tokensFile, 'utf8');
  const block = sel => {
    const at = css.indexOf(`${sel} {`);
    if (at < 0) return {};
    const body = css.slice(at, css.indexOf('\n}', at));
    return Object.fromEntries([...body.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map(m => [m[1], m[2].trim()]));
  };
  const base = block(':root');
  const themes = { 밝게: base, 양피지: { ...base, ...block(":root[data-theme='sepia']") }, 어둡게: { ...base, ...block(":root[data-theme='dark']") } };
  const rgb = v => {
    const m = /^#([0-9a-f]{6})$/i.exec(v ?? '');
    return m ? [0, 2, 4].map(i => parseInt(m[1].slice(i, i + 2), 16)) : null;
  };
  const lum = c => {
    const [r, g, b] = c.map(x => { const s = x / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
  let pairs = 0;
  for (const [name, t] of Object.entries(themes)) {
    for (const [inks, grounds] of [[TEXT, GROUNDS], ...PAIRS]) {
      for (const ink of inks) for (const ground of grounds) {
        const [a, b] = [rgb(t[ink]), rgb(t[ground])];
        if (!a || !b) { problems.push(`tokens.css  ${name}: ${ink} 또는 ${ground}가 #rrggbb 색이 아니라 명암을 잴 수 없어요 (${t[ink]}, ${t[ground]})`); continue; }
        pairs++;
        const r = ratio(a, b);
        if (r < 4.5) problems.push(`tokens.css  ${name}: ${ink} ${t[ink]} / ${ground} ${t[ground]} = ${r.toFixed(2)}:1 (4.5:1 이상이어야 해요)`);
      }
    }
  }
  if (!pairs) problems.push('tokens.css 에서 색을 읽지 못했어요');
}

// 명령: 화면(api.ts)과 앱 틀(src-tauri)의 이름과 인자
problems.push(...commandProblems(root));

let failed = false;
if (problems.length) {
  console.log(`규칙 ${problems.length}건\n  ${problems.join('\n  ')}`);
  failed = true;
} else console.log('규칙: 통과');

function run(label, cmd, args) {
  const t = Date.now();
  const r = spawnSync(cmd, args, { cwd: root, stdio: 'inherit', shell: process.platform === 'win32' });
  const ok = r.status === 0;
  console.log(`${label}: ${ok ? '통과' : '실패'} (${((Date.now() - t) / 1000).toFixed(0)}초)`);
  if (!ok) failed = true;
  return ok;
}

if (!onlyRules) {
  run('화면 타입 검사', 'npx', ['tsc', '--noEmit']);
  run('린트', 'npx', ['oxlint', '--type-aware', '--deny-warnings', 'src']);
  run('화면 시험', 'npx', ['vitest', 'run', '--reporter=dot']);
  run('clippy', 'cargo', ['clippy', '-q', '--workspace', '--all-targets', '--all-features', '--', '-D', 'warnings']);
  run('Rust 테스트', 'cargo', ['test', '-q', '--workspace', '--all-features']);
}
process.exit(failed ? 1 : 0);
