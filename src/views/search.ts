// 검색 칸(왼쪽): 낱말 검색(성경의 절, 자료의 글)과 Strong 번호의 쓰임. 결과를 눌러도 칸은 그대로 있고 가운데 본문만 옮겨 간다.
// 낱말과 번호는 위 입력 칸(palette.ts)에서 받는다. 성구 판정·검색·찾은 곳 표시는 코어가 한다.

import { call, type DocHit, type DocSearchView, type Hit, type Run, type SearchView, type WordStudy } from '../api';
import { $, el, h, btn, empty, segmented, select, busy } from '../ui/dom';
import { icon } from '../ui/icons';
import { copyText, fail, menu } from '../ui/overlay';
import { Pager, newest } from '../ui/paging';
import { glossVersion, runsFrag, runsText } from '../render';
import { S, bibles, bookNameOf, firstVersion, getJSON, infoOf, isStrong, langOf, langStrong, listCovers, searchId, setJSON, shownIds, titleOf } from '../state';
import { collectMany } from '../collecting';
import { on } from '../events';
import { nav } from '../nav';
import { openMention } from '../panel/entry';
import { strongBrief } from '../panel/words';
import { T, num } from '../i18n';
import { KIND } from '../i18n/values';

export type SearchMode = 'bible' | 'docs';
let mode: SearchMode = localStorage.getItem('searchMode') === 'docs' ? 'docs' : 'bible';

/** 찾은 것 하나: 낱말(검색어와 범위)이나 Strong 번호(책, 번역어로 거르기) */
type Find = { kind: 'text'; query: string; scope: string } | { kind: 'strong'; strong: string; book: number | null; gloss: [string, string] | null };
type Result =
  | { kind: 'text'; find: Extract<Find, { kind: 'text' }>; id: string | undefined; bv: SearchView | string; dv: DocSearchView | string; lib: typeof S.lib }
  | { kind: 'strong'; find: Extract<Find, { kind: 'strong' }>; study: WordStudy };

/** 지금 칸에 보이는 결과(보기를 바꿔도 다시 찾지 않는다) */
let last: Result | null = null;
const seq = newest();
const SHOW_STEP = 200;

// ── 지난 검색 ───────────────────────────────────

const HISTORY = 20;
/** 저장돼 있던 지난 검색이 쓸 수 있는 것인가 */
function isFind(x: unknown): x is Find {
  const f = x as { kind?: unknown; query?: unknown; strong?: unknown } | null;
  return f?.kind === 'text' ? typeof f.query === 'string' : f?.kind === 'strong' && typeof f.strong === 'string' && isStrong(f.strong);
}
let past: Find[] = getJSON<unknown[]>('searches', []).filter(isFind);
/** 지금 보이는 것이 past 의 몇째인가(-1 = 아직 없음) */
let at = -1;

const sameFind = (a: Find, b: Find) => a.kind === 'text' ? b.kind === 'text' && a.query === b.query : b.kind === 'strong' && a.strong === b.strong;
const findName = (f: Find) => f.kind === 'text' ? f.query : f.strong;

/** 새로 찾은 것은 맨 앞에(같은 것은 하나만). 범위만 바꾼 것은 그 자리에서 고친다 */
function remember(f: Find) {
  const now = past[at];
  if (now && sameFind(now, f)) past[at] = f;
  else {
    past = [f, ...past.filter(x => !sameFind(x, f))].slice(0, HISTORY);
    at = 0;
  }
  setJSON('searches', past);
  paintPast();
}

/** 지난 검색으로(1 = 더 앞, -1 = 더 나중) */
function walkPast(d: 1 | -1) {
  const f = past[at + d];
  if (f) openPast(at + d);
}
function openPast(i: number) {
  const f = past[i];
  if (!f) return;
  at = i;
  void find(f);
}

export const pastFinds = (n: number) => past.slice(0, n).map(f => ({ name: findName(f), strong: f.kind === 'strong', run: () => { nav.setList(true); openPast(past.indexOf(f)); } }));

// ── 칸 ──────────────────────────────────────────

