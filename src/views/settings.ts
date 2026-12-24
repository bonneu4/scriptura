// 설정 보기(화면, 보관과 백업, 단축키, 정보)와 도구 막대의 보기 판(Aa), 단축키 창.

import { call, type BackupLine, type KeepInfo } from '../api';
import { getVersion } from '@tauri-apps/api/app';
import { $, el, h, btn, segmented, field, stampNow, kbd, timeText } from '../ui/dom';
import { icon, type IconName } from '../ui/icons';
import { dialog, closePopover, toast, fail } from '../ui/overlay';
import { S } from '../state';
import {
  prefs, THEMES, FONTS, MEASURES, LAYOUTS, PARALLELS, setTheme, setScale, scalePercent, setReadFont, setMeasure, setLayout, setParallel, onPrefs,
} from '../prefs';
import { flushEdits } from '../autosave';
import { rescueUnsaved } from '../unsaved';
import { nav } from '../nav';
import { T, LANGS, lang, saveLang, type Lang } from '../i18n';
import { BACKUP_MARK } from '../i18n/values';

const sec = (title: string, ...rows: HTMLElement[]) => h('section', 'set-sec', el('h2', 'set-h', title), ...rows);
const kv = (k: string, v: string) => h('div', '', el('span', 'kv-k', k), el('span', 'kv-v', v));

function scaleRow(): HTMLElement {
  const val = el('span', 'scale-v', scalePercent());
  const upd = () => { val.textContent = scalePercent(); };
  return h('div', 'stepper',
    btn({ icon: 'minus', title: T.settings.smaller, key: 'Ctrl+-', cls: 'ghost sm', onClick: () => { setScale(prefs.scale - 1); upd(); } }),
    val,
    btn({ icon: 'plus', title: T.settings.larger, key: 'Ctrl+=', cls: 'ghost sm', onClick: () => { setScale(prefs.scale + 1); upd(); } }));
}

export function viewPopover(): HTMLElement {
  const box = el('div', 'view-pop');
  const row = (label: string, ctl: HTMLElement) => h('div', 'pop-row', el('span', 'pop-l', label), ctl);
  box.append(
    h('div', 'pop-h', T.settings.view),
    row(T.settings.theme, segmented(THEMES, prefs.theme, setTheme)),
    row(T.settings.scale, scaleRow()),
    row(T.settings.font, segmented(FONTS, prefs.readFont, setReadFont)),
    row(T.settings.measure, segmented(MEASURES, prefs.measure, setMeasure)),
    h('div', 'pop-foot',
      btn({ icon: 'keyboard', text: T.settings.shortcuts, key: '?', cls: 'ghost sm', onClick: () => { closePopover(); openShortcuts(); } }),
      el('span', 'grow'),
      btn({ icon: 'settings', text: T.settings.openSettings, cls: 'ghost sm', onClick: () => { closePopover(); nav.showView('settings'); } })));
  return box;
}

// ── 설정 보기 ───────────────────────────────────

let built = false;

export function renderSettings() {
  const v = $('view-settings');
  if (!built) {
    onPrefs(() => { if (S.view === 'settings') draw(); });
    built = true;
  }
  draw();
  function draw() {
    const keep = v.querySelector('.scroll')?.scrollTop ?? 0;
    // 설정을 바꾸면 다시 그린다. 키보드로 고르던 중이면 같은 자리의 단추로 포커스를 되돌린다
    const ctl = 'button, input, select';
    const focusAt = [...v.querySelectorAll<HTMLElement>(ctl)].indexOf(document.activeElement as HTMLElement);
    const bar = el('header', 'bar');
    bar.append(h('span', 'bar-title', icon('settings'), T.settings.title));
    const page = el('div', 'doc-in settings');
    const themes = el('div', 'theme-cards');
    for (const t of THEMES) {
      const c = el('button', `theme-card t-${t.value}${prefs.theme === t.value ? ' on' : ''}`);
      c.append(h('span', 'theme-sw', el('i'), el('i'), el('i')), el('span', 'theme-n', t.label));
      c.addEventListener('click', () => setTheme(t.value));
      themes.append(c);
    }
    const row = (label: string, sub: string, ctl: HTMLElement) => h('div', 'set-row', h('div', 'set-l', el('div', 'set-t', label), sub ? el('div', 'set-s', sub) : ''), ctl);
    page.append(
      sec(T.settings.screen,
        row(T.lang.label, T.lang.sub, segmented(LANGS, lang(), l => void changeLang(l))),
        h('div', 'set-row col', h('div', 'set-l', el('div', 'set-t', T.settings.theme), el('div', 'set-s', T.settings.themeSub)), themes),
        row(T.settings.font, T.settings.fontSub, segmented(FONTS, prefs.readFont, setReadFont)),
        row(T.settings.scale, T.settings.scaleSub, scaleRow()),
        row(T.settings.measure, T.settings.measureSub, segmented(MEASURES, prefs.measure, setMeasure)),
        row(T.settings.layout, T.settings.layoutSub, segmented(LAYOUTS, prefs.layout, setLayout)),
        row(T.settings.parallel, T.settings.parallelSub, segmented(PARALLELS, prefs.parallel, setParallel)),
      ),
      keepSection(),
      sec(T.settings.shortcuts, shortcutTable()),
      infoSection(),
    );
    const body = el('div', 'scroll');
    body.append(page);
    v.replaceChildren(bar, body);
    body.scrollTop = keep;
    if (focusAt >= 0) v.querySelectorAll<HTMLElement>(ctl)[focusAt]?.focus({ preventScroll: true });
  }
}

