// 시험할 앱을 임시 경로로 띄우고 CDP 로 다룬다. Node 24 내장 기능만 쓴다.

import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { libraryDir } from '../paths.mjs';

export const root = join(fileURLToPath(import.meta.url), '..', '..', '..');
const EXE = join(root, 'target', 'debug', process.platform === 'win32' ? 'scriptura.exe' : 'scriptura');
/** 시험이 쓰는 폴더. 처음에 비운다 */
export const T = join(tmpdir(), 'scriptura-e2e');
const PORT = 9333;

/** 시험할 수 있는지 보고 폴더를 비운다. 못 하면 까닭을 돌려준다 */
export function prepare() {
  // CDP 로 화면을 다루는 것은 WebView2(Windows)만 된다. 다른 운영체제에서는 tauri-driver(WebDriver)로 옮겨야 한다
  if (process.platform !== 'win32') return '이 시험은 Windows(WebView2 의 CDP)에서만 돌아요.';
  if (!existsSync(EXE)) return `디버그 빌드가 없어요: ${EXE}\n먼저 npx tauri build --debug --no-bundle`;
  // 앞 시험의 WebView2 가 파일을 놓을 때까지 되풀이한다
  rmSync(T, { recursive: true, force: true, maxRetries: 50, retryDelay: 200 });
  mkdirSync(join(T, 'shots'), { recursive: true });
  return null;
}

const sleep = ms => new Promise(r => setTimeout(r, ms));
/** 떠 있는 앱들(시험이 도중에 멈춰도 닫는다) */
const running = new Set();
process.on('exit', () => { for (const p of running) p.kill(); });

