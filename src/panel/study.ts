// 연구 칸의 절 연구: 성경 주석 → 참조 → 역본 비교 → 원어 → 사전 → 이 절을 언급한 글. 묶음마다 카드 하나.

import { call, type AddReq, type Mention, type MentionGroup, type NoteGroup, type NoteItem, type Token, type VerseVersion, type VerseView, type XrefView } from '../api';
import { collectBtn } from '../collecting';
import { T, kindName, num } from '../i18n';
import { KIND } from '../i18n/values';
import { nav } from '../nav';
import { blocksFrag, glossText, glossVersion, partsFrag, partsText } from '../render';
import { S, adjacentChapter, anchorOf, infoOf, isStrong, langOf, lastVerse, refLabel, shownIds, split } from '../state';
import { btn, busy, el, h } from '../ui/dom';
import type { IconName } from '../ui/icons';
import { copyText } from '../ui/overlay';
import { newest } from '../ui/paging';
import { maximizeBtn, openIntro, openMention } from './entry';
import { bodyOf, card, frame, jumpTo, page, pinned, rememberVerse, studyPage, tabShown, type Mode } from './frame';
import { noteButton, verseNoteTarget } from './note';
import { hoverPeek } from './peek';
import { showWord } from './word';

/** 연구 칸에서 앞뒤 절로. 장 끝을 넘으면 이웃 장으로, 본문도 따라간다 */
export function stepVerse(a: number, d: 1 | -1) {
  let { book, chapter, verse } = split(a);
  verse += d;
  if (verse < 1 || verse > lastVerse(book, chapter)) {
    const next = adjacentChapter(book, chapter, d);
    if (!next) return;
    ({ book, chapter } = next);
    verse = d < 0 ? lastVerse(book, chapter) : 1;
  }
  const next = anchorOf(book, chapter, verse);
  nav.followVerse(next);
  showVerse(next);
}

/** 절 연구를 연다 */
export function showVerse(anchor: number, mode: Mode = 'root') {
  page('study', () => void drawVerse(anchor), mode, anchor);
}

/** 본문에서 고른 절을 연구 탭이 따라간다. 고정했으면 그대로 둔다.
 *  단어나 노트 탭을 보고 있으면 절을 직접 눌렀을 때(click)만 연구 탭으로 옮기고, 아니면 나중에 볼 절로 기억만 한다.
 *  사전 항목처럼 절이 아닌 글을 읽던 중이면 돌아가기로 그 글에 돌아올 수 있게 한다 */
export function follow(anchor: number, click = false) {
  if (pinned()) return;
  if (!click && !tabShown('study')) {
    rememberVerse(anchor, () => void drawVerse(anchor));
    return;
  }
  const now = studyPage();
  if (now !== anchor) showVerse(anchor, now === null ? 'root' : now === 'other' ? 'push' : 'replace');
}

const verseSeq = newest();

async function drawVerse(anchor: number) {
  let v: VerseView;
  const fresh = verseSeq();
  const done = busy(bodyOf('study'));
  try {
    v = await call('verse', { anchor, hl: S.place.hl ?? null });
  } catch (e) {
    done();
    if (!fresh()) return;
    frame({ tab: 'study', title: refLabel(anchor) }).append(el('p', 'notice bad', String(e)));
    return;
  }
  done();
  if (!fresh() || studyPage() !== anchor) return;
  const body = frame({
    tab: 'study', title: v.label,
    stepper: { prev: () => stepVerse(anchor, -1), next: () => stepVerse(anchor, 1) },
    actions: [
      btn({ icon: 'copy', text: T.study.copy, title: T.study.copySub, cls: 'sm secondary', onClick: () => void copyVerse(v) }),
      collectBtn(() => body, () => ({ kind: 'verse', from: anchor, to: anchor, versions: shownIds() }), T.study.collect),
      noteButton(verseNoteTarget(anchor)),
    ],
  });

  const secs = sections(v, anchor);
  const missing = [v.original.length ? '' : T.study.original, v.notes.length ? '' : kindName(KIND.commentary), v.xrefs.length ? '' : kindName(KIND.reference)].filter(Boolean);
  if (secs.length > 1) body.append(h('div', 'jump', ...secs.map(jumpChip)));
  body.append(...secs.map(s => s.box));
  if (missing.length) body.append(el('p', 'muted small pad', T.study.missing(missing.join(', '))));
}

