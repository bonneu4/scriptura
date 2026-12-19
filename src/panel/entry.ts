// 연구 칸에서 자료의 글 읽기: 주석 문단, 책 글(서론, 연구), 사전·문헌 항목, 이 절을 언급한 글.

import { call, type AddReq, type EntryView, type IntroView, type Mention } from '../api';
import { collectBtn } from '../collecting';
import { T } from '../i18n';
import { nav, type Doc } from '../nav';
import { blocksFrag } from '../render';
import { isStrong } from '../state';
import { btn, el, h } from '../ui/dom';
import { fail, toast } from '../ui/overlay';
import { frame, page, type Mode } from './frame';
import { noteButton, noteTargetFor, showNote } from './note';

/** "크게 보기" 단추. compact 면 아이콘만 */
export const maximizeBtn = (doc: () => Doc, compact = false) =>
  btn({ icon: 'maximize', text: compact ? undefined : T.study.maximize, title: compact ? T.study.maximize : undefined, cls: compact ? 'ghost sm' : 'sm secondary', onClick: () => nav.openDoc(doc()) });

/** 주석 문단 하나를 패널에서 읽는다. hl = 표시할 검색어 */
export async function openNoteItem(id: string, note: number, mode: Mode = 'root', hl?: string) {
  let d: IntroView | null;
  try {
    d = await call('note_item', { id, note, hl: hl ?? null });
  } catch (e) {
    fail(e);
    return;
  }
  if (!d) { toast(T.study.noParagraph, { bad: true }); return; }
  const doc = d;
  nav.revealPanel();
  page('study', () => drawNoteItem(doc, q => ({ kind: 'comment', id, note, quote: q })), mode);
}

function drawNoteItem(d: IntroView, add: (q: string | null) => AddReq) {
  const box = el('article', 'entry');
  const acts: HTMLElement[] = [];
  if (d.range) {
    const [from, to] = d.range;
    acts.push(btn({ icon: 'arrowRight', text: T.study.openText, title: T.study.openTextSub, cls: 'sm secondary', onClick: () => nav.goAnchor(from, to) }));
  }
  acts.push(collectBtn(() => box, add, T.study.collect),
    maximizeBtn(() => ({ title: d.title, source: d.source, sub: d.author ? T.study.by(d.author) : undefined, blocks: d.blocks, add })));
  const body = frame({ tab: 'study', title: d.title || T.study.commentary, sub: d.source, actions: acts });
  box.append(blocksFrag(d.blocks, link => nav.followLink(link, 'push')));
  if (d.author) box.append(el('div', 'byline', T.study.by(d.author)));
  body.append(box);
  body.querySelector('mark')?.scrollIntoView({ block: 'center' });
}

/** 책 글(서론, 연구)은 가운데에서 크게 읽는다 */
export async function openIntro(id: string, book: number, part: string, hl?: string) {
  let d: IntroView | null;
  try { d = await call('intro', { id, book, part, hl: hl ?? null }); } catch (e) { fail(e, T.study.loadFailed); return; }
  if (!d) { toast(T.study.notFound, { bad: true }); return; }
  nav.openDoc({ title: d.title, source: d.source, sub: d.author ? T.study.by(d.author) : undefined, blocks: d.blocks, add: q => ({ kind: 'intro', id, book, part, quote: q }) });
}

export async function openEntry(id: string, key: string, mode: Mode = 'root', hl?: string) {
  let e: EntryView | null;
  try {
    e = await call('entry', { id, key, hl: hl ?? null });
  } catch (err) {
    fail(err);
    return;
  }
  if (!e) { toast(T.study.entryNotFound(key), { bad: true }); return; }
  showEntry(e, mode);
}

export function showEntry(e: EntryView, mode: Mode = 'root') {
  nav.revealPanel();
  page('study', () => drawEntry(e), mode);
}

export const entryNote = (e: EntryView) => (isStrong(e.key)
  ? noteTargetFor(`strong:${e.key}`, `${e.key} ${e.title}`)
  : noteTargetFor(`item:${e.id}/${e.key}`, `${e.title} · ${e.source}`));

export const entryDoc = (e: EntryView) => ({
  title: isStrong(e.key) ? `${e.title} · ${e.key}` : e.title,
  source: e.source, sub: e.aliases.join(' · '), blocks: e.blocks, id: e.id,
  add: (q: string | null): AddReq => ({ kind: 'entry', id: e.id, key: e.key, quote: q }),
});

function drawEntry(e: EntryView) {
  const box = el('article', 'entry');
  const body = frame({
    tab: 'study', title: e.title, sub: [e.source, isStrong(e.key) ? e.key : '', e.group].filter(Boolean).join(' · '),
    actions: [
      noteButton(entryNote(e)),
      collectBtn(() => box, entryDoc(e).add, T.study.collect),
      maximizeBtn(() => entryDoc(e)),
    ],
  });
  if (e.aliases.length) box.append(el('p', 'muted small', e.aliases.join(' · ')));
  box.append(blocksFrag(e.blocks, link => nav.followLink(link, 'push'), e.id));
  body.append(box);
  body.querySelector('mark')?.scrollIntoView({ block: 'center' });
}

/** 카드 안에 펼친 항목 하나 */
export function entryInline(e: EntryView): HTMLElement {
  const box = el('div', 'dict');
  const head = h('div', 'dict-h', el('span', 'vc-l', e.source), el('span', 'grow'),
    collectBtn(() => box, entryDoc(e).add),
    maximizeBtn(() => entryDoc(e), true));
  const title = el('h3', 'dict-t', `${e.title} `);
  if (isStrong(e.key)) title.append(el('span', 'muted', e.key));
  box.append(head, title, blocksFrag(e.blocks, link => nav.followLink(link, 'push'), e.id));
  return box;
}

/** 언급한 글 하나를 연다(절 연구의 목록, 통합 검색). id = 그 글이 있는 자료 */
export function openMention(id: string, m: Mention, mode: Mode, hl?: string) {
  if (m.kind === 'user_note') void showNote(noteTargetFor(m.target, m.label), mode);
  else if (m.kind === 'note') void openNoteItem(id, m.note, mode, hl);
  else if (m.kind === 'intro') void openIntro(id, m.book, m.part, hl);
  else void openEntry(id, m.key, mode, hl);
}