let older: HTMLButtonElement, newer: HTMLButtonElement, pastBtn: HTMLButtonElement;
let built = false;
/** 화살표로 줄을 옮겨 본문을 따라가게 하는 중 */
let walking = false;

function build() {
  older = btn({ icon: 'chevronLeft', title: T.search.older, cls: 'ghost sm', onClick: () => walkPast(1) });
  newer = btn({ icon: 'chevronRight', title: T.search.newer, cls: 'ghost sm', onClick: () => walkPast(-1) });
  pastBtn = btn({ icon: 'history', title: T.search.pastList, cls: 'ghost sm', onClick: () => menu(pastBtn, past.map((f, i) => ({
    icon: f.kind === 'strong' ? 'languages' as const : 'textSearch' as const, text: findName(f), run: () => openPast(i),
  }))) });
  pastBtn.setAttribute('aria-haspopup', 'menu');
  $('list-head').append(h('span', 'bar-title', icon('textSearch'), T.search.title), el('span', 'grow'), older, newer, pastBtn,
    btn({ icon: 'x', title: T.search.close, key: 'Ctrl+2', cls: 'ghost sm', onClick: () => nav.setList(false) }));
  // 결과 목록에서 위·아래 화살표: 줄을 옮기면 본문도 따라간다(빨리 넘기면 멈춘 줄만)
  let timer = 0;
  $('search-body').addEventListener('keydown', e => {
    const t = e.target as HTMLElement;
    if (!t.classList.contains('res-row') || (e.key !== 'ArrowDown' && e.key !== 'ArrowUp')) return;
    e.preventDefault();
    const rows = [...$('search-body').querySelectorAll<HTMLElement>('.res-row')];
    const next = rows[rows.indexOf(t) + (e.key === 'ArrowDown' ? 1 : -1)];
    if (!next) return;
    next.focus();
    window.clearTimeout(timer);
    if (!next.classList.contains('doc')) timer = window.setTimeout(() => {
      if (document.activeElement !== next) return;
      walking = true;
      next.click();
      walking = false;
    }, 160);
  });
  built = true;
  paintPast();
}

function paintPast() {
  if (!built) return;
  older.disabled = at + 1 >= past.length;
  newer.disabled = at <= 0;
  pastBtn.disabled = past.length === 0;
}

/** 검색 칸을 열 때. focus = 지금 결과(없으면 위 입력 칸)로 포커스 */
export function renderSearch(focus = false) {
  if (!built) build();
  if (!last) $('search-body').replaceChildren(empty('textSearch', T.search.emptyTitle, T.search.emptySub));
  if (!focus) return;
  const row = $('search-body').querySelector<HTMLElement>('.res-row.on') ?? $('search-body').querySelector<HTMLElement>('.res-row');
  if (row) { row.focus(); row.scrollIntoView({ block: 'nearest' }); }
  else $('cmd').focus();
}

/** 낱말로 찾는다. m 을 주면 성경·자료 쪽을 그것으로 */
export async function runSearch(query: string, scope: string, m?: SearchMode) {
  if (m) setMode(m);
  if (!S.list) nav.setList(true);
  await find({ kind: 'text', query, scope });
  toFirst();
}

/** 새로 찾은 뒤 화살표로 바로 훑을 수 있게 첫 줄에 포커스를 둔다(다른 곳에 포커스가 있으면 두지 않는다) */
function toFirst() {
  const a = document.activeElement;
  if (!a || a === document.body) $('search-body').querySelector<HTMLElement>('.res-row')?.focus({ preventScroll: true });
}

export async function runStrong(strong: string) {
  if (!S.list) nav.setList(true);
  await find({ kind: 'strong', strong, book: null, gloss: null });
  toFirst();
}

function setMode(m: SearchMode) {
  mode = m;
  localStorage.setItem('searchMode', m);
}

const studyArgs = (f: Extract<Find, { kind: 'strong' }>, offset: number, all = false) => ({ strong: f.strong, book: f.book, gloss: f.gloss, version: firstVersion() ?? null, offset, all });

