// 성경 보기의 절 고르기: 누르기·Shift 넓히기·두 번 누르기, 키보드(위·아래 화살표, Shift 로 넓히기, Home·End),
// 떠 있는 동작 막대(복사, 담기, 노트, 연구), 연구 칸과 함께 움직이기.

import { $, el, btn } from '../../ui/dom';
import { copyText, toast } from '../../ui/overlay';
import { T, citeName } from '../../i18n';
import { KIND } from '../../i18n/values';
import { partsText } from '../../render';
import { S, anchorOf, bookOf, cvLabel, infoOf, refLabel, shownIds, split, titleOf } from '../../state';
import { follow, showVerse } from '../../panel/study';
import { showNote, verseNoteTarget } from '../../panel/note';
import { collectAdd } from '../../collecting';
import { nav } from '../../nav';
import { B, reader } from './state';

function verseOf(t: HTMLElement): number | null {
  const v = t.closest<HTMLElement>('.v[data-v]');
  return v ? Number(v.dataset.v) : null;
}

export function onReaderClick(e: MouseEvent) {
  const t = e.target as HTMLElement;
  if (t.closest('.wd, .gut, .ref-link, .next-ch, .welcome, a')) return;
  const v = verseOf(t);
  if (v === null) return;
  // 글자를 끌어 고른 것이면 절을 고르지 않는다
  const s = window.getSelection();
  if (s && !s.isCollapsed && reader().contains(s.anchorNode)) return;
  if (t.closest('.vn')) { selectVerse(v, e.shiftKey); openStudy(v); return; }
  if (!e.shiftKey && B.sel && B.sel.from === v && B.sel.to === v) { clearSelection(); return; }
  selectVerse(v, e.shiftKey);
  if (!e.shiftKey) follow(anchorOf(S.place.book, S.place.chapter, v), true);
}

export function onReaderDblClick(e: MouseEvent) {
  const v = verseOf(e.target as HTMLElement);
  if (v) { window.getSelection()?.removeAllRanges(); openStudy(v); }
}

function selectVerse(v: number, extend: boolean) {
  if (extend && B.anchorVerse !== null) B.sel = { from: Math.min(B.anchorVerse, v), to: Math.max(B.anchorVerse, v) };
  else { B.sel = { from: v, to: v }; B.anchorVerse = v; }
  applySelection();
}

/** 키보드로 절 고르기: d = 1 아래, -1 위, 'first'·'last' 장의 처음·끝. 고른 절이 없으면 처음(위로면 끝) 절부터 */
export function moveSelection(d: 1 | -1 | 'first' | 'last', extend: boolean): boolean {
  const lines = [...reader().querySelectorAll<HTMLElement>('.v[data-v]')].map(l => Number(l.dataset.v));
  if (!lines.length || B.saved) return false;
  // 넓힐 때는 기준 절의 반대쪽 끝을 옮긴다
  const cur = !B.sel ? null : extend && B.anchorVerse === B.sel.from ? B.sel.to : B.sel.from;
  let i: number;
  if (d === 'first') i = 0;
  else if (d === 'last') i = lines.length - 1;
  else if (cur === null) i = d > 0 ? 0 : lines.length - 1;
  else i = Math.max(0, Math.min(lines.length - 1, lines.indexOf(cur) + d));
  const v = lines[i];
  if (v === undefined) return false;
  selectVerse(v, extend && B.sel !== null);
  const line = reader().querySelector<HTMLElement>(`.v[data-v="${v}"]`);
  line?.scrollIntoView({ block: 'nearest' });
  line?.focus({ preventScroll: true });
  if (!extend) follow(anchorOf(S.place.book, S.place.chapter, v), true);
  return true;
}

export function clearSelection() {
  if (!B.sel) return false;
  B.sel = null;
  B.anchorVerse = null;
  applySelection();
  return true;
}

export const hasSelection = () => B.sel !== null;

export function applySelection() {
  const sel = B.sel;
  for (const line of reader().querySelectorAll<HTMLElement>('.v[data-v]')) {
    const n = Number(line.dataset.v);
    const on = sel !== null && n >= sel.from && n <= sel.to;
    line.classList.toggle('sel', on);
    line.setAttribute('aria-selected', String(on));
  }
  renderActBar();
}

