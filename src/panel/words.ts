// 원어 낱말의 한 줄 뜻과, 본문의 원어를 가리키면 뜨는 쪽지. 뜻은 Strong 번호가 같은 사전 항목에 적힌 것만 보인다.

import { call, type EntryView, type Token } from '../api';
import { el, h } from '../ui/dom';
import { placeBy } from '../ui/overlay';
import { S, isStrong, langOf, langStrong } from '../state';
import { T } from '../i18n';

export type Brief = { word: string; gloss: string; source: string };

/** 번호 → 한 줄 뜻. 자료 서가가 바뀌면 새로 읽는다 */
const cache = new Map<string, Promise<Brief | null>>();
let cachedLib: unknown = null;

/** 사전 항목의 한 줄 뜻: 본문의 첫 인용("> 뜻"). 없는 사전이면 빈 글 */
const meaning = (e: EntryView) => {
  const q = e.blocks.find(b => b.kind === 'quote');
  return q && 'spans' in q ? q.spans.map(s => s.text).join('') : '';
};

export function strongBrief(strong: string): Promise<Brief | null> {
  if (cachedLib !== S.lib) { cache.clear(); cachedLib = S.lib; }
  let p = cache.get(strong);
  if (!p) {
    p = call('lookup', { key: strong }).then(found => {
      const e = found.find(x => isStrong(x.key) && meaning(x));
      return e ? { word: e.aliases[0] ?? e.title, gloss: meaning(e), source: e.source } : null;
    }, () => null);
    cache.set(strong, p);
  }
  return p;
}

// ── 쪽지 ──

let box: HTMLElement | null = null;
let at: HTMLElement | null = null;
let timer = 0;

export function hideWordPeek() {
  window.clearTimeout(timer);
  box?.remove();
  box = null;
}

/** 본문의 원어 단추 b 를 가리키면 원형, 번호, 뜻, 품사를 보인다 */
export function hoverWord(b: HTMLElement, t: Token, id: string) {
  b.addEventListener('mouseenter', () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => void show(b, t, id), 220);
  });
  b.addEventListener('mouseleave', hideWordPeek);
  b.addEventListener('pointerdown', hideWordPeek);
}

async function show(b: HTMLElement, t: Token, id: string) {
  const brief = t.strong ? await strongBrief(t.strong) : null;
  if (!b.isConnected || !b.matches(':hover')) return;
  hideWordPeek();
  const w = el('b', 'wp-w', brief?.word ?? t.lemma ?? (t.w || t.alt));
  if (t.strong) langStrong(w, t.strong); else langOf(w, id);
  const morph = t.morph_full ?? t.morph_text;
  const peek = h('div', 'peek wp', h('div', 'wp-h', w, t.strong ? el('span', 'wp-s', t.strong) : null),
    brief ? el('div', 'wp-g', brief.gloss) : null,
    morph ? el('div', 'wp-m', morph) : null,
    t.w ? null : el('div', 'wp-m', T.words.altOnly));
  document.body.append(peek);
  const r = b.getBoundingClientRect();
  placeBy(peek, r, r.left, 6);
  box = peek;
  at = b;
}
// 낱말이 든 칸이 움직이면 쪽지가 낱말에서 떨어지므로 거둔다(연구 칸처럼 다른 칸이 움직인 것은 상관없다)
document.addEventListener('scroll', e => { if (box && at && e.target instanceof Node && e.target.contains(at)) { box.remove(); box = null; } }, true);