/** 찾고 그린다. 자료 쪽은 범위·역본과 상관없으므로 검색어와 서가가 같으면 다시 찾지 않는다 */
async function find(f: Find) {
  const fresh = seq();
  remember(f);
  const done = busy($('search-body'));
  let r: Result;
  if (f.kind === 'strong') {
    try { r = { kind: 'strong', find: f, study: await call('word_study', studyArgs(f, 0)) }; }
    catch (e) { done(); if (fresh()) fail(e, T.search.usesFailed); return; }
  } else {
    const id = searchId();
    const lib = S.lib;
    const sameDocs = last?.kind === 'text' && last.find.query === f.query && last.lib === lib && typeof last.dv !== 'string' ? last.dv : null;
    const [bv, dv] = await Promise.all([
      id ? call('search', { query: f.query, id, scope: f.scope }).catch(e => String(e)) : Promise.resolve(T.search.noVersion),
      sameDocs ?? call('search_docs', { query: f.query, id: null, offset: 0 }).catch(e => String(e)),
    ]);
    r = { kind: 'text', find: f, id, bv, dv, lib };
  }
  done();
  if (!fresh()) return;
  last = r;
  draw();
}

function draw() {
  if (!last) return;
  clearPicks();
  rows = [];
  listed = null;
  const body = $('search-body');
  body.replaceChildren(...(last.kind === 'strong' ? strongResults(last.find, last.study) : textResults(last)));
  body.parentElement!.scrollTop = 0;
}

// ── 절 줄(낱말 검색과 Strong 쓰임이 함께 쓴다) ──

type VerseRow = { anchor: number; label: string; text: string; id: string | undefined; box: HTMLElement; check: HTMLInputElement };
let rows: VerseRow[] = [];
/** 지금 목록이 낱말 검색 결과면 그 결과와, 줄을 더 그리는 함수(본문의 앞·다음 결과를 따라간다) */
let listed: { hits: Hit[]; more: () => void } | null = null;

function verseRow(o: { anchor: number; label: string; text: string; id: string | undefined; body: Node; cls?: string; open: () => void }): HTMLElement {
  const check = el('input');
  check.type = 'checkbox';
  check.setAttribute('aria-label', T.search.pickOne(o.label));
  const go = h('button', 'res-row', el('span', 'res-ref', o.label), h('span', 'res-t', o.body));
  const box = h('div', `hit${o.cls ? ` ${o.cls}` : ''}`, check, go);
  const row: VerseRow = { anchor: o.anchor, label: o.label, text: o.text, id: o.id, box, check };
  const n = rows.push(row) - 1;
  check.addEventListener('click', e => pick(n, check.checked, e.shiftKey));
  go.addEventListener('click', e => {
    // Ctrl·Shift 를 누른 채면 여는 대신 고른다
    if (e.ctrlKey || e.metaKey || e.shiftKey) { check.checked = !check.checked; pick(n, check.checked, e.shiftKey); return; }
    mark(row);
    o.open();
    // 좁은 창에서는 칸이 본문을 덮으므로, 골랐으면 닫고 본문을 보인다
    if (listCovers() && !walking) { nav.setList(false); (document.activeElement as HTMLElement | null)?.blur(); }
  });
  return box;
}

function mark(row: VerseRow | undefined) {
  for (const r of rows) {
    r.box.classList.toggle('on', r === row);
    r.box.querySelector('.res-row')!.classList.toggle('on', r === row);
  }
}

// 본문에서 앞·다음 결과로 옮겼을 때 목록의 줄도 따라간다
on('hit', (hits, i) => {
  if (listed?.hits !== hits) return;
  while (rows.length <= i && rows.length < hits.length) listed.more();
  mark(rows[i]);
  rows[i]?.box.scrollIntoView({ block: 'nearest' });
});

// ── 여러 절 고르기 ──

let lastPick: number | null = null;
/** 모두 고르기를 눌렀으면 화면에 그리지 않은 것까지 모든 결과(차례는 rows 와 같다). 그 뒤에 푼 것은 off 에 몇째인지 적는다 */
let all: { anchor: number; label: string; text: string; id: string | undefined }[] | null = null;
const off = new Set<number>();

