// 화면과 앱 틀의 명령이 맞는지 본다: src-tauri/src 의 #[tauri::command] 함수, generate_handler! 목록, src/api.ts 의 Commands 표.
// 이름과 인자 이름이 셋에서 같아야 한다. 값의 형은 Rust 에서 만든 형 파일이 지킨다. check.mjs 가 부른다.

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

/** 괄호 안의 쉼표는 두고 맨 바깥에서만 나눈다 */
function splitTop(text, sep) {
  const out = [];
  let depth = 0, cur = '';
  for (const c of text) {
    if ('([{<'.includes(c)) depth++;
    if (')]}>'.includes(c)) depth--;
    if (c === sep && depth === 0) { out.push(cur); cur = ''; } else cur += c;
  }
  return [...out, cur].map(x => x.trim()).filter(Boolean);
}

/** open 자리의 괄호부터 짝이 맞는 괄호까지의 안쪽 글 */
function inside(text, open) {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if ('([{'.includes(text[i])) depth++;
    if (')]}'.includes(text[i]) && --depth === 0) return text.slice(open + 1, i);
  }
  return '';
}

const camel = s => s.replace(/_(\w)/g, (_, c) => c.toUpperCase());
const names = list => [...list].sort().join(', ') || '(없음)';

/** 맞지 않는 것들(없으면 빈 배열) */
export function commandProblems(root) {
  const dir = join(root, 'src-tauri', 'src');
  const rust = readdirSync(dir).filter(f => f.endsWith('.rs')).map(f => readFileSync(join(dir, f), 'utf8')).join('\n');
  const fns = new Map();
  for (const m of rust.matchAll(/#\[tauri::command(?:\(async\))?\]\s*(?:pub(?:\(crate\))?\s+)?(?:async\s+)?fn\s+(\w+)/g)) {
    const params = splitTop(inside(rust, rust.indexOf('(', m.index + m[0].length)), ',').map(p => p.split(/:(.*)/s).map(x => x.trim()));
    // State 와 AppHandle 은 화면이 주지 않는다
    fns.set(m[1], params.filter(([, type]) => !/\b(State|AppHandle)\b/.test(type)).map(([name]) => camel(name)));
  }
  const handler = new Set(splitTop(inside(rust, rust.indexOf('[', rust.indexOf('generate_handler!'))), ',').map(x => x.split('::').at(-1)));

  const api = readFileSync(join(root, 'src', 'api.ts'), 'utf8');
  const table = inside(api, api.indexOf('{', api.indexOf('interface Commands')));
  const shared = new Map([...api.matchAll(/^type (\w+) = (\{.*\});$/gm)].map(m => [m[1], m[2]]));
  const keys = object => splitTop(inside(object, 0), ';').map(p => p.split(/\??:/)[0].trim());
  const calls = new Map();
  for (const m of table.matchAll(/^ {2}(\w+): Cmd<(.*)>;$/gm)) {
    const [args] = splitTop(m[2], ',');
    calls.set(m[1], args === 'void' ? [] : splitTop(args, '&').flatMap(p => keys(p.startsWith('{') ? p : shared.get(p) ?? '{}')));
  }

  const out = [];
  if (!fns.size || !calls.size) out.push('명령을 읽지 못했다(tools/commands.mjs 가 코드의 모양을 알아보지 못한다)');
  for (const name of new Set([...fns.keys(), ...handler, ...calls.keys()])) {
    const a = fns.get(name), b = calls.get(name);
    if (!a || !b || !handler.has(name)) {
      out.push(`명령 ${name}: ${[!a && '#[tauri::command] 함수', !handler.has(name) && 'generate_handler! 목록', !b && 'api.ts 의 Commands'].filter(Boolean).join(', ')}에 없다`);
    } else if (names(a) !== names(b)) out.push(`명령 ${name}: 인자가 다르다. Rust ${names(a)} / api.ts ${names(b)}`);
  }
  return out;
}
