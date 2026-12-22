// 노트 보기: 왼쪽 노트 목록(찾기, 태그로 거르기), 가운데 편집기. 노트는 사용자 데이터 파일에 있다.

import { call, type NoteLine, type NoteRec } from '../api';
import { $, el, h, btn, empty, field, shortTime, splitView, debounce } from '../ui/dom';
import { icon, type IconName } from '../ui/icons';
import { S } from '../state';
import { noteEditor, noteTargetFor, splitTarget, tagChip, type NoteTarget } from '../panel/note';
import { flushEdits } from '../autosave';
import { on } from '../events';
import { newest } from '../ui/paging';
import { T, num } from '../i18n';

let built = false;
let query = '';
let openTarget: string | null = null;
const listSeq = newest();
let findInput: HTMLInputElement;
let countEl: HTMLElement;

function build() {
  const v = $('view-notes');
  const bar = el('header', 'bar');
  countEl = el('span', 'badge');
  bar.append(h('span', 'bar-title', icon('notebook'), T.notes.title), el('span', 'grow'), countEl);
  const f = field(T.notes.find, 'search');
  findInput = f.input;
  const find = debounce(() => { query = findInput.value; void reload(); }, 150);
  findInput.addEventListener('input', find.run);
  const tags = el('div', 'tag-row');
  tags.id = 'notes-tags';
  v.append(bar, splitView('notes', h('div', 'list-top', f.box, tags)).split);
  built = true;
}

export async function renderNotes() {
  if (!built) build();
  findInput.value = query;
  const any = await reload();
  if (!openTarget) $('notes-doc').replaceChildren(any || query
    ? empty('notebook', T.notes.pick, T.notes.pickSub)
    : empty('notebook', T.notes.empty, T.notes.emptySub));
}

export function openNotesTag(tag: string) {
  query = `#${tag}`;
  if (built) { findInput.value = query; void reload(); }
}

// 노트를 저장한 뒤 목록을 다시 그린다(보이고 있을 때만)
on('note', () => { if (built && S.view === 'notes') void reload(false); });

const KIND_ICON: Record<string, IconName> = { verse: 'bookOpen', strong: 'languages', item: 'book' };

/** 목록을 다시 그린다. 돌려주는 값 = 보인 노트가 있는가 */
async function reload(scrollTop = true): Promise<boolean> {
  const fresh = listSeq();
  let lines: NoteLine[], tags: [string, number][];
  try {
    [lines, tags] = await Promise.all([
      call('note_list', { query }),
      call('note_tags').catch((): [string, number][] => []),
    ]);
  } catch (e) {
    $('notes-list').replaceChildren(el('p', 'notice bad', String(e)));
    return false;
  }
  if (!fresh()) return false;
  const now = query.trim().toLowerCase();
  $('notes-tags').replaceChildren(...tags.map(([tag, n]) => {
    const on = now === `#${tag}`;
    const b = tagChip(tag, n, () => { query = on ? '' : `#${tag}`; findInput.value = query; void reload(); });
    b.classList.toggle('on', on);
    if (on) b.title = T.notes.allNotes;
    return b;
  }));
  countEl.textContent = lines.length ? T.notes.count(num(lines.length)) : '';
  const list = $('notes-list');
  if (!lines.length) {
    list.replaceChildren();
    if (query) list.append(el('p', 'muted small pad', T.notes.noMatch));
    return false;
  }
  list.replaceChildren(...lines.map(n => {
    const b = el('button', `li${n.target === openTarget ? ' on' : ''}`);
    b.dataset.target = n.target;
    const [kind] = splitTarget(n.target);
    b.append(h('span', 'li-top', icon(KIND_ICON[kind] ?? 'pen'), el('span', 'li-t', n.label), el('span', 'li-d', shortTime(n.updated))),
      el('span', 'li-s', n.preview || T.notes.blank));
    b.addEventListener('click', () => void open(noteTargetFor(n.target, n.label)));
    return b;
  }));
  if (scrollTop) list.scrollTop = 0;
  return true;
}

async function open(t: NoteTarget) {
  await flushEdits();
  openTarget = t.target;
  // 고른 줄만 표시를 바꾼다(목록을 다시 읽지 않는다)
  for (const b of document.querySelectorAll<HTMLElement>('#notes-list .li')) b.classList.toggle('on', b.dataset.target === t.target);
  const doc = $('notes-doc');
  const page = el('div', 'doc-in');
  let rec: NoteRec | null;
  try {
    rec = await call('note_get', { target: t.target });
  } catch (e) {
    // 불러오지 못한 노트를 빈 편집기로 열면, 거기 쓴 글이 저장된 노트를 덮어쓴다. 편집기를 열지 않는다.
    if (openTarget !== t.target) return;
    page.append(el('h1', 'doc-title', t.label), el('p', 'notice bad', T.notes.loadFailed(String(e))));
    doc.replaceChildren(page);
    return;
  }
  // 기다리는 동안 다른 노트를 골랐으면 그리지 않는다
  if (openTarget !== t.target) return;
  const top = h('div', 'doc-head', h('div', 'doc-titles', el('h1', 'doc-title', rec?.label ?? t.label),
    el('div', 'doc-meta', rec ? T.notes.dates(shortTime(rec.created), shortTime(rec.updated)) : '')),
    btn({ icon: 'arrowRight', text: T.notes.openTarget, cls: 'sm secondary', onClick: () => void flushEdits().then(t.open) }));
  page.append(top, noteEditor(t, rec));
  doc.replaceChildren(page);
  doc.scrollTop = 0;
}