function selAnchors(): [number, number] | null {
  if (!B.sel || !B.view) return null;
  const last = B.view.rows.at(-1)?.verse ?? B.sel.to;
  const { book, chapter } = S.place;
  return [anchorOf(book, chapter, B.sel.from), anchorOf(book, chapter, Math.min(B.sel.to, last))];
}

export function renderActBar() {
  document.getElementById('actbar')?.remove();
  const r = selAnchors();
  if (!r || B.saved) return;
  const [a, b] = r;
  const box = el('div', 'actbar');
  box.id = 'actbar';
  box.setAttribute('role', 'toolbar');
  box.setAttribute('aria-label', T.bible.picked(refLabel(a, b)));
  box.append(el('span', 'act-ref', refLabel(a, b)), el('span', 'act-div'),
    btn({ icon: 'copy', text: T.bible.copy, title: T.bible.copySub, key: 'Ctrl+C', cls: 'sm', onClick: () => copySelection() }),
    btn({ icon: 'bookmarkPlus', text: T.bible.collect, title: T.bible.collectSub, key: 'A', cls: 'sm', onClick: () => collectSelection() }),
    btn({ icon: 'pen', text: T.bible.note, title: T.bible.noteSub, key: 'N', cls: 'sm', onClick: () => noteSelection() }),
    btn({ icon: 'panelRight', text: T.bible.study, title: T.bible.studySub, key: 'Enter', cls: 'sm', onClick: () => openStudy(split(a).verse) }),
    el('span', 'act-div'),
    btn({ icon: 'x', title: T.bible.unpick, key: 'Esc', cls: 'sm', onClick: () => clearSelection() }));
  $('view-bible').append(box);
}

function openStudy(v: number) {
  showVerse(anchorOf(S.place.book, S.place.chapter, v));
}

/** 고른 절의 본문을 복사한다. 보이는 역본마다(원어 본문만 보이면 그것을) 머리(성구, 역본 이름)를 붙인다 */
export function copySelection() {
  const r = selAnchors();
  const { view, sel } = B;
  if (!r || !view || !sel) return;
  const [a, b] = r;
  const { from, to } = sel;
  const versions = B.cols.filter(id => infoOf(id)?.kind === KIND.version);
  const ids = versions.length ? versions : B.cols;
  const book = bookOf(S.place.book);
  const head = `${book ? citeName(book) : ''} ${cvLabel(a, b)}`;
  const blocks = ids.map(id => {
    const lines = view.rows.filter(row => row.verse >= from && row.verse <= to).map(row => {
      const t = partsText(row.cells.find(x => x.id === id)?.parts ?? []);
      return t ? `${row.verse} ${t}` : '';
    }).filter(Boolean);
    return lines.length ? `${head} (${titleOf(id)})\n${lines.join('\n')}` : '';
  }).filter(Boolean);
  // 복사할 글이 없으면 클립보드에 있던 것을 지우지 않는다
  if (!blocks.length) { toast(T.bible.nothingToCopy, { bad: true }); return; }
  void copyText(blocks.join('\n\n'), T.bible.copied(refLabel(a, b)));
}

export function collectSelection() {
  const r = selAnchors();
  if (!r) return false;
  const versions = B.cols.filter(id => infoOf(id)?.kind === KIND.version);
  void collectAdd({ kind: 'verse', from: r[0], to: r[1], versions: versions.length ? versions : shownIds() });
  return true;
}

export function noteSelection() {
  const r = selAnchors();
  if (!r) return false;
  void showNote(verseNoteTarget(r[0]));
  return true;
}

export function studySelection() {
  if (B.sel) openStudy(B.sel.from);
}

/** 연구 칸에서 앞뒤 절로 옮겼을 때 본문도 따라간다(다른 장이면 그 장으로) */
export function followVerse(a: number) {
  const r = split(a);
  if (r.book !== S.place.book || r.chapter !== S.place.chapter) {
    nav.go({ book: r.book, chapter: r.chapter, from: r.verse, to: r.verse });
    return;
  }
  B.sel = { from: r.verse, to: r.verse };
  B.anchorVerse = r.verse;
  applySelection();
  reader().querySelector(`.v[data-v="${r.verse}"]`)?.scrollIntoView({ block: 'nearest' });
}
