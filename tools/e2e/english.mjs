// 영어 화면: 운영체제 언어가 영어면 영어로 열고, 설정에서 한국어로 되돌린다.

import { open } from './app.mjs';
import { ok } from './report.mjs';

const HANGUL = /[가-힣]/;

/** 화면 틀(자료 글 밖)의 글과 이름에 한글이 있는 곳. 언어 고르기의 「한국어」는 뺀다 */
const hangulIn = (app, selector) => app.js(`(() => {
  const root = document.querySelector(${JSON.stringify(selector)});
  if (!root) return ['(없음) ' + ${JSON.stringify(selector)}];
  const out = [];
  const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let n = w.nextNode(); n; n = w.nextNode()) if (/[가-힣]/.test(n.textContent) && n.textContent.trim() !== '한국어' && !n.parentElement.closest('.kv-v, .cover, .rcard, .ver-t, .vc-l, .fc-t')) out.push(n.textContent.trim().slice(0, 40));
  for (const e of root.querySelectorAll('[title], [aria-label], [placeholder]')) for (const a of ['title', 'aria-label', 'placeholder']) { const v = e.getAttribute(a); if (v && /[가-힣]/.test(v) && !e.closest('.cover, .rcard, .ver-item')) out.push(a + ': ' + v.slice(0, 40)); }
  return out;
})()`);

export async function run() {
  const app = await open('english', { lang: 'en-US' });
  ok(await app.js(`document.documentElement.lang`) === 'en', '영어 운영체제에서는 영어로 연다');
  ok(await app.js(`document.querySelector('button[data-view="bible"]')?.getAttribute('aria-label')`) === 'Bible', '위 막대가 영어');
  const bad = await app.call('resolve', { input: 'John 22:1' });
  ok(bad.kind === 'invalid' && bad.message === 'John has 21 chapters.', `코어의 성구 안내가 영어: ${bad.message}`);
  ok((await app.call('resolve', { input: '시 23' })).full_label === 'Psalm 23', '성구 표기가 영어');
  const verse = await app.call('verse', { anchor: 43003016, hl: null });
  const morph = verse.original.flatMap(o => o.parts.flatMap(p => p.words ?? [])).find(w => w.morph_full)?.morph_full ?? '';
  ok(!morph || (/[a-z]/.test(morph) && !HANGUL.test(morph)), `품사 풀이가 영어: ${morph}`);

  await app.view('settings');
  for (const [name, selector] of [['위 막대', '#topbar'], ['설정', '#view-settings']]) {
    const found = await hangulIn(app, selector);
    ok(found.length === 0, `${name}에 한글이 없다 ${found.join(' | ')}`);
  }
  for (const view of ['settings', 'bible', 'shelf']) {
    await app.view(view);
    await app.shot(`en-${view}`);
  }

  await app.view('settings');
  await app.js(`[...document.querySelectorAll('#view-settings [role=radio]')].find(b => b.textContent.trim() === '한국어').click()`);
  ok(await app.until(`document.documentElement.lang === 'ko'`), '설정에서 한국어로 되돌렸다');
  const KO = '요한복음은 21장까지 있어요.';
  ok(await app.until(`window.__TAURI_INTERNALS__.invoke('resolve', { input: 'John 22:1' }).then(r => r.message === ${JSON.stringify(KO)})`), '코어의 글도 한국어로 돌아왔다');
  await app.close();
}