/** n 째 줄을 고르거나 푼다. range 면 앞서 고른 줄부터 거기까지 */
function pick(n: number, on: boolean, range: boolean) {
  const from = range && lastPick !== null ? Math.min(lastPick, n) : n;
  const to = range && lastPick !== null ? Math.max(lastPick, n) : n;
  for (const [i, r] of rows.entries()) {
    if (i < from || i > to) continue;
    r.check.checked = on;
    if (on) off.delete(i); else off.add(i);
  }
  lastPick = n;
  paintPicks();
}

/** 고른 절들(같은 절은 한 번만, 성경 차례) */
function picks() {
  const src = all ? all.filter((_, i) => !off.has(i)) : rows.filter(r => r.check.checked);
  return [...new Map(src.map(r => [r.anchor, r])).values()].sort((a, b) => a.anchor - b.anchor);
}

function clearPicks() {
  lastPick = null;
  all = null;
  off.clear();
  for (const r of rows) r.check.checked = false;
  $('list-sel').hidden = true;
}

function paintPicks() {
  const bar = $('list-sel');
  const got = picks();
  bar.hidden = got.length === 0;
  if (!got.length) return;
  bar.replaceChildren(h('span', '', el('b', '', T.search.picked(num(got.length))), T.search.pickedEnd), el('span', 'grow'),
    btn({ icon: 'copy', text: T.search.copy, title: T.search.copySub, cls: 'sm', onClick: () => void copyPicks() }),
    btn({ icon: 'bookmarkPlus', text: T.search.collect, title: T.search.collectSub, cls: 'sm', onClick: () => void collectPicks() }),
    btn({ icon: 'x', title: T.search.unpick, cls: 'sm', onClick: clearPicks }));
}

async function copyPicks() {
  const got = picks();
  const id = got[0]?.id;
  const lines = got.map(r => `${r.label} ${r.text}`.trim());
  await copyText(`${lines.join('\n')}${id ? `\n(${titleOf(id)})` : ''}`, T.search.copied(num(got.length)));
}

async function collectPicks() {
  const got = picks();
  const id = got[0]?.id;
  const versions = id && infoOf(id)?.kind === KIND.version ? [id] : shownIds();
  if (await collectMany(got.map(r => ({ kind: 'verse', from: r.anchor, to: r.anchor, versions })))) clearPicks();
}

function pickAll(total: number, every: () => { anchor: number; label: string; text: string; id: string | undefined }[]): HTMLElement {
  return btn({ icon: 'check', text: T.search.pickAll, title: T.search.pickAllSub(num(total)), cls: 'ghost sm pick-all', onClick: () => {
    for (const r of rows) r.check.checked = true;
    all = every();
    off.clear();
    paintPicks();
  } });
}

/** 좁은 칸에서는 찾은 곳 바로 앞부터 보이게, 앞의 긴 글은 접을 수 있는 조각으로 나눈다(칸이 넓으면 모두 보인다: CSS) */
const LEAD = 12;
function leadFrag(runs: Run[]): DocumentFragment {
  const i = runs.findIndex(r => r.hit);
  const before = i < 0 ? 0 : runs.slice(0, i).reduce((n, r) => n + r.text.length, 0);
  const f = document.createDocumentFragment();
  if (before <= LEAD) { f.append(runsFrag(runs)); return f; }
  // 낱말 가운데를 자르지 않게 다음 빈칸까지
  const lead = runsText(runs.slice(0, i));
  const sp = lead.indexOf(' ', before - LEAD);
  let cut = sp < 0 ? before : sp + 1;
  const head: Run[] = [], rest: Run[] = [];
  for (const r of runs) {
    if (cut >= r.text.length) { head.push(r); cut -= r.text.length; }
    else if (cut > 0) { head.push({ ...r, text: r.text.slice(0, cut) }); rest.push({ ...r, text: r.text.slice(cut) }); cut = 0; }
    else rest.push(r);
  }
  f.append(h('span', 'lead', runsFrag(head)), el('span', 'lead-dots', '… '), runsFrag(rest));
  return f;
}

