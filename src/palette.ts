// 위 막대의 입력 칸(Ctrl+K, /): 성구 이동, 책, Strong 번호, 검색, 노트, 명령을 칸 하나에서 한다. 쓰는 동안 아래에 후보가 나온다.
// 묶음 차례(성구 → 책 → 원어 번호 → 찾기 → 뜻으로 찾은 원어 → 노트 → 명령)와 묶음 안 차례는 고정이다. 점수로 줄 세우지 않는다.
// 입력을 짐작하지 않는다: 성구로 읽히지 않으면 코어가 준 바른 형식 안내를 보인다.

import { call, type Book, type NoteLine } from './api';
import { $, el, h, btn, kbd } from './ui/dom';
import { icon, type IconName } from './ui/icons';
import { S, chapterCount, flag, langStrong, parseStrong, recentName, recents, setFlag } from './state';
import { T, LANGS, lang } from './i18n';
import { prefs, setTheme, setScale, setReadFont, THEMES } from './prefs';
import { go, goPassage, goRecent, toggleInterlinear } from './views/bible';
import { normName } from './views/bible/pickers';
import { ilOn } from './views/bible/state';
import { isSplit, setList, setSplit, showView, splitFits, VIEWS } from './shell';
import { pastFinds, runSearch, runStrong } from './views/search';
import { showStrong } from './panel/word';
import { noteTargetFor, showNote } from './panel/note';
import { openImport } from './views/import';
import { openFetch } from './views/shelf';
import { backupNow, changeLang, openShortcuts } from './views/settings';
import { openNotesTag } from './views/notes';
import { fail } from './ui/overlay';
import { newest } from './ui/paging';

type Row = { group: string; icon: IconName; title: string | Node; sub?: string; hint?: string; run: () => void; complete?: string };

/** 책 이름 자동완성: 입력이 책 이름의 앞부분처럼 보이면(숫자 1~3 + 글자) 그 글자로 시작하는 책(6권까지) */
function bookMatches(q: string): { book: Book; en: boolean }[] {
  if (!/^\s*[1-3]?\s*[가-힣A-Za-z][가-힣A-Za-z ]*$/.test(q)) return [];
  const k = normName(q);
  const out: { book: Book; en: boolean; exact: boolean }[] = [];
  for (const b of S.books) {
    const ko = [b.ko_name, b.ko_abbr].map(normName);
    const en = [b.en_name, b.en_abbr, b.code].map(normName);
    const hitKo = ko.some(n => n.startsWith(k));
    const hitEn = !hitKo && en.some(n => n.startsWith(k));
    if (!hitKo && !hitEn) continue;
    out.push({ book: b, en: hitEn, exact: [...ko, ...en].includes(k) });
  }
  // 이름이 꼭 같은 책이 먼저, 그다음 성경 순서
  return out.sort((a, b) => Number(b.exact) - Number(a.exact) || a.book.num - b.book.num).slice(0, 6);
}

const P = T.palette;
const COMMANDS = (): Row[] => [
  ...VIEWS.map(v => ({ group: P.cmd, icon: v.icon, title: P.show(v.label), hint: v.key, run: () => showView(v.view) })),
  { group: P.cmd, icon: 'settings', title: P.settings, hint: 'Ctrl+,', run: () => showView('settings') },
  { group: P.cmd, icon: 'languages', title: ilOn() ? P.interlinearOff : P.interlinearOn, hint: 'I', run: toggleInterlinear },
  { group: P.cmd, icon: 'textSearch', title: S.list ? P.listClose : P.listOpen, hint: 'Ctrl+2', run: () => setList(!S.list, true) },
  ...(splitFits() ? [{ group: P.cmd, icon: 'panels2', title: isSplit() ? P.splitOne : P.splitTwo, hint: 'Ctrl+Shift+2', run: () => setSplit(!isSplit()) } as Row] : []),
  ...THEMES.map((t): Row => ({ group: P.cmd, icon: t.icon, title: P.theme(t.label), run: () => setTheme(t.value) })),
  { group: P.cmd, icon: 'plus', title: P.larger, hint: 'Ctrl+=', run: () => setScale(prefs.scale + 1) },
  { group: P.cmd, icon: 'minus', title: P.smaller, hint: 'Ctrl+-', run: () => setScale(prefs.scale - 1) },
  { group: P.cmd, icon: 'type', title: P.font(prefs.readFont === 'serif' ? T.prefs.sans : T.prefs.serif), run: () => setReadFont(prefs.readFont === 'serif' ? 'sans' : 'serif') },
  { group: P.cmd, icon: 'layers', title: P.newCollection, run: async () => { await call('collect_new', { title: '' }).catch(fail); showView('collect'); } },
  { group: P.cmd, icon: 'download', title: P.fetch, run: () => openFetch() },
  { group: P.cmd, icon: 'upload', title: P.import, run: () => { showView('shelf'); openImport(); } },
  { group: P.cmd, icon: 'copy', title: P.backup, run: () => void backupNow().catch(fail) },
  { group: P.cmd, icon: 'keyboard', title: P.shortcuts, hint: '?', run: () => openShortcuts() },
  ...LANGS.filter(l => l.value !== lang()).map((l): Row => ({ group: P.cmd, icon: 'languages', title: P.lang(l.label), run: () => void changeLang(l.value) })),
];