/** 절 연구의 묶음 하나: 카드, 카드 이름, 건너뛰기 칩에 적을 글과 개수 */
type Section = { box: HTMLElement; name: string; chip: string; count: number };

function sections(v: VerseView, anchor: number): Section[] {
  // 이 절을 다루는 글: 사전 자료는 「사전」 칸, 나머지(주석·문헌·내 노트)는 「이 절을 언급한 글」 칸
  const dicts = v.mentions.filter(g => infoOf(g.id)?.kind === KIND.dictionary);
  const others = v.mentions.filter(g => !dicts.includes(g));
  return [
    ...v.notes.map(g => commentarySection(g, anchor, v.notes.length > 1)),
    ...v.xrefs.map(xrefSection),
    ...(v.versions.length ? [compareSection(v.versions)] : []),
    ...(v.original.length ? [originalSection(v.original, v.label)] : []),
    ...(dicts.length ? [mentionSection(T.study.dict, T.study.dict, 'book', dicts)] : []),
    ...(others.length ? [mentionSection(T.study.mentionsChip, T.study.mentions, 'quote', others)] : []),
  ];
}

function jumpChip(s: Section): HTMLElement {
  const b = h('button', 'chip', el('span', '', s.chip), el('span', 'n', num(s.count)));
  b.title = s.name;
  b.addEventListener('click', () => jumpTo(s.name));
  return b;
}

/** 성경 주석: 이 절을 다루는 문단(좁은 범위부터)과 그 책의 글(서론, 연구). many = 주석이 여럿이라 칩에 자료 이름을 적는다 */
function commentarySection(g: NoteGroup, anchor: number, many: boolean): Section {
  const c = card(g.title, 'comment', g.items.length || '', 'ic-cm');
  if (g.items.length) c.body.append(...g.items.map((it, i) => paragraph(g, it, i === 0)));
  else c.body.append(el('p', 'muted small', T.study.noComment));
  if (g.intros.length) {
    c.body.append(h('div', 'cm-intros', ...g.intros.map(i =>
      btn({ icon: 'fileText', text: i.title, title: T.study.readBig, cls: 'sm ghost', onClick: () => void openIntro(g.id, split(anchor).book, i.part) }))));
  }
  return { box: c.box, name: g.title, chip: many ? g.title : kindName(KIND.commentary), count: g.items.length };
}

/** 주석 문단 하나. 앞부분만 보이고 펼치는 단추를 둔다(넘치지 않으면 단추를 거둔다). 첫 문단은 더 길게 보인다 */
function paragraph(g: NoteGroup, it: NoteItem, first: boolean): HTMLElement {
  const add = (q: string | null): AddReq => ({ kind: 'comment', id: g.id, note: it.id, quote: q });
  const item = el('article', `cm-item ${first ? 'fold' : 'clamp'}`);
  const head = h('div', 'cm-item-h', el('span', 'pill gold', it.label), it.title ? el('b', 'cm-item-t', it.title) : null, el('span', 'grow'),
    collectBtn(() => item, add),
    maximizeBtn(() => ({ title: it.title || it.label, source: g.title, sub: it.label, blocks: it.blocks, add }), true));
  const text = el('div', 'cm-item-b');
  text.append(blocksFrag(it.blocks, link => nav.followLink(link, 'push')));
  item.append(head, text);
  if (it.author) item.append(el('div', 'byline', T.study.by(it.author)));
  const more = el('button', 'more-link', T.study.expand);
  const open = () => { item.classList.remove('fold', 'clamp'); more.remove(); };
  more.addEventListener('click', open);
  text.after(more);
  // 묶음을 접어 두었으면 잴 수 없으므로, 처음 보일 때 넘치는지 본다
  const seen = new ResizeObserver(() => {
    if (!text.clientHeight) return;
    seen.disconnect();
    if (text.scrollHeight <= text.clientHeight + 2) open();
  });
  seen.observe(text);
  return item;
}