// ── 낱말 검색 결과 ──

function textResults({ find: { query, scope }, id, bv, dv }: Extract<Result, { kind: 'text' }>): HTMLElement[] {
  const head = el('div', 'res-head');
  head.append(segmented<SearchMode>([
    { value: 'bible', label: T.search.bible, count: typeof bv === 'string' ? '' : num(bv.total), title: T.search.bibleSub },
    { value: 'docs', label: T.search.docs, count: typeof dv === 'string' ? '' : num(dv.total), title: T.search.docsSub },
  ], mode, m => { setMode(m); draw(); }));
  if (mode === 'docs') return docResults(head, dv, query);
  if (typeof bv === 'string') return [head, el('p', 'notice', bv)];

  const again = (q: string, s: string) => void find({ kind: 'text', query: q, scope: s });
  if (bibles().length > 1) {
    head.append(select(bibles().map(b => ({ value: b.id, label: b.title })), id ?? '', v => { localStorage.setItem('search', v); again(query, scope); }, T.search.version));
  }
  const here = `b:${S.place.book}`;
  const scopes: { value: string; label: string }[] = [{ value: 'all', label: T.search.all }, { value: 'ot', label: T.search.ot }, { value: 'nt', label: T.search.nt }, { value: here, label: bookNameOf(S.place.book) || T.search.thisBook }];
  if (scope.startsWith('b:') && scope !== here) scopes.push({ value: scope, label: bookNameOf(Number(scope.slice(2))) });
  head.append(segmented(scopes, scope, s => again(query, s)));

  const rule = h('div', 'res-rule', el('span', '', bv.rule || T.search.emptyQuery));
  // 낱말 하나를 앞부분 일치로 찾았으면, 낱말 안까지 넓히는 단추를 준다(또는·빼기가 섞인 검색어는 빼고)
  if (/^[^\s*="|-][^\s*="|]*$/.test(query)) {
    rule.append(btn({ icon: 'search', text: T.search.inside, title: T.search.insideSub(query), cls: 'ghost sm', onClick: () => again(`*${query}`, scope) }));
  }
  const every = () => bv.hits.map(x => ({ anchor: x.anchor, label: x.label, text: runsText(x.runs), id }));
  if (bv.total) rule.append(pickAll(bv.total, every));
  const out: HTMLElement[] = [head, rule];
  if (bv.by_book.length > 1 || scope !== 'all') {
    const on = scope.startsWith('b:') ? Number(scope.slice(2)) : null;
    out.push(distStrip(bv.by_book, T.paging.verses, on, b => again(query, on === b ? 'all' : `b:${b}`)));
  }
  const list = el('div', 'res-list');
  // 찾은 절은 한 번에 다 받았다. 화면에는 SHOW_STEP 씩 그린다
  const more = new Pager(T.paging.verses, () => showMore());
  const showMore = () => {
    const from = more.shown;
    for (const [i, hit] of bv.hits.slice(from, from + SHOW_STEP).entries()) {
      const t = h('span', '', leadFrag(hit.runs));
      if (id) langOf(t, id);
      const box = verseRow({ anchor: hit.anchor, label: hit.label, text: runsText(hit.runs), id, body: t, open: () => nav.setHitNav(query, bv.hits, from + i) });
      if (all) rows.at(-1)!.check.checked = true;
      list.append(box);
    }
    more.set(Math.min(bv.hits.length, from + SHOW_STEP), bv.hits.length);
  };
  showMore();
  listed = { hits: bv.hits, more: showMore };
  if (bv.total === 0 && bv.rule) out.push(empty('search', T.search.noVerses, T.search.noVersesSub));
  else out.push(list, more.btn);
  return out;
}

// ── Strong 쓰임 ──

const GLOSS_SHOW = 6;

