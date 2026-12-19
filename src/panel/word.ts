// 연구 칸의 단어 연구: 낱말 정보, 번역 분포, 사전, 용례.

import { call, type Dist, type Token, type WordStudy } from '../api';
import { T, num } from '../i18n';
import { nav } from '../nav';
import { bookNameOf, byShelf, langOf, langStrong, titleOf } from '../state';
import { btn, el, h, select } from '../ui/dom';
import { fail } from '../ui/overlay';
import { Pager, newest } from '../ui/paging';
import { entryInline } from './entry';
import { card, frame, page, setTitle, type Mode } from './frame';
import { noteButton, noteTargetFor } from './note';
import { strongBrief } from './words';

export type WordPlace = { token: Token; id: string; label: string };

export function showWord(wp: WordPlace, mode: Mode = 'root') {
  nav.revealPanel();
  page('word', () => drawWord(wp), mode);
}

function drawWord(wp: WordPlace) {
  const t = wp.token;
  const actions: HTMLElement[] = [];
  if (t.strong) {
    actions.push(usesButton(t.strong), strongNoteButton(t.strong, `${t.strong} ${t.lemma || t.w || t.alt || ''}`.trim()));
  }
  const body = frame({ tab: 'word', title: t.w || t.alt || '', sub: `${wp.label} · ${titleOf(wp.id)}`, titleLang: e => { langOf(e, wp.id); e.classList.add('p-title-w'); }, actions });
  if (!t.w) body.append(el('p', 'notice', T.study.altOnlyNote));
  body.append(h('section', 'card', h('div', 'card-body pad-top', wordInfo(wp))));
  if (!t.strong) {
    body.append(el('p', 'muted small pad', T.study.noStrong));
    return;
  }
  body.append(...studySections(t.strong));
}

/** 낱말 정보: 원형, 다른 본문, Strong 번호, 품사, 대응 번역어 */
function wordInfo({ token: t, id }: WordPlace): HTMLElement {
  const dl = el('dl', 'word-info');
  const row = (k: string, v: string | undefined, lang = false) => {
    if (!v) return;
    const dd = el('dd', '', v);
    if (lang) langOf(dd, id);
    dl.append(el('dt', '', k), dd);
  };
  row(T.study.lemma, t.lemma, true);
  if (t.alt !== undefined) row(T.study.alt, t.alt === '' ? T.study.none : t.alt, t.alt !== '');
  row('Strong', t.strong);
  if (t.morph_full) {
    row(T.study.morph, t.morph_full);
    // 코드와 줄임말. 원본 줄임말이 풀이와 다르면 함께 적는다(원본이 코드를 잘못 읽은 곳이 있다)
    const orig = (t.morph_text ?? '').replace(/\[[pn]\]/g, '');
    // 영어 화면에서는 줄임말이 곧 코드라 한 번만 적는다
    row(T.study.code, [t.morph, t.morph_short !== t.morph ? t.morph_short : '', orig && orig !== t.morph_short ? T.study.origShort(orig) : ''].filter(Boolean).join(' · '));
  } else if (t.morph_text || t.morph) {
    row(T.study.morph, [t.morph_text, t.morph && `(${t.morph})`].filter(Boolean).join(' '));
  }
  for (const [id, g] of byShelf(t.gloss ?? {})) {
    row(T.study.gloss(titleOf(id)), g);
  }
  return dl;
}

const usesButton = (strong: string) =>
  btn({ icon: 'textSearch', text: T.study.allUses, title: T.study.allUsesSub, cls: 'sm secondary', onClick: () => void nav.runStrong(strong) });

const strongNoteButton = (strong: string, label: string) =>
  noteButton(noteTargetFor(`strong:${strong}`, label), T.study.strongNote(strong));

export function showStrong(strong: string) {
  nav.revealPanel();
  page('word', () => {
    const body = frame({ tab: 'word', title: strong, sub: `Strong ${strong}`, titleLang: e => { langStrong(e, strong); e.classList.add('p-title-w'); }, actions: [usesButton(strong), strongNoteButton(strong, strong)] });
    // 제목은 원형: 원어분석 자료에 있으면 그것, 없으면 사전의 표제
    const brief = strongBrief(strong);
    // 읽는 사이 다른 단어를 열었으면 그 제목을 건드리지 않는다
    const rename = (word: string) => { if (sec?.isConnected) setTitle(word); };
    body.append(...studySections(strong, s => {
      if (s.lemma) rename(s.lemma);
      else void brief.then(b => { if (b) rename(b.word); });
    }));
    const sec = body.lastElementChild;
  });
}

const DIST_SHOW = 8;