/** 앱 하나. 노트, 보관, 화면 설정은 T/<name> 에. library 를 주지 않으면 실제 서가를 읽기만 한다 */
export async function open(name, { lang = 'ko-KR', library = libraryDir(), env = {} } = {}) {
  const dir = join(T, name);
  mkdirSync(dir, { recursive: true });
  const { SCRIPTURA_SINGLE: _, ...base } = process.env;
  const started = performance.now();
  const proc = spawn(EXE, [], {
    stdio: 'ignore',
    env: {
      ...base,
      SCRIPTURA_LIBRARY: library,
      SCRIPTURA_USER: join(dir, 'user.db'),
      SCRIPTURA_KEEP: join(dir, 'keep'),
      WEBVIEW2_USER_DATA_FOLDER: join(dir, 'wv'),
      // 화면 언어는 운영체제 언어를 따른다(처음 열 때)
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --lang=${lang}`,
      ...env,
    },
  });
  running.add(proc);
  const gone = new Promise(r => proc.once('exit', () => { running.delete(proc); r(); }));
  const app = new App(dir, proc, gone);
  await app.connect();
  app.startMs = performance.now() - started;
  return app;
}

async function pageTarget() {
  for (let i = 0; i < 400; i++) {
    const page = await fetch(`http://127.0.0.1:${PORT}/json`).then(r => r.json()).then(list => list.find(t => t.type === 'page'), () => null);
    if (page) return page;
    await sleep(50);
  }
  throw new Error('CDP 에 닿지 못했어요');
}

class App {
  constructor(dir, proc, gone) {
    Object.assign(this, { dir, proc, gone, id: 0, wait: new Map() });
  }

  /** 창에 붙는다. 창을 다시 읽은 뒤에도 부른다. 성경 화면이 그려질 때까지 기다린다 */
  async connect() {
    this.ws?.close();
    this.ws = new WebSocket((await pageTarget()).webSocketDebuggerUrl);
    this.ws.onmessage = e => {
      const m = JSON.parse(e.data);
      this.wait.get(m.id)?.(m);
      this.wait.delete(m.id);
    };
    await new Promise((ok, no) => { this.ws.onopen = ok; this.ws.onerror = no; });
    await this.until(`!!document.querySelector('#reader > *')`, 20000);
  }

  send(method, params = {}) {
    return new Promise(r => {
      this.wait.set(++this.id, r);
      this.ws.send(JSON.stringify({ id: this.id, method, params }));
    });
  }

  async js(expression) {
    const r = await this.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.result?.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 600));
    return r.result?.result?.value;
  }

  /** 명령을 부른다. 실패하면 { error: 화면에 보일 글 } */
  call(cmd, args = {}) {
    return this.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).catch(e => ({ error: String(e) }))`);
  }

  /** 명령 하나를 부르고 걸린 시간(밀리초) */
  timed(cmd, args = {}) {
    return this.js(`(async () => { const t = performance.now(); await window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}); return performance.now() - t; })()`);
  }

  /** 식이 참이 될 때까지. 되면 true (창을 다시 읽는 동안의 실패는 넘긴다) */
  async until(expression, ms = 8000) {
    for (const end = performance.now() + ms; performance.now() < end; await sleep(25)) {
      if (await this.js(expression).catch(() => false)) return true;
    }
    return false;
  }

  /** where 안에서 글이 text 인 단추를 누른다(나올 때까지 기다린다) */
  async press(where, text) {
    const b = `[...document.querySelectorAll(${JSON.stringify(`${where} button`)})].find(b => b.textContent.trim() === ${JSON.stringify(text)} && !b.disabled)`;
    const found = await this.until(`!!${b}`);
    if (found) await this.js(`${b}.click()`);
    return found;
  }

  async click(selector) {
    const found = await this.until(`!!document.querySelector(${JSON.stringify(selector)})`);
    if (found) await this.js(`document.querySelector(${JSON.stringify(selector)}).click()`);
    return found;
  }

  /** 글 칸에 친다 */
  async type(selector, text) {
    await this.until(`!!document.querySelector(${JSON.stringify(selector)})`);
    await this.js(`(() => { const e = document.querySelector(${JSON.stringify(selector)}); e.focus(); e.value = ${JSON.stringify(text)}; e.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  }

  /** 위 막대로 보기를 바꾸고 그려질 때까지 기다린다 */
  async view(name) {
    await this.click(`#topbar [data-view="${name}"]`);
    return this.until(`!document.getElementById('view-${name}').hidden && document.getElementById('view-${name}').childElementCount > 0`);
  }

  toast(text, ms) {
    return this.until(`[...document.querySelectorAll('.toast')].some(t => t.textContent.includes(${JSON.stringify(text)}))`, ms);
  }

  /** 화면이 잠잠해진 뒤 찍어 shots 에 남긴다(사람이 본다) */
  async shot(name) {
    await this.js(`document.fonts.ready.then(() => new Promise(done => { let t = setTimeout(end, 150); const o = new MutationObserver(() => { clearTimeout(t); t = setTimeout(end, 150); }); o.observe(document.body, { subtree: true, childList: true, attributes: true }); const cap = setTimeout(end, 3000); function end() { clearTimeout(cap); o.disconnect(); requestAnimationFrame(() => done()); } }))`);
    const r = await this.send('Page.captureScreenshot', { format: 'png' });
    writeFileSync(join(T, 'shots', `${name}.png`), Buffer.from(r.result.data, 'base64'));
  }

  /** 창의 닫기를 누른 것처럼 닫는다(쓰던 글을 저장하고 창 자리를 적는다) */
  async close() {
    await Promise.race([this.call('plugin:window|close', { label: 'main' }).catch(() => {}), this.gone]);
    await Promise.race([this.gone, sleep(5000)]);
    await this.kill();
  }

  /** 곧바로 죽인다(멈춤, 전원이 나감) */
  async kill() {
    this.ws.close();
    this.proc.kill('SIGKILL');
    await this.gone;
    // WebView2 가 포트를 놓을 때까지
    for (let i = 0; i < 100 && await fetch(`http://127.0.0.1:${PORT}/json`).then(() => true, () => false); i++) await sleep(50);
  }
}