function strongResults(f: Extract<Find, { kind: 'strong' }>, s: WordStudy): HTMLElement[] {
  const again = (p: Partial<typeof f>) => void find({ ...f, ...p });
  const word = el('span', 'sum-w', s.lemma ?? f.strong);
  if (s.lemma) langStrong(word, f.strong);
  const mean = el('span', 'sum-g');
  // 원형이 없는 원어분석 자료(공인본문)면 사전의 표제로
  void strongBrief(f.strong).then(b => {
    if (!b) return;
    mean.textContent = b.gloss;
    if (!s.lemma) { word.textContent = b.word; langStrong(word, f.strong); }
  });
  const sum = h('div', 'sum', h('div', 'sum-h', word, mean),
    el('div', 'sum-m', s.total ? T.search.summary(f.strong, num(s.total), num(s.verses), s.sources.join(', ')) : f.strong));
  if (!s.total) return [sum, empty('languages', T.search.noUses, T.search.noUsesSub(f.strong))];
  const out: HTMLElement[] = [sum];

  // 번역어로 거르기: 읽는 역본의 대응 번역어가 자료에 있을 때만
  const dist = s.dist.find(d => d.id === glossVersion());
  if (dist) {
    const chips = h('div', 'chips', el('span', 'chips-l', dist.title));
    const chip = (g: string, n: number) => {
      const on = f.gloss?.[0] === dist.id && f.gloss[1] === g;
      const b = h('button', `chip${on ? ' on' : ''}`, el('span', '', g), el('span', 'n', num(n)));
      b.title = on ? T.search.unfilter : T.search.onlyGloss(g);
      b.setAttribute('aria-pressed', String(on));
      b.addEventListener('click', () => again({ gloss: on ? null : [dist.id, g], book: null }));
      return b;
    };
    const items = dist.items.map(([g, n]) => chip(g, n));
    // 고른 번역어가 뒤쪽에 있으면 처음부터 모두 편다
    const open = items.slice(GLOSS_SHOW).some(b => b.classList.contains('on'));
    chips.append(...items.slice(0, open ? undefined : GLOSS_SHOW));
    if (!open && items.length > GLOSS_SHOW) {
      const more = el('button', 'chip', T.search.moreGloss(items.length - GLOSS_SHOW));
      more.addEventListener('click', () => more.replaceWith(...items.slice(GLOSS_SHOW)));
      chips.append(more);
    }
    out.push(chips);
  }
  if (s.by_book.length > 1 || f.book !== null) out.push(distStrip(s.by_book, T.search.times, f.book, b => again({ book: f.book === b ? null : b })));

  const rule = h('div', 'res-rule', el('span', '', [f.book !== null ? bookNameOf(f.book) : '', f.gloss ? `'${f.gloss[1]}'` : '', T.search.uses(num(s.shown))].filter(Boolean).join(' · ')));
  if (f.book !== null || f.gloss) rule.append(btn({ icon: 'x', text: T.search.unfilter, cls: 'ghost sm', onClick: () => again({ book: null, gloss: null }) }));
  const id = firstVersion();
  // 쓰인 곳은 100개씩 받는다. 모두 고르기는 남은 것을 다 받은 뒤에 한다
  const list = el('div', 'res-list');
  const add = (u: WordStudy['uses']) => {
    for (const x of u) {
      const w = el('span', x.alt_only ? 'use-w alt-only' : 'use-w', x.w);
      langStrong(w, f.strong);
      const t = el('span', '', x.text ?? Object.values(x.gloss).filter(Boolean).join(' · '));
      if (id) langOf(t, id);
      list.append(verseRow({ anchor: x.anchor, label: x.label, text: x.text ?? '', id, body: h('span', '', w, t), cls: 'use', open: () => nav.goAnchor(x.anchor) }));
    }
    more.set(more.shown + u.length, s.shown);
  };
  /** 다음 쪽(rest 면 남은 것 모두)을 받아 붙인다. 받았으면 true */
  const load = async (rest = false) => {
    const mine = last;
    let p: WordStudy;
    try { p = await call('word_study', studyArgs(f, more.shown, rest)); } catch (e) { fail(e, T.search.usesFailed); return false; }
    if (last !== mine) return false;
    add(p.uses);
    return p.uses.length > 0;
  };
  const more = new Pager(T.paging.places, () => load());
  add(s.uses);
  rule.append(btn({ icon: 'check', text: T.search.pickAll, title: T.search.pickAllSub(num(s.shown)), cls: 'ghost sm pick-all', onClick: async () => {
    if (more.shown < s.shown) await load(true);
    for (const r of rows) r.check.checked = true;
    paintPicks();
  } }));
  out.push(rule, list, more.btn);
  return out;
}

