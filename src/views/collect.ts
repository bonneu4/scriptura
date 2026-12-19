// 모음 보기(설교 준비): 왼쪽 모음 목록, 가운데 문서처럼 생긴 판. 항목을 끌어 차례를 바꾼다.
// 담는 일은 collecting.ts.

import { call, type ChapterView, type CItem, type CollectionLine, type CollectState } from '../api';
import { collectAdd } from '../collecting';
import { emit, on } from '../events';
import { nav } from '../nav';
import { $, el, h, btn, empty, field, stampNow, shortTime, titleInput, splitView, busy } from '../ui/dom';
import { icon } from '../ui/icons';
import { menu, toast, fail, copyText } from '../ui/overlay';
import { S, anchorOf, shownIds, firstVersion, split, langOf, lastVerse } from '../state';
import { runsFrag, partsFrag } from '../render';
import { newest } from '../ui/paging';
import { noteTargetFor, showNote } from '../panel/note';
import { trackDrag } from '../ui/drag';
import { Autosave, dropEdit, flushEdits } from '../autosave';
import { unsavedText } from '../unsaved';
import { T, num } from '../i18n';

const KIND: Record<CItem['kind'], string> = T.collect.kind;
const SAVE_DELAY = 500;
let built = false;

/** 저절로 저장되는 내 글의 열쇠 */
const memoKey = (item: number) => `memo:${item}`;

function build() {
  const v = $('view-collect');
  const bar = el('header', 'bar');
  const count = el('span', 'badge');
  count.id = 'collect-count';
  bar.append(h('span', 'bar-title', icon('layers'), T.collect.title), count, el('span', 'grow'),
    btn({ icon: 'plus', text: T.collect.newCollection, cls: 'sm secondary', onClick: async () => {
      if (await newCollection()) $('view-collect').querySelector<HTMLInputElement>('.doc-title-in')?.select();
    } }));
  v.append(bar, splitView('collect').split);
  built = true;
}

on('collection', () => { if (S.view === 'collect') void renderCollect(); });

const seq = newest();

async function newCollection(): Promise<boolean> {
  try { await call('collect_new', { title: '' }); } catch (e) { fail(e); return false; }
  emit('collection');
  await renderCollect();
  return true;
}

/** 모음 보기를 그린다 */
export async function renderCollect() {
  if (!built) build();
  // 다른 모음을 바로 이어 열었으면, 늦게 온 앞 모음의 항목으로 덮어쓰지 않는다
  const fresh = seq();
  const doc = $('collect-doc');
  let st: CollectState;
  try {
    st = await call('collect_list');
  } catch (e) {
    if (fresh()) doc.replaceChildren(el('p', 'notice bad', String(e)));
    return;
  }
  if (!fresh()) return;
  paintList(st);
  const cur = st.list.find(c => c.id === st.current);
  if (!cur) {
    doc.replaceChildren(empty('layers', T.collect.emptyTitle, T.collect.emptySub,
      btn({ icon: 'plus', text: T.collect.create, cls: 'primary', onClick: () => void newCollection() })));
    return;
  }
  let items: CItem[] = [];
  const done = busy(doc);
  try { items = await call('collect_items', { id: cur.id }); } catch (e) { if (fresh()) fail(e); }
  done();
  if (!fresh()) return;

  const page = h('div', 'doc-in', docHead(cur, items), ...adder());
  if (items.length) {
    const list = h('div', 'items', ...items.map((it, n) => itemCard(it, n, items.length)));
    enableDrag(list, items);
    page.append(list);
  } else page.append(empty('bookmarkPlus', T.collect.empty, T.collect.emptyHint));
  // 같은 모음을 다시 그렸으면 보던 자리를 지킨다
  const keep = doc.dataset.id === String(cur.id) ? doc.scrollTop : 0;
  doc.dataset.id = String(cur.id);
  doc.replaceChildren(page);
  doc.scrollTop = keep;
}

/** 왼쪽의 모음 목록 */
function paintList(st: CollectState) {
  $('collect-count').textContent = st.list.length ? T.collect.count(st.list.length) : '';
  $('collect-list').replaceChildren(...st.list.map(c => {
    const b = el('button', `li${c.id === st.current ? ' on' : ''}`);
    b.append(el('span', 'li-t', c.title), el('span', 'li-s', T.collect.line(c.count, shortTime(c.updated))));
    b.addEventListener('click', () => void change(() => call('collect_open', { id: c.id })));
    return b;
  }));
}

/** 모음을 바꾸고 알린다(모음 화면과 위 막대가 다시 그린다). 돌려주는 값 = 바꿨는가 */
async function change(run: () => Promise<unknown>): Promise<boolean> {
  try { await run(); } catch (e) { fail(e); return false; }
  emit('collection');
  return true;
}

