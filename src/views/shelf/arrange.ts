// 서재 정리: 책을 옮기고(단추, 메뉴, 끌기), 켜고 끄고, 지운다. 바꾼 것은 사용자 데이터 파일에 저장된다.

import { call, type Info } from '../../api';
import { T } from '../../i18n';
import { HUE, KIND } from '../../i18n/values';
import { dropImages } from '../../render';
import { S, setLibrary } from '../../state';
import { $, btn, el, field, h, toggle } from '../../ui/dom';
import { trackDrag } from '../../ui/drag';
import { dialog, fail, menu, toast, type MenuItem } from '../../ui/overlay';
import { cover } from './cover';
import { forgetReadAt, homeShelf, moved, shelfHues, shelfLabel, shelfOf, shelves, V } from './state';

/** 정리 중인 책 한 칸: 옮기기(앞·뒤), 켜고 끄기, 더 보기(다른 선반으로, 지우기) 위에 표지 */
export function slot(i: Info, n: number, list: Info[], name: string): HTMLElement {
  const mv = (d: -1 | 1) => {
    const j = n + d;
    const b = btn({ icon: d < 0 ? 'chevronLeft' : 'chevronRight', title: d < 0 ? T.shelf.forward : T.shelf.backward, cls: `ghost sm mv${d < 0 ? 'l' : 'r'}`, disabled: j < 0 || j >= list.length,
      onClick: () => { V.refocus = { id: i.id, sel: `.mv${d < 0 ? 'l' : 'r'}` }; void place(i.id, name, j); } });
    return b;
  };
  const sw = toggle(i.on, T.shelf.turnOn(i.title), on => {
    V.refocus = { id: i.id, sel: '.switch' };
    const off = new Set(S.lib.items.filter(x => !x.on).map(x => x.id));
    if (on) off.delete(i.id); else off.add(i.id);
    void saveShelf({ off: [...off] });
  });
  const more = btn({ icon: 'more', title: T.shelf.more, cls: 'ghost sm slot-more' });
  more.setAttribute('aria-haspopup', 'menu');
  more.addEventListener('click', () => {
    const items: MenuItem[] = [{ icon: 'arrowRight', text: T.shelf.otherShelf, run: () => shelfMenu(more, i) }];
    if (i.shelf) items.push({ icon: 'rotateCcw', text: T.shelf.homeShelf(shelfLabel(homeShelf(i))), run: () => { V.refocus = { id: i.id, sel: '.slot-more' }; void place(i.id, homeShelf(i), Infinity); } });
    items.push({ icon: 'trash', text: T.shelf.remove, danger: true, run: () => confirmDelete(i) });
    menu(more, items);
  });
  const s = h('div', `slot${i.on ? '' : ' off'}`, h('div', 'slot-ctl', mv(-1), mv(1), sw, more), cover(i, 'grab'));
  s.dataset.id = i.id;
  return s;
}

function shelfMenu(anchor: HTMLElement, i: Info) {
  const here = shelfOf(i);
  const names = shelves().map(([name]) => name).filter(name => name !== here);
  if (!names.includes(homeShelf(i)) && homeShelf(i) !== here) names.push(homeShelf(i));
  const items: MenuItem[] = names.map(name => ({ icon: 'library', text: shelfLabel(name), run: () => { V.refocus = { id: i.id, sel: '.slot-more' }; void place(i.id, name, Infinity); } }));
  items.push({ icon: 'plus', text: T.shelf.newShelf, run: () => newShelf(i) });
  menu(anchor, items);
}

