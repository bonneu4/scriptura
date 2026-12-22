// Scriptura 화면: 위 막대 / 검색 칸 · 작업 화면 · 연구 칸. 성구 판정, 검색, 찾은 곳 표시는 코어가 한다.
// 글자 단축키는 e.code 로 본다(한글 입력 상태에서도 듣는다).

import './styles/index.css';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { listen } from '@tauri-apps/api/event';
import { call, type Resolved, type Startup } from './api';
import { S, listCovers, parseStrong, setJSON, type View } from './state';
import { applyPrefs, prefs, setScale, DEFAULT_SCALE } from './prefs';
import { setNav } from './nav';
import { initShell, isSplit, refreshTop, revealPanel, setList, setSplit, showView, splitFits, VIEWS } from './shell';
import {
  closeDoc, followLink, go, goAnchor, goPassage, inDoc, initBible, moveHistory, openDoc, setInterlinear, startBible, step,
} from './views/bible';
import { setHitNav } from './views/bible/bar';
import { openNavigator } from './views/bible/pickers';
import {
  clearSelection, collectSelection, copySelection, followVerse, hasSelection, moveSelection, noteSelection, studySelection,
} from './views/bible/select';
import { ilOn } from './views/bible/state';
import { openEntry, showEntry } from './panel/entry';
import { showNote, verseNoteTarget } from './panel/note';
import { showVerse, stepVerse } from './panel/study';
import { runSearch, runStrong } from './views/search';
import { openImport, isImporting } from './views/import';
import { openNotesTag } from './views/notes';
import { openFetch } from './views/shelf';
import { shelfEscape } from './views/shelf/cases';
import { shelfStep } from './views/shelf/read';
import { openShortcuts } from './views/settings';
import { flushEdits } from './autosave';
import { hasUnsaved, rescueUnsaved, takeRescued } from './unsaved';
import { commandBox, openPalette, openStrong, paletteOpen } from './palette';
import { popoverOpen, dialogOpen, toast } from './ui/overlay';
import { stampNow } from './ui/dom';
import { initWindowControls } from './ui/winctl';
import { T, lang } from './i18n';
import { LOG_LEVEL, LOG_TEXT } from './i18n/values';

// 화면들이 서로를 여는 일을 잇는다(nav.ts)
setNav({
  showView, revealPanel, setList,
  go, goAnchor, followLink, followVerse, openDoc, setHitNav,
  showVerse, showEntry, openEntry,
  runStrong, openNotesTag, openFetch,
});
applyPrefs();
initShell(commandBox());
initWindowControls();
initBible();

// ── 단축키 ──────────────────────────────────────

/** 글을 쓰는 칸인가(네모 고르기는 글 쓰는 칸이 아니다) */
const typingIn = (t: EventTarget | null) =>
  (t instanceof HTMLInputElement && t.type !== 'checkbox') || t instanceof HTMLTextAreaElement || t instanceof HTMLSelectElement || (t instanceof HTMLElement && t.isContentEditable);