/** 명령만 찾을 때 맨 앞에 쓰는 글자 */
const CMD = '>';

let host: HTMLElement, input: HTMLInputElement, drop: HTMLElement, list: HTMLElement;
let open = false;
/** 열 때 포커스가 있던 곳(닫으면 되돌린다) */
let returnTo: HTMLElement | null = null;
let rows: Row[] = [];
let picked = 0;
let timer = 0;
/** 지금 하는 찾기(끝나면 null). 끝나기 전의 rows 는 앞 글의 후보다 */
let finding: Promise<void> | null = null;
const seq = newest();

export const paletteOpen = () => open;

/** 위 막대의 입력 칸과, 좁은 창에서 그것을 여는 단추를 만든다(main.ts 가 한 번 부른다) */
export function commandBox(): { box: HTMLElement; mini: HTMLButtonElement } {
  host = el('div', 'cmd');
  input = el('input', 'cmd-q');
  input.id = 'cmd';
  input.type = 'text';
  input.spellcheck = false;
  input.autocomplete = 'off';
  input.placeholder = P.placeholder;
  input.setAttribute('aria-label', P.label);
  input.setAttribute('role', 'combobox');
  input.setAttribute('aria-controls', 'pal-list');
  input.setAttribute('aria-expanded', 'false');
  list = el('div', 'pal-list');
  list.id = 'pal-list';
  list.setAttribute('role', 'listbox');
  list.setAttribute('aria-label', P.list);
  drop = h('div', 'cmd-drop', list, h('div', 'pal-foot',
    h('span', '', kbd('Up', 'Down'), P.pick), h('span', '', kbd('Enter'), P.open), h('span', '', kbd('Tab'), P.complete), el('span', 'grow'), h('span', '', kbd('Esc'), P.close)));
  drop.hidden = true;
  host.append(icon('search'), input, h('span', 'cmd-k', kbd('Ctrl', 'K')), drop);
  // 칸의 빈 곳(돋보기 등)을 눌러도 쓸 수 있게
  host.addEventListener('pointerdown', e => {
    if (e.target === input || drop.contains(e.target as Node)) return;
    e.preventDefault();
    openPalette();
  });
  // 목록의 여백이나 스크롤 막대를 눌러도 입력 칸의 포커스를 지킨다
  drop.addEventListener('pointerdown', e => e.preventDefault());
  input.addEventListener('focus', () => { if (!open) start(null); });
  // 다른 창으로 갔을 뿐이면 쓰던 글을 그대로 둔다
  input.addEventListener('blur', () => { if (document.hasFocus()) closePalette(false); });
  // 글자를 칠 때마다(한글 조합 중에도) 묻지 않고, 잠깐 멈추면 찾는다
  input.addEventListener('input', () => { window.clearTimeout(timer); timer = window.setTimeout(() => void refind(), 90); });
  input.addEventListener('keydown', onKey);

  const mini = el('button', 'tb cmd-mini');
  mini.append(icon('search'));
  mini.title = P.mini;
  mini.setAttribute('aria-label', P.miniLabel);
  mini.addEventListener('click', () => openPalette());
  return { box: host, mini };
}

function start(from: HTMLElement | null) {
  open = true;
  returnTo = from;
  drop.hidden = false;
  input.setAttribute('aria-expanded', 'true');
  $('app').classList.add('cmd-open');
  void refind();
}

function refind(): Promise<void> {
  window.clearTimeout(timer);
  timer = 0;
  const p = update().finally(() => { if (finding === p) finding = null; });
  finding = p;
  return p;
}

