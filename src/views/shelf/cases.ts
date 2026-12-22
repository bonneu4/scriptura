// 책장: 선반마다 꽂힌 책, 이어 읽기, 이름으로 거르기. 정리 중이면 책을 옮기고 켜고 끈다(arrange.ts).

import { call } from '../../api';
import { T, num } from '../../i18n';
import { nav } from '../../nav';
import { dropImages } from '../../render';
import { S, infoOf, setLibrary } from '../../state';
import { $, btn, el, empty, field, h } from '../../ui/dom';
import { icon } from '../../ui/icons';
import { fail, toast } from '../../ui/overlay';
import { enableShelfDrag, hueButton, slot } from './arrange';
import { cover } from './cover';
import { openRead, openShelf, readAts, readable, shelfLabel, shelves, V } from './state';

/** 책장을 그린다(정리 중이면 책마다 옮기기 단추를 단다) */
export function renderShelf(v: HTMLElement) {
  const books = S.lib.items.filter(readable);
  const room = el('div', 'room');
  for (const p of S.lib.problems) room.append(h('div', 'notice bad', icon('alert'), el('span', '', p)));
  if (V.arranging && books.length) room.append(el('p', 'muted small arr-hint', T.shelf.arrangeHint));
  if (!books.length) {
    room.append(empty('library', T.shelf.empty, T.shelf.emptySub,
      btn({ icon: 'download', text: T.shelf.fetch, cls: 'primary', onClick: () => nav.openFetch() })));
  } else {
    if (!V.arranging) {
      const resume = resumeRow();
      if (resume) room.append(resume);
    }
    const cases = el('div', V.arranging ? 'cases arr' : 'cases');
    for (const [name, list] of shelves()) {
      const ledge = el('div', 'ledge');
      ledge.dataset.shelf = name;
      for (const [n, i] of list.entries()) ledge.append(V.arranging ? slot(i, n, list, name) : cover(i));
      const head = h('h2', 'sec-h', shelfLabel(name), el('em', '', T.shelf.books(list.length)));
      if (V.arranging) head.append(hueButton(name));
      cases.append(h('section', 'case', head, ledge));
    }
    room.append(cases);
    if (V.arranging) enableShelfDrag(cases);
  }
  if (V.arranging) room.append(h('div', 'folder-line', icon('folderOpen'), el('span', '', T.shelf.dataDir(S.lib.dir))));
  v.replaceChildren(shelfBar(books.length, room), h('div', 'scroll', room));
  if (V.refocus) {
    v.querySelector<HTMLElement>(V.refocus.id ? `.slot[data-id="${CSS.escape(V.refocus.id)}"] ${V.refocus.sel}` : V.refocus.sel)?.focus();
    V.refocus = null;
  }
}

/** 책장의 머리: 책 수, 이름으로 거르기, 정리, 자료 받기. 정리 중이면 다시 읽기와 마치기 */
function shelfBar(books: number, room: HTMLElement): HTMLElement {
  const count = el('span', 'badge', books ? T.shelf.books(books) : '');
  const get = btn({ icon: 'download', text: T.shelf.fetch, cls: 'sm secondary', onClick: () => nav.openFetch() });
  const head = (title: string) => h('span', 'bar-title', icon('library'), title);
  if (V.arranging) {
    return h('header', 'bar', head(T.shelf.arranging), count, el('span', 'grow'),
      btn({ icon: 'refresh', text: T.shelf.reload, title: T.shelf.reloadSub, cls: 'sm ghost', onClick: () => void reload() }),
      get, btn({ icon: 'check', text: T.shelf.done, title: T.shelf.doneSub, cls: 'sm primary', onClick: () => setArranging(false) }));
  }
  const f = field(T.shelf.find, 'search', 'shelf-find');
  if (books) f.input.addEventListener('input', () => filterCovers(room, f.input.value));
  return h('header', 'bar', head(T.shelf.title), count, el('span', 'grow'), f.box,
    btn({ icon: 'pen', text: T.shelf.arrange, title: T.shelf.arrangeSub, cls: 'sm ghost arrange', disabled: !books, onClick: () => setArranging(true) }), get);
}

/** 서가 폴더를 다시 읽는다 */
async function reload() {
  try {
    const lib = await call('reload_library');
    dropImages();
    setLibrary(lib);
    toast(T.shelf.reloaded);
  } catch (e) { fail(e); }
}

/** 이어 읽기: 최근에 읽은 책 셋 */
function resumeRow(): HTMLElement | null {
  const at = readAts();
  const recent = Object.entries(at).filter(([id]) => infoOf(id) && readable(infoOf(id)!)).sort((a, b) => b[1].t - a[1].t).slice(0, 3);
  if (!recent.length) return null;
  const row = el('div', 'resume-row');
  for (const [id, r] of recent) {
    const i = infoOf(id)!;
    const b = h('button', 'rcard', cover(i, 'mini'),
      h('span', 'r-txt', el('span', 'r-book', i.title), el('span', 'r-item', r.title), el('span', 'r-pos', `${num(r.pos)} / ${num(r.total)}`)),
      icon('chevronRight', 'r-go'));
    b.title = T.shelf.resumeOne(i.title, r.title);
    b.addEventListener('click', () => openRead(id, r.key));
    row.append(b);
  }
  return h('section', 'resume', h('h2', 'sec-h', T.shelf.resume), row);
}

/** 책 이름으로 거르기: 맞지 않는 표지를 숨긴다 */
function filterCovers(room: HTMLElement, query: string) {
  const q = query.trim().toLowerCase();
  for (const sec of room.querySelectorAll<HTMLElement>('.case')) {
    let any = false;
    for (const c of sec.querySelectorAll<HTMLElement>('.cover')) {
      const hit = !q || (c.title ?? '').toLowerCase().includes(q);
      c.hidden = !hit;
      any ||= hit;
    }
    sec.hidden = !any;
  }
}

function setArranging(on: boolean) {
  V.arranging = on;
  renderShelf($('view-shelf'));
  // 정리를 마치면 정리 단추로, 시작하면 첫 책의 옮기기 단추로
  const v = $('view-shelf');
  (on ? v.querySelector<HTMLElement>('.slot-ctl button:not(:disabled)') : v.querySelector<HTMLElement>('.bar .btn.arrange'))?.focus();
}

/** 자료 받기면 책장으로, 정리 중이면 마친다(Esc) */
export function shelfEscape(): boolean {
  if (V.mode.at === 'fetch') { openShelf(); return true; }
  if (!V.arranging || V.mode.at !== 'shelf') return false;
  setArranging(false);
  return true;
}