function newShelf(i: Info) {
  const f = field(T.shelf.shelfName, 'library');
  const ok = btn({ text: T.shelf.move, cls: 'primary' });
  const msg = el('p', 'notice bad');
  msg.hidden = true;
  const go = () => {
    const name = f.input.value.trim();
    if (!name) { msg.textContent = T.shelf.noName; msg.hidden = false; f.input.focus(); return; }
    d.close();
    V.refocus = { id: i.id, sel: '.slot-more' };
    void place(i.id, name, Infinity);
  };
  ok.addEventListener('click', go);
  f.input.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); go(); } });
  const d = dialog(T.shelf.newShelfTitle, h('div', 'form-col', f.box, msg), { sub: T.shelf.newShelfSub(i.title), actions: [btn({ text: T.shelf.close, cls: 'ghost', onClick: () => d.close() }), ok] });
  requestAnimationFrame(() => f.input.focus());
}

/** 책을 지운다: 자료 파일을 휴지통으로 옮긴다 */
function confirmDelete(i: Info) {
  const run = btn({ icon: 'trash', text: T.shelf.trash, cls: 'secondary danger' });
  const body = h('div', 'form-col',
    el('p', '', T.shelf.trashSub(i.title)),
    el('p', 'muted', i.kind === KIND.book ? T.shelf.keepBookNotes : T.shelf.keepNotes));
  const d = dialog(T.shelf.removeTitle, body, { actions: [btn({ text: T.shelf.close, cls: 'ghost', onClick: () => d.close() }), run] });
  // 지운 뒤 포커스: 같은 선반의 다음 책(없으면 앞 책)
  const list = shelves().find(([name]) => name === shelfOf(i))?.[1] ?? [];
  const k = list.findIndex(x => x.id === i.id);
  const near = list[k + 1] ?? list[k - 1];
  run.addEventListener('click', async () => {
    run.disabled = true;
    let lib;
    try { lib = await call('shelf_delete', { id: i.id }); } catch (e) { run.disabled = false; fail(e); return; }
    if (near) V.refocus = { id: near.id, sel: '.slot-more' };
    d.close();
    forgetReadAt(i.id);
    dropImages();
    setLibrary(lib);
    toast(T.shelf.trashed(i.title));
    // 선반에 남은 책이 없으면 정리 마치기 단추로
    if (!near) $('view-shelf').querySelector<HTMLElement>('.bar .btn.primary')?.focus();
  });
}

/** 선반 제목 옆의 색 단추(정리 중): 누르면 표지 색을 고르는 메뉴 */
export function hueButton(name: string): HTMLElement {
  const b = h('button', 'hue-btn', el('i', `swatch c-${shelfHues().get(name)}`));
  b.dataset.shelf = name;
  b.title = T.shelf.hue;
  b.setAttribute('aria-label', `${shelfLabel(name)}: ${T.shelf.hue}`);
  b.setAttribute('aria-haspopup', 'menu');
  b.addEventListener('click', () => hueMenu(b, name));
  return b;
}

function hueMenu(anchor: HTMLElement, name: string) {
  const now = shelfHues().get(name);
  const set = (hue: string | null) => {
    const next = { ...S.lib.hue };
    if (hue) next[name] = hue; else delete next[name];
    V.refocus = { id: '', sel: `.hue-btn[data-shelf="${CSS.escape(name)}"]` };
    void saveShelf({ hue: next });
  };
  const items: MenuItem[] = HUE.map(hue => ({ swatch: hue, text: T.shelf.hues[hue], on: hue === now, run: () => set(hue) }));
  if (S.lib.hue[name]) items.push({ icon: 'rotateCcw', text: T.shelf.hueDefault, run: () => set(null) });
  menu(anchor, items);
}

/** 서재 설정을 바꾼다. 주지 않은 것은 지금 그대로 */
async function saveShelf(o: { order?: string[]; off?: string[]; shelf?: Record<string, string>; arranged?: boolean; hue?: Record<string, string> }) {
  const items = S.lib.items;
  const req = {
    order: o.order ?? items.map(i => i.id),
    off: o.off ?? items.filter(i => !i.on).map(i => i.id),
    shelf: o.shelf ?? Object.fromEntries(items.filter(i => i.shelf).map(i => [i.id, i.shelf])),
    arranged: o.arranged ?? S.lib.arranged,
    hue: o.hue ?? S.lib.hue,
  };
  try { setLibrary(await call('shelf_set', req)); } catch (e) { V.refocus = null; fail(e); }
}