/** 창을 다시 읽기 전에: 쓰던 글을 저장하고, 저장하지 못한 글은 복구 파일에 남긴다(다시 연 뒤 알린다) */
async function saveBeforeReload() {
  await flushEdits();
  await rescueUnsaved(true);
}

/** 화면 언어를 바꾼다: 쓰던 글을 저장하고 창을 다시 읽는다(코어에는 다시 열 때 main.ts 가 알린다) */
export async function changeLang(l: Lang) {
  if (l === lang()) return;
  try { await saveBeforeReload(); } catch (e) { fail(e); return; }
  saveLang(l);
  location.reload();
}

/** 노트 파일을 지금 백업한다(쓰던 노트를 먼저 저장한다) */
export async function backupNow() {
  await flushEdits();
  const path = await call('user_backup', { stamp: stampNow().stamp, auto: false });
  toast(T.settings.backedUp(path ?? ''));
}

/** 보관과 백업: 노트 마크다운 내보내기, 백업, 보관 폴더 */
function keepSection(): HTMLElement {
  const info = el('div', 'kv-lines');
  const show = (k: KeepInfo) => info.replaceChildren(
    kv(T.settings.keepDir, k.dir), kv(T.settings.backups, k.backups ? T.settings.backupCount(k.backups, k.last ?? '') : T.settings.none));
  const refresh = () => void call('keep_get').then(show, e => fail(e));
  const act = (iconName: IconName, text: string, title: string, run: () => Promise<void>) => {
    const b = btn({ icon: iconName, text, title, cls: 'sm secondary' });
    b.addEventListener('click', async () => {
      b.disabled = true;
      await flushEdits();
      try { await run(); } catch (e) { fail(e); }
      b.disabled = false;
    });
    return b;
  };
  const acts = h('div', 'btn-row',
    act('download', T.settings.exportNotes, T.settings.exportNotesSub, async () => {
      const path = await call('note_export', stampNow());
      toast(T.settings.exported(path), { icon: 'download' });
    }),
    act('copy', T.settings.backupNow, T.settings.backupNowSub, async () => {
      await backupNow();
      refresh();
    }),
    act('folderOpen', T.settings.openKeep, T.settings.openSub, () => call('keep_open', { backup: false })),
    act('folderOpen', T.settings.openBackup, T.settings.openSub, () => call('keep_open', { backup: true })),
    act('history', T.settings.restore, T.settings.restoreSub, async () => openRestore()));
  const f = field(T.settings.newKeep, 'folderOpen');
  const apply = act('check', T.settings.change, T.settings.changeSub, async () => {
    show(await call('keep_set', { dir: f.input.value }));
    toast(T.settings.keepChanged);
  });
  refresh();
  return sec(T.settings.keepSection, info, acts, h('div', 'set-row col', h('div', 'set-l', el('div', 'set-t', T.settings.changeKeep)), h('div', 'inline-form', f.box, apply)),
    el('p', 'muted small', T.settings.keepNote));
}

/** 백업 파일 이름 → 어떤 백업인지 */
function backupKind(name: string): string {
  if (name.includes(BACKUP_MARK.auto)) return T.settings.kindAuto;
  if (name.includes(BACKUP_MARK.hand)) return T.settings.kindHand;
  if (name.includes(BACKUP_MARK.beforeRestore)) return T.settings.kindBeforeRestore;
  if (name.includes(BACKUP_MARK.beforeUpgrade)) return T.settings.kindBeforeUpgrade;
  if (name.includes(BACKUP_MARK.damaged)) return T.settings.kindDamaged;
  return T.settings.kindOther;
}

const sizeText = (n: number) => n < 1024 * 1024 ? `${Math.max(1, Math.round(n / 1024))}KB` : `${(n / 1024 / 1024).toFixed(1)}MB`;