/** 후보가 지금 글의 것일 때 f 를 부른다: 찾는 중이면 끝난 뒤에(그 사이 닫거나 글을 고쳤으면 부르지 않는다) */
function whenFound(f: () => void) {
  const p = timer ? refind() : finding;
  if (!p) { f(); return; }
  const q = input.value;
  void p.then(() => { if (open && input.value === q) f(); });
}

/** 입력 칸으로 간다(Ctrl+K, /). 닫으면 있던 곳으로 돌아온다 */
export function openPalette() {
  if (!open) {
    const a = document.activeElement;
    start(a instanceof HTMLElement && a !== document.body ? a : null);
  }
  input.focus();
  input.select();
}

/** 닫고 비운다. back = 열기 전에 있던 곳으로 포커스를 되돌린다 */
export function closePalette(back = true) {
  if (!open) return;
  open = false;
  window.clearTimeout(timer);
  timer = 0;
  seq();
  drop.hidden = true;
  input.value = '';
  rows = [];
  input.setAttribute('aria-expanded', 'false');
  input.removeAttribute('aria-activedescendant');
  $('app').classList.remove('cmd-open');
  const to = returnTo;
  returnTo = null;
  if (!back) return;
  if (to?.isConnected && to.offsetParent !== null) to.focus({ preventScroll: true });
  else input.blur();
}

/** 후보를 그린다. tip = 안내 한 줄. first 면 맨 위(틀린 성구), 아니면 맨 아래 */
function draw(tip?: HTMLElement, first = false) {
  list.replaceChildren();
  if (tip && first) list.append(tip);
  let group = '';
  rows.forEach((r, i) => {
    if (r.group !== group) { group = r.group; list.append(el('div', 'pal-g', group)); }
    const row = el('div', `pal-row${i === picked ? ' on' : ''}`);
    row.id = `pal-${i}`;
    row.setAttribute('role', 'option');
    row.setAttribute('aria-selected', String(i === picked));
    const ic = el('span', 'pal-ic');
    ic.append(icon(r.icon));
    const t = el('span', 'pal-t');
    t.append(r.title);
    if (r.sub) t.append(h('span', 'pal-sub', r.sub));
    row.append(ic, t);
    if (r.hint) row.append(el('span', 'pal-hint', r.hint));
    row.addEventListener('click', () => choose(i));
    // 마우스가 실제로 움직였을 때만 고른다(가만히 있는 마우스 아래 줄이 저절로 골라지지 않게)
    row.addEventListener('pointermove', e => { if ((e.movementX || e.movementY) && picked !== i) { picked = i; mark(); } });
    list.append(row);
  });
  if (tip && !first) list.append(tip);
  list.scrollTop = 0;
  if (rows.length) input.setAttribute('aria-activedescendant', `pal-${picked}`);
  else input.removeAttribute('aria-activedescendant');
}

function mark() {
  for (const [i, r] of [...list.querySelectorAll('.pal-row')].entries()) {
    r.classList.toggle('on', i === picked);
    r.setAttribute('aria-selected', String(i === picked));
  }
  list.querySelector('.pal-row.on')?.scrollIntoView({ block: 'nearest' });
  input.setAttribute('aria-activedescendant', `pal-${picked}`);
}

function choose(i: number) {
  const r = rows[i];
  if (!r) return;
  closePalette();
  r.run();
}

function onKey(e: KeyboardEvent) {
  if (e.isComposing) return;
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault();
    if (!rows.length) return;
    picked = (picked + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length;
    mark();
  } else if (e.key === 'Enter') {
    e.preventDefault();
    whenFound(() => choose(picked));
  } else if (e.key === 'Tab') {
    // 책 이름 채우기. 채울 것이 없어도 포커스는 입력 칸 밖으로 나가지 않는다
    e.preventDefault();
    whenFound(() => {
      const r = rows[picked];
      if (r?.complete) { input.value = r.complete; void refind(); }
    });
  } else if (e.key === 'Escape') {
    e.preventDefault();
    e.stopPropagation();
    closePalette();
  }
}

/** 빈 칸일 때의 도움말. 닫으면 다시 보이지 않는다 */
const helpTip = () => flag('palHelpOff') ? undefined : h('div', 'pal-tip', el('span', 'grow', P.help),
  btn({ icon: 'x', title: P.helpClose, cls: 'ghost sm', onClick: () => { setFlag('palHelpOff', true); void refind(); } }));