/** 참조: 묶음(이름)마다 이어지는 절. 마우스를 올리면 미리 보기, 누르면 이동 */
function xrefSection(x: XrefView): Section {
  const count = x.groups.reduce((s, g) => s + g.refs.length, 0);
  const c = card(x.title, 'link', count);
  for (const g of x.groups) {
    const row = el('div', 'xg');
    if (g.label) row.append(el('span', 'xg-l', g.label));
    for (const r of g.refs) {
      const chip = el('button', 'chip ref', r.label);
      chip.addEventListener('click', () => nav.goAnchor(r.from, r.to));
      hoverPeek(chip, r.from, r.to);
      row.append(chip);
    }
    c.body.append(row);
  }
  return { box: c.box, name: x.title, chip: kindName(KIND.reference), count };
}

function compareSection(versions: VerseVersion[]): Section {
  const c = card(T.study.compare, 'columns', versions.length);
  for (const ver of versions) {
    const t = el('p', 'vc-t');
    langOf(t, ver.id);
    t.append(partsFrag(ver.parts));
    c.body.append(h('div', 'vc', el('div', 'vc-l', ver.title), t));
  }
  return { box: c.box, name: T.study.compare, chip: kindName(KIND.version), count: versions.length };
}

/** 원어: 단어마다 한 줄(원문 · 대응 번역어 · 품사 · Strong). 누르면 단어 연구. label = 이 절의 표기 */
function originalSection(original: VerseVersion[], label: string): Section {
  const count = original.flatMap(o => o.parts).flatMap(p => p.words ?? []).filter(w => !w.mark).length;
  const c = card(T.study.original, 'languages', count);
  for (const ver of original) {
    c.body.append(el('div', 'vc-l', ver.title));
    for (const p of ver.parts) {
      if (p.label) c.body.append(el('div', 'own-l', T.study.sourceLabel(p.label)));
      const at = `${label}${p.label ? T.bible.sourceLabel(p.label) : ''}`;
      const gloss = glossVersion();
      c.body.append(h('div', 'wtab rows', ...(p.words ?? []).filter(t => !t.mark).map(t => wordRow(t, ver.id, at, gloss))));
    }
  }
  return { box: c.box, name: T.study.original, chip: T.study.original, count };
}

function wordRow(t: Token, id: string, label: string, gloss: string): HTMLElement {
  const w = el('span', 'w', t.w || t.alt || '');
  langOf(w, id);
  if (!t.w) w.classList.add('alt-only');
  const m = el('span', 'm', t.morph_short ?? t.morph_text ?? '');
  if (t.morph_full) m.title = t.morph_full;
  const row = h('button', 'wrow', w, el('span', 'g', glossText(t, gloss)), m, el('span', 's', t.strong ?? ''));
  row.title = t.w ? T.study.studyWord : T.study.altOnly;
  row.addEventListener('click', () => showWord({ token: t, id, label }, 'push'));
  return row;
}

function copyVerse(v: VerseView) {
  const text = v.versions.map(ver => `${v.label} (${ver.title})\n${partsText(ver.parts)}`).join('\n\n');
  return copyText(text, T.study.copied(v.label));
}

const MENTION_SHOW = 6;

/** 이 절을 언급한 글: 자료마다 앞 몇 개만 보이고 나머지는 펼친다 */
function mentionSection(chip: string, name: string, iconName: IconName, groups: MentionGroup[]): Section {
  const count = groups.reduce((s, g) => s + g.items.length, 0);
  const c = card(name, iconName, count);
  for (const g of groups) {
    const row = (m: Mention) => mentionRow(g.id, m);
    const list = h('div', 'mlist', ...g.items.slice(0, MENTION_SHOW).map(row));
    c.body.append(el('div', 'vc-l', `${g.title} · ${num(g.items.length)}`), list);
    const rest = g.items.slice(MENTION_SHOW);
    if (rest.length) {
      const more = el('button', 'more-link', T.study.moreItems(num(rest.length)));
      more.addEventListener('click', () => { list.append(...rest.map(row)); more.remove(); });
      c.body.append(more);
    }
  }
  return { box: c.box, name, chip, count };
}

function mentionRow(id: string, m: Mention): HTMLElement {
  const [title, sub] = m.kind === 'user_note' ? [m.label, m.preview]
    : m.kind === 'entry' ? [m.title, isStrong(m.key) ? m.key : '']
    : m.kind === 'note' ? [m.label, m.title]
    : [m.title, T.study.bookText];
  const b = h('button', 'mrow', el('span', 'mr', title), el('span', 'mt', sub));
  b.addEventListener('click', () => openMention(id, m, 'push'));
  return b;
}