/** 모음의 머리: 이름, 조각 수, 복사·내보내기·지우기 */
function docHead(cur: CollectionLine, items: CItem[]): HTMLElement {
  const id = cur.id;
  const title = titleInput(cur.title, T.collect.name, v => void change(() => call('collect_rename', { id, title: v })));
  const remove = async () => {
    if (!await change(() => call('collect_delete', { id }))) return;
    for (const it of items) dropEdit(memoKey(it.id));
    toast(T.collect.removed(cur.title));
  };
  const more = btn({ icon: 'more', title: T.collect.more, cls: 'ghost sm', onClick: () => menu(more, [
    { icon: 'trash', text: T.collect.remove, danger: true, confirm: T.collect.confirm, run: () => void remove() },
  ]) });
  const copy = async () => {
    await flushEdits();
    const md = await call('collect_markdown', { id, when: stampNow().when }).catch(fail);
    if (md) await copyText(md, T.collect.copied(num(md.length)));
  };
  const save = async () => {
    await flushEdits();
    try {
      const path = await call('collect_export', { id, ...stampNow() });
      toast(T.collect.exported(path), { icon: 'download', action: { label: T.collect.openFolder, run: () => void call('keep_open', { backup: false }).catch(e => fail(e)) } });
    } catch (e) { fail(e); }
  };
  const acts = h('div', 'doc-acts',
    btn({ icon: 'copy', text: T.collect.copyMd, title: T.collect.copyMdSub, cls: 'sm secondary', disabled: !items.length, onClick: () => void copy() }),
    btn({ icon: 'download', text: T.collect.export, title: T.collect.exportSub, cls: 'sm secondary', disabled: !items.length, onClick: () => void save() }),
    more);
  return h('div', 'doc-head', h('div', 'doc-titles', title, el('div', 'doc-meta', T.collect.meta(items.length, shortTime(cur.updated), items.length > 1))), acts);
}

/** 성구를 쳐서 더하는 칸과 내 글 더하기 */
function adder(): HTMLElement[] {
  const f = field(T.collect.addVerse, 'plus');
  const hint = el('div', 'field-hint');
  const complain = (text: string) => { hint.textContent = text; hint.classList.add('bad'); };
  f.input.addEventListener('input', () => { hint.textContent = ''; hint.classList.remove('bad'); });
  f.input.addEventListener('keydown', async e => {
    if (e.key !== 'Enter' || e.isComposing) return;
    e.preventDefault();
    const r = await call('resolve', { input: f.input.value }).catch(() => null);
    if (r?.kind !== 'passage') { complain(r?.kind === 'invalid' ? r.message : T.collect.notRef); return; }
    const versions = shownIds();
    if (!versions.length) { complain(T.collect.noVersion); return; }
    const p = r.passage;
    const [from, to] = p.kind === 'chapter'
      ? [anchorOf(p.book, p.chapter, 1), anchorOf(p.book, p.chapter, lastVerse(p.book, p.chapter))]
      : [anchorOf(p.start.book, p.start.chapter, p.start.verse), anchorOf(p.end.book, p.end.chapter, p.end.verse)];
    f.input.value = '';
    await collectAdd({ kind: 'verse', from, to, versions });
  });
  const addMemo = async () => {
    if (!await collectAdd({ kind: 'memo', body: '' })) return;
    await renderCollect();
    $('collect-doc').querySelector<HTMLTextAreaElement>('.it:last-child textarea')?.focus();
  };
  return [
    h('div', 'adder', f.box, btn({ icon: 'pen', text: T.collect.addMemo, title: T.collect.addMemoSub, cls: 'secondary', onClick: () => void addMemo() })),
    hint, el('p', 'muted small', T.collect.versesNote),
  ];
}