/** 책 분포 띠: 66권을 가는 막대로(높이 = 수). 누르면 그 책만, 다시 누르면 모두 */
function distStrip(byBook: [number, number][], unit: (n: string) => string, on: number | null, go: (book: number) => void): HTMLElement {
  const counts = new Map(byBook);
  const max = Math.max(1, ...byBook.map(([, n]) => n));
  const box = el('div', 'dist-strip');
  for (const half of [[1, 39], [40, 66]] as const) {
    const part = el('div', 'dist-half');
    let sum = 0;
    for (let b = half[0]; b <= half[1]; b++) {
      const n = counts.get(b) ?? 0;
      sum += n;
      const bar = el('button', `dist-b${n ? '' : ' zero'}${on === b ? ' on' : ''}`);
      bar.style.setProperty('--h', `${n ? Math.max(8, (n * 100) / max) : 3}%`);
      bar.title = `${bookNameOf(b)} ${unit(num(n))}`;
      bar.setAttribute('aria-label', bar.title);
      bar.disabled = n === 0;
      bar.addEventListener('click', () => go(b));
      part.append(bar);
    }
    box.append(h('div', 'dist-col', part, el('div', 'dist-l', `${half[0] === 1 ? T.search.ot : T.search.nt} ${num(sum)}`)));
  }
  return box;
}

// ── 자료 검색 결과 ──

/** 자료마다 찾은 글(제목과 본문 토막). 누르면 그 글을 찾은 곳 표시와 함께 연구 칸에 연다 */
function docResults(head: HTMLElement, v: DocSearchView | string, query: string): HTMLElement[] {
  if (typeof v === 'string') return [head, el('p', 'notice bad', v)];
  const out: HTMLElement[] = [head, h('div', 'res-rule', el('span', '', v.rule || T.search.emptyQuery))];
  if (v.groups.length === 0 && v.rule) out.push(empty('fileText', T.search.noDocs, T.search.noDocsSub));
  for (const g of v.groups) {
    out.push(h('div', 'res-group', el('span', '', g.title), el('span', 'badge', num(g.total))));
    const list = el('div', 'res-list rows');
    const add = (hits: DocHit[]) => list.append(...hits.map(x => docRow(g.id, x, query)));
    add(g.hits);
    out.push(list);
    const more: Pager = new Pager(T.paging.places, async () => {
      let r: DocSearchView;
      try { r = await call('search_docs', { query, id: g.id, offset: more.shown }); } catch (e) { fail(e); return; }
      const hits = r.groups[0]?.hits ?? [];
      add(hits);
      // 더 받을 것이 없으면(자료가 바뀌었을 때) 단추를 거둔다
      more.set(more.shown + hits.length, hits.length ? g.total : 0);
    });
    more.set(g.hits.length, g.total);
    out.push(more.btn);
  }
  return out;
}

function docRow(id: string, x: DocHit, query: string): HTMLElement {
  const r = el('button', 'res-row doc');
  const m = x.item;
  const name = el('span', 'res-name');
  if (m.kind === 'note') name.append(el('span', 'pill gold', m.label), ' ');
  name.append(runsFrag(x.title));
  if (m.kind === 'entry' && isStrong(m.key)) name.append(el('span', 'muted', ` ${m.key}`));
  r.append(name, h('span', 'res-snip', runsFrag(x.runs)));
  r.addEventListener('click', () => {
    for (const o of document.querySelectorAll('#search-body .res-row.on')) o.classList.remove('on');
    r.classList.add('on');
    openMention(id, m, 'root', query);
  });
  return r;
}