/** 책을 선반 to 의 at 번째 자리로 옮기고 저장한다 */
const place = (id: string, to: string, at: number) => saveShelf({ ...moved(id, to, at), arranged: true });

/** 정리 중에 표지를 끌어 옮긴다(포인터로. HTML 끌어 놓기는 자료 넣기의 폴더 끌어 놓기와 겹친다).
 *  놓을 자리는 포인터 아래 선반에서 정한다: 포인터보다 아래 줄이거나 같은 줄에서 가운데가 오른쪽인 첫 책의 앞 */
export function enableShelfDrag(cases: HTMLElement) {
  cases.addEventListener('pointerdown', e => {
    const c = (e.target as HTMLElement).closest('.slot > .cover');
    if (!c || e.button !== 0) return;
    const s = c.parentElement as HTMLElement;
    const id = s.dataset.id!;
    e.preventDefault();
    const x0 = e.clientX, y0 = e.clientY;
    let started = false;
    let drop: { shelf: string; at: number } | null = null;
    const mark = el('div', 'drop-mark');
    trackDrag(s, ev => {
      if (!started) {
        if (Math.hypot(ev.clientX - x0, ev.clientY - y0) < 5) return;
        started = true;
        s.classList.add('dragging');
        document.body.classList.add('dragging-item');
      }
      s.style.transform = `translate(${ev.clientX - x0}px, ${ev.clientY - y0}px)`;
      const ledge = document.elementsFromPoint(ev.clientX, ev.clientY).find(x => x.classList.contains('ledge')) as HTMLElement | undefined;
      if (!ledge) { mark.remove(); drop = null; return; }
      const slots = [...ledge.querySelectorAll<HTMLElement>('.slot')].filter(x => x !== s);
      const at = dropAt(slots, ev);
      drop = { shelf: ledge.dataset.shelf!, at };
      placeMark(mark, ledge, slots, at, s.offsetHeight);
      if (mark.parentElement !== ledge) ledge.append(mark);
    }, ok => {
      mark.remove();
      if (!ok || !started || !drop) return;
      const list = shelves().find(([name]) => name === drop!.shelf)?.[1] ?? [];
      const from = list.findIndex(x => x.id === id);
      if (from >= 0 && from === drop.at) return;
      void place(id, drop.shelf, drop.at);
    });
  });
}

/** 놓을 자리: 포인터보다 아래 줄이거나 같은 줄에서 가운데가 오른쪽인 첫 책의 앞(없으면 끝) */
function dropAt(slots: HTMLElement[], p: { clientX: number; clientY: number }): number {
  const k = slots.findIndex(x => {
    const r = x.getBoundingClientRect();
    return p.clientY < r.top || (p.clientY <= r.bottom && p.clientX < r.left + r.width / 2);
  });
  return k < 0 ? slots.length : k;
}

/** 놓을 자리에 선을 긋는다: 그 책의 왼쪽(끝이면 마지막 책의 오른쪽) 틈. height = 빈 선반일 때의 높이 */
function placeMark(mark: HTMLElement, ledge: HTMLElement, slots: HTMLElement[], at: number, height: number) {
  const lr = ledge.getBoundingClientRect();
  const ref = slots[at] ?? slots.at(-1);
  const r = ref?.getBoundingClientRect();
  const gap = parseFloat(getComputedStyle(ledge).columnGap) || 0;
  const x = r ? (slots[at] ? r.left - gap / 2 : r.right + gap / 2) : lr.left + parseFloat(getComputedStyle(ledge).paddingLeft);
  mark.style.left = `${x - lr.left}px`;
  mark.style.top = `${r ? r.top - lr.top : 0}px`;
  mark.style.height = `${r ? r.height : height}px`;
}
