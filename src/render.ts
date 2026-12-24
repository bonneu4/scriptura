// 코어가 준 조각을 그린다. 화면은 받은 조각(runs, blocks)을 그리기만 한다(HTML 을 받지 않는다).

import { call, type Block, type Part, type Run, type Span, type Token } from './api';
import { el } from './ui/dom';
import { firstVersion, langOf } from './state';
import { T } from './i18n';

export function parseItemLink(link: string): { id: string; key: string } | null {
  const m = link.match(/^item:([^/]+)\/(.+)$/);
  if (!m) return null;
  const [, id = '', key = ''] = m;
  return { id, key };
}

/** 기울임 = 보충어, hit = 찾은 곳 */
export function runsFrag(runs: Run[]): DocumentFragment {
  const f = document.createDocumentFragment();
  for (const r of runs) {
    if (!r.italic && !r.hit) { f.append(r.text); continue; }
    f.append(el(r.hit ? 'mark' : 'span', r.italic ? 'ital' : '', r.text));
  }
  return f;
}

export const runsText = (runs: Run[]) => runs.map(r => r.text).join('');

/** 한 절의 조각들(역본의 장절이 기준과 다르면 조각마다 작은 장절 표기) */
export function partsFrag(parts: Part[], supCls = 'own'): DocumentFragment {
  const f = document.createDocumentFragment();
  parts.forEach((p, i) => {
    if (i) f.append(' ');
    if (p.label) f.append(el('sup', supCls, p.label));
    f.append(runsFrag(p.runs));
  });
  return f;
}

export const partsText = (parts: Part[]) => parts.map(p => runsText(p.runs)).join(' ').trim();

// ── 자료의 그림 ──

/** 읽은 그림의 주소(자료 ID/이름 → blob URL) */
const images = new Map<string, Promise<string>>();

function imageUrl(id: string, name: string): Promise<string> {
  const key = `${id}/${name}`;
  let url = images.get(key);
  if (!url) {
    // 형식은 적지 않는다: 그림(jpg, png, gif, webp, bmp)은 브라우저가 내용으로 알아본다
    url = call('media', { id, name }).then(data => URL.createObjectURL(new Blob([data])));
    images.set(key, url);
    url.catch(() => images.delete(key));
  }
  return url;
}

/** 자료를 다시 읽으면 그림도 다시 읽는다 */
export function dropImages() {
  for (const url of images.values()) void url.then(u => URL.revokeObjectURL(u), () => {});
  images.clear();
}

function imageBox(id: string | undefined, name: string, alt: string): HTMLElement {
  const img = el('img', 'md-img');
  img.alt = alt;
  const fail = () => img.replaceWith(el('p', 'muted small', T.render.imageFailed(alt || name)));
  if (id) void imageUrl(id, name).then(u => { img.src = u; }, fail);
  else queueMicrotask(fail);
  return img;
}

/** 링크를 누르면 할 일. link = "ref:…" 또는 "item:…" */
export type LinkHandler = (link: string) => void;

/** 코어가 푼 본문 덩어리를 그린다. id = 그림이 담긴 자료 */
export function blocksFrag(blocks: Block[], onLink: LinkHandler, id?: string): DocumentFragment {
  const f = document.createDocumentFragment();
  let list: HTMLUListElement | null = null;
  for (const b of blocks) {
    if (b.kind !== 'item') list = null;
    if (b.kind === 'image') f.append(imageBox(id, b.name, b.alt));
    else if (b.kind === 'heading') f.append(spansInto(el(b.level <= 2 ? 'h4' : 'h5', 'md-h'), b.spans, onLink));
    else if (b.kind === 'para') f.append(spansInto(el('p', 'md-p'), b.spans, onLink));
    else if (b.kind === 'quote') f.append(spansInto(el('blockquote', 'md-q'), b.spans, onLink));
    else {
      if (!list) { list = el('ul', 'md-ul'); f.append(list); }
      list.append(spansInto(el('li'), b.spans, onLink));
    }
  }
  return f;
}

export function spansInto<E extends HTMLElement>(target: E, spans: Span[], onLink: LinkHandler): E {
  for (const s of spans) {
    let node: HTMLElement | Text;
    if (s.link) {
      const a = el('button', 'ref-link');
      a.append(s.hit ? el('mark', '', s.text) : s.text);
      const link = s.link;
      a.title = link.startsWith('ref:') ? T.render.goVerse : T.render.openItem;
      a.dataset.link = link;
      a.addEventListener('click', () => onLink(link));
      node = a;
    } else if (s.bold || s.italic) {
      node = el(s.bold ? 'strong' : 'em', s.bold && s.italic ? 'ital' : '');
      node.append(s.hit ? el('mark', '', s.text) : s.text);
    } else {
      node = s.hit ? el('mark', '', s.text) : document.createTextNode(s.text);
    }
    target.append(node);
  }
  return target;
}

// ── 원어 ──

/** 대응 번역어를 읽을 역본: 보이는 첫 역본(단어마다 다른 역본이 섞이지 않게). 단어 묶음마다 한 번 구한다 */
export const glossVersion = () => firstVersion() ?? 'krv';

export const glossText = (t: Token, ver: string) => t.gloss?.[ver] ?? '';

/** 인터리니어: 단어마다 원문 / 대응 번역어 / Strong 을 세로로 쌓은 단추. onHover = 단추마다 쪽지를 달 때 */
export function wordsFrag(words: Token[], id: string, onWord: (t: Token) => void, onHover?: (b: HTMLElement, t: Token) => void): HTMLElement {
  const box = el('span', 'wds');
  langOf(box, id);
  const ver = glossVersion();
  // 대응 번역어가 하나도 없는 절(번역어가 없는 자료: OSHB, 공인본문)은 번역어 줄을 두지 않는다
  const glossed = words.some(t => t.gloss && Object.keys(t.gloss).length);
  for (const t of words) {
    if (t.mark) { box.append(el('span', 'wd-mark', t.w)); continue; }
    const b = el('button', 'wd');
    const w = el('span', 'wd-w', t.w || t.alt || '');
    if (!t.w) b.classList.add('alt-only');
    onHover?.(b, t);
    const m = el('span', 'wd-m', t.strong ?? '');
    m.dir = 'ltr';
    if (glossed) {
      const g = el('span', 'wd-g', glossText(t, ver) || '·');
      g.lang = 'ko';
      g.dir = 'ltr';
      b.append(w, g, m);
    } else {
      b.append(w, m);
    }
    b.addEventListener('click', e => { e.stopPropagation(); onWord(t); });
    box.append(b);
  }
  return box;
}