document.addEventListener('keydown', e => {
  // 검색 칸의 목록처럼 이미 쓴 키는 다시 듣지 않는다
  if (e.defaultPrevented || paletteOpen() || dialogOpen()) return;
  const typing = typingIn(e.target);
  const ctrl = e.ctrlKey || e.metaKey;

  if (ctrl && e.code === 'KeyK') { e.preventDefault(); openPalette(); return; }
  if (ctrl && e.shiftKey && e.code === 'Digit2') { e.preventDefault(); if (splitFits()) setSplit(!isSplit()); return; }
  if (ctrl && !e.shiftKey && e.code === 'Digit2') { e.preventDefault(); setList(!S.list, true); return; }
  if (ctrl && e.code === 'Comma') { e.preventDefault(); showView('settings'); return; }
  if (ctrl && (e.code === 'Equal' || e.code === 'NumpadAdd')) { e.preventDefault(); setScale(prefs.scale + 1); return; }
  if (ctrl && (e.code === 'Minus' || e.code === 'NumpadSubtract')) { e.preventDefault(); setScale(prefs.scale - 1); return; }
  if (ctrl && (e.code === 'Digit0' || e.code === 'Numpad0')) { e.preventDefault(); setScale(DEFAULT_SCALE); return; }
  const view = ctrl && !e.shiftKey ? VIEWS.find(v => e.code === `Digit${v.key.slice(-1)}`) : undefined;
  if (view) { e.preventDefault(); showView(view.view); return; }

  if (e.key === 'Escape') {
    if (popoverOpen()) return;
    if (typing) { (e.target as HTMLElement).blur(); return; }
    if (S.view === 'bible' && closeDoc()) return;
    if (S.view === 'bible' && clearSelection()) return;
    if (S.view === 'shelf' && shelfEscape()) return;
    if (listCovers()) setList(false);
    return;
  }
  // 글을 쓰는 중이거나 작은 창(책 고르기, 역본 고르기 등)이 열려 있으면 글자 단축키를 듣지 않는다
  if (typing || popoverOpen()) return;

  // 고른 절 복사: 글자를 끌어 고른 것이 없을 때만
  if (ctrl && e.code === 'KeyC' && S.view === 'bible' && hasSelection() && window.getSelection()?.isCollapsed !== false) {
    e.preventDefault();
    copySelection();
    return;
  }
  if (e.altKey && e.key === 'ArrowLeft') { e.preventDefault(); moveHistory('back'); return; }
  if (e.altKey && e.key === 'ArrowRight') { e.preventDefault(); moveHistory('forward'); return; }
  if (ctrl || e.altKey) return;

  if (e.code === 'Slash' && e.shiftKey) { e.preventDefault(); openShortcuts(); return; }
  if (e.code === 'Slash') { e.preventDefault(); openPalette(); return; }
  if (e.code === 'BracketLeft') { if (S.view === 'shelf') shelfStep(-1); else step(-1); return; }
  if (e.code === 'BracketRight') { if (S.view === 'shelf') shelfStep(1); else step(1); return; }
  if (e.code === 'Comma' && S.openVerse !== null && S.view !== 'settings') { stepVerse(S.openVerse, -1); return; }
  if (e.code === 'Period' && S.openVerse !== null && S.view !== 'settings') { stepVerse(S.openVerse, 1); return; }
  if (S.view !== 'bible') return;
  // 키보드로 절 고르기: 고른 절이 있을 때만(없으면 화살표는 본문을 스크롤한다). Shift 로 넓힌다
  if (hasSelection() && !inDoc() && !(e.target instanceof Element && e.target.closest('#listpane, .panel, #topbar'))) {
    const d = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : e.key === 'Home' ? 'first' : e.key === 'End' ? 'last' : null;
    if (d !== null && moveSelection(d, e.shiftKey)) { e.preventDefault(); return; }
  }
  if (e.code === 'KeyG') { e.preventDefault(); openNavigator(); return; }
  if (e.code === 'KeyI') { setInterlinear(!ilOn()); return; }
  if (e.code === 'KeyA' && collectSelection()) return;
  if (e.code === 'KeyN') {
    e.preventDefault();
    if (noteSelection()) return;
    if (S.openVerse !== null) void showNote(verseNoteTarget(S.openVerse));
    return;
  }
  // Enter: 단추나 링크에 포커스가 있으면 그것을 누르는 키다
  if (e.key === 'Enter' && !inDoc() && !(e.target instanceof Element && e.target.closest('button, a, [role="button"]'))) studySelection();
});

// 처리하지 못한 오류는 기록(앱 데이터 폴더의 logs)에 남긴다
const logError = (msg: string) => void call('log_write', { level: LOG_LEVEL.error, msg }).catch(() => {});
window.addEventListener('error', e => logError(`${e.message} (${e.filename}:${e.lineno})`));
window.addEventListener('unhandledrejection', e => logError(`${LOG_TEXT.unhandled}: ${e.reason instanceof Error ? e.reason.stack ?? e.reason.message : String(e.reason)}`));

