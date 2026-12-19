// 성경 보기의 고르기 판: 이동 판(책·장), 역본 고르기(역본과 차례, 대조 방식·본문 모양).

import { el, h, btn, segmented, kbd } from '../../ui/dom';
import { icon } from '../../ui/icons';
import { popover, closePopover, toast } from '../../ui/overlay';
import { S, bibles, bookOf, chapterCount, infoOf, setJSON, shownIds } from '../../state';
import { T, bookAbbr, bookName, kindName, langName } from '../../i18n';
import { KIND } from '../../i18n/values';
import { prefs, setLayout, setParallel, LAYOUTS, PARALLELS } from '../../prefs';
import { nav } from '../../nav';
import { B } from './state';
import { renderChapter } from './chapter';

const G = T.bible.groups;
const GROUPS: [string, [string, string][]][] = [
  [T.bible.ot, [[G.law, 'GEN EXO LEV NUM DEU'], [G.history, 'JOS JDG RUT 1SA 2SA 1KI 2KI 1CH 2CH EZR NEH EST'], [G.poetry, 'JOB PSA PRO ECC SNG'], [G.major, 'ISA JER LAM EZK DAN'], [G.minor, 'HOS JOL AMO OBA JON MIC NAM HAB ZEP HAG ZEC MAL']]],
  [T.bible.nt, [[G.gospels, 'MAT MRK LUK JHN'], [G.history, 'ACT'], [G.pauline, 'ROM 1CO 2CO GAL EPH PHP COL 1TH 2TH 1TI 2TI TIT PHM'], [G.general, 'HEB JAS 1PE 2PE 1JN 2JN 3JN JUD'], [G.prophecy, 'REV']]],
];
export const normName = (s: string) => s.toLowerCase().replace(/[\s.]/g, '');

export function openNavigator() {
  let picked = S.place.book;
  const filter = el('input', 'nav-filter');
  filter.placeholder = T.bible.filter;
  filter.spellcheck = false;
  filter.setAttribute('aria-label', T.bible.filterLabel);
  const booksCol = el('div', 'nav-books');
  const chCol = el('div', 'nav-chs');
  const byCode = new Map(S.books.map(b => [b.code, b]));
  const bookBtns: HTMLButtonElement[] = [];
  for (const [testament, groups] of GROUPS) {
    const col = h('div', 'nav-col', h('div', 'nav-colh', testament, el('span', '', testament === T.bible.ot ? T.bible.otCount : T.bible.ntCount)));
    for (const [g, codes] of groups) {
      const row = el('div', 'nav-bks');
      for (const code of codes.split(' ')) {
        const b = byCode.get(code);
        if (!b) continue;
        const bb = el('button', 'bk', bookName(b));
        bb.dataset.book = String(b.num);
        bb.title = `${bookName(b)} · ${bookAbbr(b)} · ${chapterCount(b)}`;
        bb.addEventListener('click', () => pick(b.num));
        bookBtns.push(bb);
        row.append(bb);
      }
      col.append(h('div', 'nav-g', h('div', 'nav-gl', g), row));
    }
    booksCol.append(col);
  }
  const drawChapters = () => {
    const b = bookOf(picked);
    if (!b) return;
    const grid = el('div', 'chs');
    for (let c = 1; c <= b.chapters; c++) {
      const cb = el('button', c === S.place.chapter && picked === S.place.book ? 'on' : '', String(c));
      cb.addEventListener('click', () => { closePopover(); nav.go({ book: picked, chapter: c }); });
      grid.append(cb);
    }
    chCol.replaceChildren(h('div', 'nav-colh', bookName(b), el('span', '', chapterCount(b))), grid);
    for (const bb of bookBtns) {
      const on = Number(bb.dataset.book) === picked;
      bb.classList.toggle('on', on);
      bb.setAttribute('aria-pressed', String(on));
    }
  };
  const pick = (n: number) => {
    picked = n;
    if (bookOf(n)?.chapters === 1) { closePopover(); nav.go({ book: n, chapter: 1 }); return; }
    drawChapters();
    chCol.querySelector<HTMLButtonElement>('.chs button')?.focus();
  };
  filter.addEventListener('input', () => {
    const k = normName(filter.value);
    for (const bb of bookBtns) {
      const b = bookOf(Number(bb.dataset.book));
      const hit = !k || b && [b.ko_name, b.ko_abbr, b.en_name, b.en_abbr, b.code].map(normName).some(n => n.startsWith(k));
      bb.classList.toggle('dim', !hit);
    }
  });
  filter.addEventListener('keydown', e => {
    if (e.key !== 'Enter' || e.isComposing) return;
    e.preventDefault();
    const first = bookBtns.find(bb => !bb.classList.contains('dim'));
    if (first) pick(Number(first.dataset.book));
  });
  drawChapters();
  popover(B.ui.passage, h('div', 'nav-pop', h('div', 'nav-fbox', icon('search'), filter, kbd('G')), h('div', 'nav-body', booksCol, chCol)), { cls: 'pop-nav', label: T.bible.navigator });
  filter.focus();
}

export function openVersions() {
  const box = el('div', 'ver-pop');
  const setShown = (ids: string[]) => { setJSON('versions', ids); draw(); void renderChapter(); };
  const draw = () => {
    const shown = shownIds();
    const order = [...shown, ...bibles().map(b => b.id).filter(id => !shown.includes(id))];
    const list = el('ul', 'ver-list');
    for (const id of order) {
      const info = infoOf(id)!;
      const on = shown.includes(id);
      const cb = el('input');
      cb.type = 'checkbox';
      cb.checked = on;
      cb.addEventListener('change', () => {
        const next = cb.checked ? [...shown, id] : shown.filter(x => x !== id);
        if (next.length === 0) { cb.checked = true; toast(T.bible.oneVersion, { bad: true, icon: 'info' }); return; }
        setShown(next);
      });
      const li = h('li', '', h('label', 'ver-item', cb, h('span', 'ver-t', info.title), h('span', 'ver-k', info.kind === KIND.original ? kindName(KIND.original) : langName(info.language))));
      if (on) {
        const i = shown.indexOf(id);
        const move = (d: -1 | 1) => {
          const next = shown.filter(x => x !== id);
          next.splice(i + d, 0, id);
          setShown(next);
        };
        li.append(btn({ icon: 'chevronUp', title: T.bible.up(info.title), cls: 'ghost sm', disabled: i === 0, onClick: () => move(-1) }),
          btn({ icon: 'chevronDown', title: T.bible.down(info.title), cls: 'ghost sm', disabled: i === shown.length - 1, onClick: () => move(1) }));
      }
      list.append(li);
    }
    const mode = shown.length > 1
      ? h('div', 'pop-row', h('span', 'pop-l', T.bible.parallel), segmented(PARALLELS, prefs.parallel, setParallel))
      : h('div', 'pop-row', h('span', 'pop-l', T.bible.layout), segmented(LAYOUTS, prefs.layout, setLayout));
    box.replaceChildren(h('div', 'pop-h', T.bible.shown), h('p', 'pop-sub', T.bible.shownSub), list, mode);
  };
  draw();
  popover(B.ui.vers, box, { cls: 'pop-ver', label: T.bible.shown });
}