/** 번역 분포, 사전, 용례 묶음. head = 단어 연구를 읽은 뒤 할 일(Strong 으로만 열었을 때) */
function studySections(strong: string, head?: (s: WordStudy) => void): HTMLElement[] {
  const dist = card(T.study.distribution, 'columns');
  const dict = card(T.study.dict, 'book');
  const uses = card(T.study.uses, 'listTree');
  dist.body.append(el('p', 'muted small', T.study.counting));

  // 사전 뜻: Strong 번호가 같은 항목만(추측하지 않는다)
  void call('lookup', { key: strong }).then(found => {
    if (found.length === 0) dict.body.append(el('p', 'muted small', T.study.noDict(strong)));
    for (const e of found) dict.body.append(entryInline(e));
  }).catch(e => dict.body.append(el('p', 'notice bad', String(e))));

  void call('word_study', { strong, book: null, gloss: null, version: null, offset: 0, all: false }).then(s => {
    dist.body.replaceChildren();
    head?.(s);
    if (s.total === 0) {
      dist.body.append(el('p', 'muted small', T.study.noUses(strong)));
      uses.box.hidden = true;
      return;
    }
    dist.head.querySelector('.card-t')!.after(el('span', 'badge', T.study.totals(num(s.total), num(s.verses))));
    dist.body.append(el('p', 'muted small', s.sources.join(', ')), ...s.dist.map(distBox));
    if (s.forms.length > 1) dist.body.append(formsBox(s));
    fillUses(uses.body, s);
    uses.head.querySelector('.card-t')!.after(el('span', 'badge', num(s.total)));
  }).catch(e => { dist.body.replaceChildren(el('p', 'notice bad', String(e))); });
  return [dist.box, dict.box, uses.box];
}

/** 역본 하나의 번역 분포: 번역어마다 막대(많은 것부터, 앞 몇 개만 보이고 나머지는 펼친다) */
function distBox(d: Dist): HTMLElement {
  const list = el('div', 'bars');
  const max = d.items[0]?.[1] ?? 1;
  d.items.forEach(([g, n], i) => {
    const fill = el('span', 'bar-f');
    fill.style.width = `${Math.max(2, (n * 100) / max)}%`;
    const r = h('div', 'bar-r', el('span', 'bar-g', g), h('span', 'bar-t', fill), el('span', 'bar-n', `${num(n)} · ${Math.round((n * 100) / d.total)}%`));
    r.hidden = i >= DIST_SHOW;
    list.append(r);
  });
  const box = h('div', 'dist', h('div', 'vc-l', T.study.times(d.title, num(d.total))), list);
  const restNote = () => { if (d.rest) box.append(el('p', 'muted small', T.study.restGloss(d.rest))); };
  const hidden = Math.max(0, d.items.length - DIST_SHOW);
  if (!hidden) { restNote(); return box; }
  const open = el('button', 'more-link', T.study.moreGloss(hidden));
  open.addEventListener('click', () => { for (const r of list.children) (r as HTMLElement).hidden = false; open.remove(); restNote(); });
  box.append(open);
  return box;
}

/** 원문의 형태와 횟수 */
function formsBox(s: WordStudy): HTMLElement {
  const chips = el('div', 'forms');
  for (const [f, n] of s.forms) {
    const w = el('span', 'wform-w', f);
    langStrong(w, s.strong);
    chips.append(h('span', 'wform', w, el('span', 'n', ` ${n}`)));
  }
  return h('div', 'dist', el('div', 'vc-l', T.study.forms), chips);
}

/** 용례 목록: 책 고르기, 100개씩 더 보기. 줄을 누르면 그 절로 간다 */
function fillUses(sec: HTMLElement, first: WordStudy) {
  const strong = first.strong;
  const list = el('div', 'uses rows');
  let book: number | null = null;
  const turn = newest();
  const more = new Pager(T.paging.items, () => load(false));
  const add = (s: WordStudy) => {
    for (const u of s.uses) {
      const b = el('button', 'urow');
      const w = el('span', u.alt_only ? 'uw alt-only' : 'uw', u.w);
      langStrong(w, strong);
      const g = byShelf(u.gloss).map(([, x]) => x).filter(Boolean).join(' · ');
      b.append(el('span', 'ur', u.label), w, el('span', 'ug', g));
      b.addEventListener('click', () => {
        for (const x of list.querySelectorAll('.on')) x.classList.remove('on');
        b.classList.add('on');
        nav.goAnchor(u.anchor);
      });
      list.append(b);
    }
    more.set(more.shown + s.uses.length, s.shown);
  };
  const load = async (reset: boolean) => {
    const fresh = turn();
    let s: WordStudy;
    try {
      s = await call('word_study', { strong, book, gloss: null, version: null, offset: reset ? 0 : more.shown, all: false });
    } catch (e) {
      if (fresh()) fail(e, T.search.usesFailed);
      return;
    }
    if (!fresh()) return;
    if (reset) { list.replaceChildren(); more.set(0, 0); }
    add(s);
  };
  if (first.by_book.length > 1) {
    sec.append(select(
      [{ value: '', label: T.study.allBooks(num(first.total)) }, ...first.by_book.map(([b, n]) => ({ value: String(b), label: `${bookNameOf(b)} (${num(n)})` }))],
      '', v => { book = v ? Number(v) : null; void load(true); }, T.study.byBook));
  }
  sec.append(list, more.btn);
  add(first);
}