/** 내 글을 쓰는 칸. 저절로 저장된다 */
function memoArea(it: CItem): HTMLTextAreaElement {
  const key = memoKey(it.id);
  const area = el('textarea', 'it-memo');
  area.value = it.body ?? '';
  const saved = area.value;
  area.value = unsavedText(key) ?? saved;
  area.placeholder = T.collect.memoPlaceholder;
  area.setAttribute('aria-label', T.collect.memo);
  // ## 로 시작하면 제목처럼 크게
  const head = () => area.classList.toggle('heading', /^#{1,3} /.test(area.value));
  head();
  area.addEventListener('input', head);
  const auto = new Autosave({
    key, what: T.collect.unsaved(it.label || String(it.id)), delay: SAVE_DELAY, saved,
    read: () => area.value,
    write: text => call('collect_memo', { item: it.id, body: text }),
    failed: (e, path) => { if (path) toast(T.collect.rescued(path), { bad: true }); else fail(e); },
  });
  area.addEventListener('input', () => auto.edit());
  area.addEventListener('blur', () => void auto.save());
  return area;
}

function itemCard(it: CItem, n: number, total: number): HTMLElement {
  const card = el('div', `it ${it.kind}`);
  card.dataset.id = String(it.id);
  card.tabIndex = 0;
  const grip = el('span', 'grip');
  grip.title = T.collect.grip;
  grip.append(icon('grip'));
  const main = el('div', 'it-main');
  const kind = h('div', 'it-kind', el('span', `kind k-${it.kind}`, KIND[it.kind]));
  if (it.kind !== 'memo') kind.append(el('b', 'it-label', it.label));
  main.append(kind);
  if (it.kind === 'memo') {
    main.append(memoArea(it));
  } else if (it.kind === 'verse' && it.range) {
    kind.append(el('span', 'it-sub', it.preview));
    const body = el('button', 'it-body');
    body.title = T.collect.goVerse;
    const [a, b] = it.range;
    body.addEventListener('click', () => nav.goAnchor(a, b));
    void fillVerses(body, a, b);
    main.append(body);
  } else {
    const body = el('button', 'it-body', it.preview);
    body.title = it.kind === 'note' ? T.collect.openNote : it.range ? T.collect.goVerse : '';
    body.addEventListener('click', () => {
      if (it.kind === 'note' && it.target) void showNote(noteTargetFor(it.target, it.label.replace(`${T.collect.kind.note} · `, '')));
      else if (it.range) nav.goAnchor(it.range[0], it.range[1]);
    });
    main.append(body);
  }
  const x = btn({ icon: 'x', title: T.collect.takeOut, cls: 'ghost sm it-x', onClick: async () => {
    if (await change(() => call('collect_remove', { item: it.id }))) dropEdit(memoKey(it.id));
  } });
  card.append(grip, main, x);
  card.addEventListener('keydown', async e => {
    if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') || e.target !== card) return;
    e.preventDefault();
    const d = e.key === 'ArrowUp' ? -1 : 1;
    if ((d < 0 && n === 0) || (d > 0 && n === total - 1)) return;
    try { await call('collect_place', { item: it.id, to: n + d }); } catch (err) { fail(err); return; }
    await renderCollect();
    $('collect-doc').querySelector<HTMLElement>(`.it[data-id="${it.id}"]`)?.focus();
  });
  return card;
}

/** 담은 구절의 본문(보이는 첫 역본). 한 장 안이면 장을 읽어 그 범위를, 장을 넘으면 미리 보기(앞 몇 절) */
const chapters = new Map<string, Promise<ChapterView | null>>();
/** chapters 를 읽은 서가. 바뀌면 새로 읽는다 */
let chaptersLib: typeof S.lib | null = null;
async function fillVerses(box: HTMLElement, from: number, to: number) {
  const id = firstVersion();
  if (!id) return;
  langOf(box, id);
  const a = split(from), b = split(to);
  if (a.book === b.book && a.chapter === b.chapter) {
    if (chaptersLib !== S.lib) { chapters.clear(); chaptersLib = S.lib; }
    const key = `${id}:${a.book}:${a.chapter}`;
    let read = chapters.get(key);
    if (!read) {
      // 읽지 못한 것은 기억하지 않는다
      const p: Promise<ChapterView | null> = call('chapter', { book: a.book, chapter: a.chapter, ids: [id], hl: null, words: false })
        .catch(() => { if (chapters.get(key) === p) chapters.delete(key); return null; });
      chapters.set(key, p);
      read = p;
    }
    const v = await read;
    for (const row of v?.rows ?? []) {
      if (row.verse < a.verse || row.verse > b.verse) continue;
      box.append(el('sup', '', String(row.verse)));
      for (const p of row.cells[0]?.parts ?? []) box.append(runsFrag(p.runs), ' ');
    }
    return;
  }
  const p = await call('peek', { id, from, to }).catch(() => null);
  if (!p) return;
  box.append(partsFrag(p.parts, ''));
  if (p.more) box.append(' …');
}

/** 손잡이를 끌어 차례를 바꾼다(포인터로. HTML 끌어 놓기는 자료 넣기의 폴더 끌어 놓기와 겹친다) */
function enableDrag(list: HTMLElement, items: CItem[]) {
  list.addEventListener('pointerdown', e => {
    const grip = (e.target as HTMLElement).closest('.grip');
    if (!grip || e.button !== 0) return;
    const card = grip.closest<HTMLElement>('.it')!;
    e.preventDefault();
    const from = [...list.children].indexOf(card);
    const line = el('div', 'drop-line');
    let to = from;
    card.classList.add('dragging');
    document.body.classList.add('dragging-item');
    const startY = e.clientY;
    // 다른 카드들의 가운데 높이는 끌기 시작할 때 한 번 잰다(움직일 때마다 레이아웃을 다시 재지 않게)
    const cards = [...list.querySelectorAll<HTMLElement>('.it')].filter(c => c !== card);
    const mids = cards.map(c => { const r = c.getBoundingClientRect(); return r.top + r.height / 2; });
    trackDrag(card, ev => {
      card.style.transform = `translateY(${ev.clientY - startY}px)`;
      const idx = mids.findIndex(m => ev.clientY < m);
      const next = idx < 0 ? cards.length : idx;
      if (next === to && line.isConnected) return;
      to = next;
      const before = cards[to];
      if (before) list.insertBefore(line, before); else list.append(line);
    }, async drop => {
      line.remove();
      const item = items[from];
      if (drop && item && to !== from) {
        try { await call('collect_place', { item: item.id, to }); } catch (err) { fail(err); }
        void renderCollect();
      }
    });
  });
}