/** 백업 되살리기: 백업 하나를 고르면 지금 노트 파일을 「되살리기 전」 백업으로 남기고 그 백업으로 바꾼 뒤 창을 다시 읽는다 */
async function openRestore() {
  const list: BackupLine[] = await call('backup_list');
  const body = el('div', 'restore');
  let pick: BackupLine | null = null;
  const run = btn({ icon: 'history', text: T.settings.restoreRun, cls: 'danger' });
  run.disabled = true;
  if (!list.length) body.append(el('p', 'muted', T.settings.noBackups));
  else {
    const rows = segmented(list.map(b => ({ value: b.name, label: `${timeText(b.modified)} · ${backupKind(b.name)}`, count: sizeText(b.size), title: b.name })), '', v => {
      pick = list.find(b => b.name === v) ?? null;
      run.disabled = !pick;
    }, 'full restore-list');
    rows.setAttribute('aria-label', T.settings.restoreList);
    (rows.firstElementChild as HTMLElement | null)?.setAttribute('tabindex', '0');
    body.append(rows);
  }
  const note = el('p', 'muted small', T.settings.restoreNote);
  body.append(note);
  const cancel = btn({ text: T.settings.close, cls: 'secondary' });
  const d = dialog(T.settings.restoreTitle, body, { cls: 'dlg-restore', sub: T.settings.restoreTitleSub, actions: [cancel, run], canClose: () => !run.classList.contains('busy') });
  cancel.addEventListener('click', d.close);
  run.addEventListener('click', async () => {
    if (!pick) return;
    run.disabled = true;
    run.classList.add('busy');
    try {
      await saveBeforeReload();
      const n = await call('user_restore', { name: pick.name, stamp: stampNow().stamp });
      sessionStorage.setItem('restored', T.settings.restored(n));
      location.reload();
    } catch (e) {
      run.classList.remove('busy');
      run.disabled = false;
      note.className = 'notice bad';
      note.textContent = T.settings.restoreFailed(String(e));
    }
  });
}

const SITE = 'https://etherealsoft.pages.dev/apps/scriptura/';

function infoSection(): HTMLElement {
  const info = el('div', 'kv-lines');
  info.append(kv(T.settings.site, SITE), kv(T.settings.dataDir, S.lib.dir));
  void call('note_file').then(p => info.append(kv(T.settings.noteFile, p)), () => {});
  void getVersion().then(ver => info.prepend(kv(T.settings.version, `Scriptura ${ver}`)), () => {});
  return sec(T.settings.info, info);
}

// ── 단축키 ──────────────────────────────────────

const K = T.settings.keys;
const SHORTCUTS: [string, string[][]][] = [
  [K.move, [[K.palette, 'Ctrl', 'K'], [K.paletteShort, '/'], [K.navigator, 'G'], [K.chapters, '[', ']'], [K.history, 'Alt', 'Left', 'Right'], [K.bible, 'Ctrl', '1'], [K.notes, 'Ctrl', '3'], [K.collect, 'Ctrl', '4'], [K.shelf, 'Ctrl', '5'], [K.settings, 'Ctrl', ',']]],
  [K.text, [[K.pickVerse, K.clickVerse], [K.pickByKey, 'Ctrl', 'K'], [K.extend, 'Shift', K.clickVerse], [K.stepPick, 'Up', 'Down'], [K.extendPick, 'Shift', 'Up', 'Down'], [K.firstLast, 'Home', 'End'], [K.study, K.clickVerse], [K.studyPicked, 'Enter'], [K.copy, 'Ctrl', 'C'], [K.collectIt, 'A'], [K.note, 'N'], [K.interlinear, 'I']]],
  [K.list, [[K.toggle, 'Ctrl', '2'], [K.stepResult, 'Up', 'Down'], [K.pickResult, 'Ctrl', K.click], [K.pickTo, 'Shift', K.click]]],
  [K.panel, [[K.stepVerse, ',', '.'], [K.panels, 'Ctrl', 'Shift', '2']]],
  [K.screen, [[K.zoom, 'Ctrl', '=', '-'], [K.zoomReset, 'Ctrl', '0'], [K.escape, 'Esc'], [K.showKeys, '?']]],
];

function shortcutTable(): HTMLElement {
  const box = el('div', 'keys');
  for (const [group, rows] of SHORTCUTS) {
    const sec = h('div', 'keys-g', el('div', 'keys-h', group));
    for (const [label, ...keys] of rows) sec.append(h('div', 'keys-r', el('span', '', label), h('span', 'keys-k', kbd(...keys))));
    box.append(sec);
  }
  return box;
}

export function openShortcuts() {
  dialog(T.settings.shortcuts, shortcutTable(), { cls: 'dlg-keys', sub: T.settings.shortcutsSub });
}