async function update() {
  const fresh = seq();
  const q = input.value.trim();
  const out: Row[] = [];
  let tip: HTMLElement | undefined;
  const show = (t?: HTMLElement, first = false) => { rows = out; picked = 0; draw(t, first); };
  if (q.startsWith(CMD)) {
    const k = normName(q.slice(CMD.length));
    for (const c of COMMANDS()) if (normName(c.title as string).includes(k)) out.push(c);
    show(out.length ? undefined : h('div', 'pal-tip', P.noCommand));
    return;
  }
  if (!q) {
    for (const r of recents().slice(0, 5)) {
      out.push({ group: P.recent, icon: 'history', title: recentName(r), run: () => goRecent(r) });
    }
    for (const f of pastFinds(5)) out.push({ group: P.past, icon: f.strong ? 'languages' : 'textSearch', title: f.name, run: f.run });
    show(helpTip());
    return;
  }
  // 성구 판정, 노트 찾기, 뜻으로 원어 낱말 찾기(한글 낱말 하나일 때만)를 함께
  const word = /^[가-힣]+$/.test(q);
  const [r, notes, meant] = await Promise.all([
    call('resolve', { input: q }).catch(() => null),
    call('note_list', { query: q }).catch((): NoteLine[] => []),
    word ? call('strong_find', { query: q }).catch(() => []) : [],
  ]);
  if (!fresh()) return;
  if (r?.kind === 'passage') {
    const p = r.passage;
    out.push({ group: P.passage, icon: 'arrowRight', title: h('span', '', h('b', '', r.full_label), P.goTo), hint: 'Enter', run: () => goPassage(p) });
  } else if (r?.kind === 'invalid') {
    tip = h('div', 'pal-tip bad', icon('alert'), el('span', '', r.message));
  }
  for (const m of bookMatches(q)) {
    const b = m.book;
    const name = m.en ? b.en_name : b.ko_name;
    const sub = m.en && lang() === 'ko' ? b.ko_name : `${m.en ? b.en_abbr : b.ko_abbr} · ${chapterCount(b)}`;
    out.push({ group: P.book, icon: 'bookOpen', title: h('b', '', name), sub, complete: `${name} `, run: () => go({ book: b.num, chapter: 1 }) });
  }
  // Strong 번호(H7225, g26, H07225): 쓰인 곳은 검색 칸에, 단어 연구는 연구 칸에
  const s = parseStrong(q);
  if (s) out.push({ group: P.original, icon: 'languages', title: h('span', '', h('b', '', s), P.strongUses), hint: 'Enter', run: () => openStrong(s) });
  // 찾기(#태그는 노트에서)
  if (q.startsWith('#') && q.length > 1) {
    out.push({ group: P.find, icon: 'hash', title: h('span', '', h('b', '', q), P.tagNotes), run: () => { showView('notes'); openNotesTag(q.slice(1)); } });
  } else if (r?.kind !== 'passage' && !s) {
    out.push({ group: P.find, icon: 'textSearch', title: h('span', '', P.inBible, h('b', '', `'${q}'`), P.findEnd, T.search.inBibleEnd), run: () => void runSearch(q, 'all', 'bible') });
    out.push({ group: P.find, icon: 'fileText', title: h('span', '', P.inDocs, h('b', '', `'${q}'`), P.findEnd, T.search.inDocsEnd), sub: P.docKinds, run: () => void runSearch(q, 'all', 'docs') });
  }
  // 뜻이 이 낱말로 시작하는 원어
  for (const m of meant) {
    const w = el('span', 'pal-w', m.word);
    langStrong(w, m.key);
    out.push({ group: P.byMeaning, icon: 'languages', title: h('span', '', h('b', '', m.key), ' ', w), sub: m.gloss, run: () => openStrong(m.key) });
  }
  for (const n of notes.slice(0, 5)) {
    out.push({ group: P.notes, icon: 'notebook', title: h('b', '', n.label), sub: n.preview, run: () => void showNote(noteTargetFor(n.target, n.label)) });
  }
  const k = normName(q);
  for (const c of COMMANDS()) if (normName(c.title as string).includes(k)) out.push(c);
  const bad = tip !== undefined;
  if (!out.length && !tip) tip = h('div', 'pal-tip', P.nothing);
  show(tip, bad);
}

export function openStrong(s: string) {
  showStrong(s);
  void runStrong(s);
}
