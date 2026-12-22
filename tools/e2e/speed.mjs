// 빠르기와 화면 사진: 시작, 주요 명령, 검색하는 동안의 장 열기, 세 밝기의 화면.

import { open } from './app.mjs';
import { ok, speed } from './report.mjs';

export async function run() {
  // 새로 빌드한 실행 파일은 운영체제가 처음 띄울 때 검사하느라 몇 초 걸린다. 앱의 빠르기가 아니므로 한 번 띄웠다 닫고 잰다
  await (await open('warm')).close();
  const app = await open('speed');
  speed('시작', app.startMs, 3000);
  ok(await app.call('plugin:window|is_visible', { label: 'main' }), '창이 보인다');

  const versions = (await app.call('library')).items.filter(s => s.kind === '역본').map(s => s.id);
  const [first = null] = versions;
  const chapter = { book: 43, chapter: 3, ids: versions.slice(0, 2), hl: null, words: false };
  speed('장 열기(역본 둘)', await app.timed('chapter', chapter), 400);
  speed('절 연구', await app.timed('verse', { anchor: 43003016, hl: null }), 800);
  if (first) speed('성경 검색', await app.timed('search', { query: '사랑', id: first, scope: 'all' }), 1500);
  speed('통합 검색', await app.timed('search_docs', { query: '니고데모', id: null, offset: 0 }), 2500);
  speed('단어 연구', await app.timed('word_study', { strong: 'G26', book: null, gloss: null, version: first, offset: 0, all: false }), 1500);

  // 검색은 서가를 잡고 돈다: 그동안 다른 장을 열 때 기다리는 시간. 가장 느린 검색(맞는 글이 많은 것)으로 본다.
  // 디버그 빌드라 배포판보다 서너 배 느리다(배포판은 tests/doc_search_speed.rs 로 잰다. 2026-12 에 서가 전체 0.1초)
  const slow = { query: '*장', id: null, offset: 0 };
  speed('느린 통합 검색', await app.timed('search_docs', slow), 2500);
  const waited = await app.js(`(async () => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    const search = invoke('search_docs', ${JSON.stringify(slow)});
    await new Promise(r => setTimeout(r, 10));
    const t = performance.now();
    await invoke('chapter', ${JSON.stringify(chapter)});
    const ms = performance.now() - t;
    await search;
    return ms;
  })()`);
  speed('검색 중 장 열기', waited, 1000);

  for (const theme of ['light', 'sepia', 'dark']) {
    await app.js(`document.documentElement.dataset.theme = ${JSON.stringify(theme)}`);
    for (const view of ['bible', 'shelf']) {
      await app.view(view);
      await app.shot(`${theme}-${view}`);
    }
  }
  await app.close();
}