// 창을 닫거나 가릴 때 아직 저장하지 않은 노트와 모음의 내 글을 저장한다.
// 닫기: 저장을 마친 뒤 닫는다. 저장하지 못했거나 2초 안에 끝나지 않으면 남은 글을 복구 파일에 남기고 닫는다.
// 복구 파일도 쓰지 못하면 닫지 않고 알린다(한 번 더 닫으면 그대로 닫는다)
let closeAnyway = false;
void getCurrentWindow().onCloseRequested(async ev => {
  await Promise.race([flushEdits(), new Promise(r => setTimeout(r, 2000))]);
  if (!hasUnsaved() || closeAnyway) return;
  const rescued = await Promise.race([rescueUnsaved(true).catch(() => null), new Promise<null>(r => setTimeout(() => r(null), 2000))]);
  if (rescued) return;
  ev.preventDefault();
  closeAnyway = true;
  toast(T.main.notClosed, { bad: true });
}).catch(() => {});
window.addEventListener('beforeunload', () => void flushEdits());
document.addEventListener('visibilitychange', () => { if (document.hidden) void flushEdits(); });

// 폴더(또는 manifest.json)를 창에 끌어다 놓으면 서재의 자료 넣기 창에서 검증한다
void getCurrentWebview().onDragDropEvent(e => {
  if (e.payload.type !== 'drop' || !e.payload.paths.length || isImporting()) return;
  showView('shelf');
  openImport(e.payload.paths[0]);
}).catch(() => {});

// ── 시작 ────────────────────────────────────────

type GoTarget = string | Resolved | null;

async function resolveGo(go: string | null): Promise<GoTarget> {
  return go ? (parseStrong(go) ?? await call('resolve', { input: go }).catch(() => null)) : null;
}

/** Strong 번호면 쓰인 곳과 단어 연구, 성구면 그 절로, 검색어면 검색 */
function openGo(target: GoTarget) {
  if (typeof target === 'string') openStrong(target);
  else if (target?.kind === 'passage') goPassage(target.passage);
  else if (target?.kind === 'search') void runSearch(target.query, 'all');
  else if (target?.kind === 'invalid') toast(target.message, { bad: true });
}

let start: Startup = { go: null, versions: null };
try {
  // 코어가 만드는 글(오류, 성구 표기)을 화면 언어로. 코어가 다른 언어로 열었으면 서가를 다시 읽는다(열지 못한 파일의 글)
  const changed = await call('set_lang', { lang: lang() }).catch(() => false);
  [S.books, S.lib, start] = await Promise.all([call('books'), call(changed ? 'reload_library' : 'library'), call('startup')]);
} catch {
  toast(T.main.runInApp, { bad: true });
}
// 하루 한 번 노트 백업(보관 폴더). 실패해도 앱은 연다
void call('user_backup', { stamp: stampNow().stamp, auto: true }).catch(e => console.warn(`${LOG_TEXT.autoBackup}:`, e));
// 노트 파일을 열지 못했으면(손상 등) 알리고 설정의 백업 되살리기로 안내한다
void call('note_count').catch(e => toast(String(e), { bad: true, action: { label: T.main.restoreBackup, run: () => showView('settings') } }));
// 설정에서 백업을 되살린 뒤 창을 다시 읽었으면 알린다(sessionStorage 'restored')
const restored = sessionStorage.getItem('restored');
sessionStorage.removeItem('restored');
if (restored) toast(restored);
// 지난번 창을 닫을 때 저장하지 못한 글을 복구 파일에 남겼으면 알린다
const rescued = takeRescued();
if (rescued) toast(T.main.rescued(rescued), { icon: 'alert', action: { label: T.main.openKeep, run: () => void call('keep_open', { backup: false }).catch(() => {}) } });
if (start.versions?.length) setJSON('versions', start.versions);

// 지난번 보기로 연다(설정은 성경 보기로. 없어진 자료 서가 보기는 서재로)
const saved = localStorage.getItem('view');
showView(saved === 'library' ? 'shelf' : saved && ['notes', 'collect', 'shelf'].includes(saved) ? saved as View : 'bible');

// 열 때 받은 --go 옵션: Strong 번호면 단어 연구, 성구면 그 절로(저장된 위치는 그리지 않는다), 아니면 검색
const target = await resolveGo(start.go);
startBible(typeof target === 'string' || target?.kind !== 'passage');
void refreshTop();
openGo(target);

// 앱을 또 띄우면(바로가기 등) 새 창 대신 그 옵션이 이 창으로 온다
void listen<Startup>('startup', async e => {
  if (e.payload.versions?.length) setJSON('versions', e.payload.versions);
  const t = await resolveGo(e.payload.go);
  if (t && typeof t !== 'string' && t.kind === 'passage' && S.view !== 'bible') showView('bible');
  openGo(t);
}).catch(() => {});
