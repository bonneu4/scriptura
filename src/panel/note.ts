// 연구 노트: 대상(절·단어·자료 항목) 하나에 노트 하나. 글은 저절로 저장되고, 모두 지우면 노트가 없어진다.
// 연구 칸의 노트 탭에서 쓴다. 노트 화면도 같은 편집기(noteEditor)를 쓴다.

import { call, type NoteRec } from '../api';
import { el, h, btn, timeText, setLabel } from '../ui/dom';
import { icon } from '../ui/icons';
import { toast, fail } from '../ui/overlay';
import { partsFrag } from '../render';
import { firstVersion, langOf, refLabel } from '../state';
import { frame, page, type Mode } from './frame';
import { collectAdd } from '../collecting';
import { emit } from '../events';
import { nav } from '../nav';
import { Autosave, flushEdits } from '../autosave';
import { unsavedText } from '../unsaved';
import { T } from '../i18n';

/** 노트를 붙일 대상: 표기, 이름, 대상을 여는 방법 */
export type NoteTarget = { target: string; label: string; open: () => void };

let noteTarget: NoteTarget | null = null;
const SAVE_DELAY = 400;

/** "kind:나머지" 꼴의 대상 표기를 나눈다 */
export function splitTarget(target: string): [kind: string, rest: string] {
  const i = target.indexOf(':');
  return [target.slice(0, i), target.slice(i + 1)];
}

/** 대상 표기 → 대상. 절은 그 장으로 가서 연구 탭을 연다 */
export function noteTargetFor(target: string, label: string): NoteTarget {
  const [kind, rest] = splitTarget(target);
  if (kind === 'verse') {
    const a = Number(rest);
    return { target, label, open: () => { nav.goAnchor(a); nav.showVerse(a); } };
  }
  if (kind === 'strong') {
    return {
      target, label, open: () => void call('lookup', { key: rest }).then(found => {
        const [first] = found;
        if (first) nav.showEntry(first);
        else toast(T.note.noDict(rest), { bad: true });
      }, e => fail(e, T.note.dictFailed)),
    };
  }
  const slash = rest.indexOf('/');
  return { target, label, open: () => void nav.openEntry(rest.slice(0, slash), rest.slice(slash + 1)) };
}

export const verseNoteTarget = (a: number) => noteTargetFor(`verse:${a}`, refLabel(a));

/** 노트가 있는지 보고 단추 글을 "노트 보기"로 바꾼다 */
export function noteButton(t: NoteTarget, title = T.note.forTarget): HTMLButtonElement {
  const b = btn({ icon: 'pen', text: T.note.write, title, key: 'N', cls: 'sm secondary', onClick: () => void showNote(t, 'push') });
  void call('note_get', { target: t.target }).then(r => {
    if (r) { setLabel(b, T.note.view); b.classList.add('has'); }
  }, () => {});
  return b;
}

export async function showNote(t: NoteTarget, mode: Mode = 'root') {
  await flushEdits();
  nav.revealPanel();
  page('note', () => void drawNote(t), mode);
}

async function drawNote(t: NoteTarget) {
  noteTarget = t;
  // 노트 화면에서 같은 노트를 고치던 중일 수 있다. 저장한 뒤의 글을 읽는다
  await flushEdits();
  let rec: NoteRec | null;
  try {
    rec = await call('note_get', { target: t.target });
  } catch (e) {
    frame({ tab: 'note', title: t.label }).append(el('p', 'notice bad', String(e)));
    return;
  }
  if (noteTarget !== t) return;
  const body = frame({
    tab: 'note', title: rec?.label ?? t.label, sub: scopeText(t.target),
    actions: [
      btn({ icon: 'arrowRight', text: T.note.openTarget, title: t.target.startsWith('verse:') ? T.note.openVerse : T.note.openItem, cls: 'sm secondary', onClick: () => void flushEdits().then(t.open) }),
      btn({ icon: 'bookmarkPlus', text: T.note.collect, title: T.note.collectSub, cls: 'sm secondary', onClick: () => void flushEdits().then(() => collectAdd({ kind: 'note', target: t.target })) }),
    ],
  });
  body.append(noteEditor(t, rec));
}

function scopeText(target: string): string {
  if (target.startsWith('strong:')) return T.note.scopeStrong(target.slice(7));
  if (target.startsWith('verse:')) return T.note.scopeVerse;
  return T.note.scopeItem;
}

/** 열려 있는 편집기들. 같은 노트가 연구 칸과 노트 화면에 함께 열릴 수 있다(한쪽에 쓰면 다른 쪽도 따라 쓴다) */
type Live = { target: string; area: HTMLTextAreaElement; typed: (text: string) => void; saved: (text: string, rec: NoteRec | null) => void };
let live: Live[] = [];
const twins = (target: string, area: HTMLTextAreaElement) => {
  live = live.filter(x => x.area.isConnected);
  return live.filter(x => x.target === target && x.area !== area);
};

/** 노트 편집기: (절 노트면) 그 절 본문, 글 칸, 저장 상태, 글에서 읽은 성구·태그 */
export function noteEditor(t: NoteTarget, rec: NoteRec | null): HTMLElement {
  const key = `note:${t.target}`;
  const box = el('div', 'note-ed');
  if (t.target.startsWith('verse:')) box.append(versePreview(Number(t.target.slice(6))));
  const area = el('textarea', 'note-text');
  area.value = rec?.body ?? '';
  // 칸이 줄바꿈을 고쳐 줄 수 있어 칸에서 읽은 글을 저장된 글로 본다
  const saved = area.value;
  area.value = unsavedText(key) ?? saved;
  area.spellcheck = false;
  area.placeholder = T.note.placeholder;
  area.setAttribute('aria-label', T.note.area(t.label));
  const status = el('div', 'note-status');
  const setStatus = (txt: string, cls = '') => {
    status.className = `note-status ${cls}`;
    status.replaceChildren(icon(cls === 'bad' ? 'alert' : cls === 'busy' ? 'refresh' : 'check'), el('span', '', txt));
  };
  /** 저장한 글 그대로일 때의 상태. r = 저장된 노트(없으면 null), gone = 방금 지웠다 */
  const settle = (r: NoteRec | null, gone = false) => {
    if (r) setStatus(T.note.saved(timeText(r.updated)), 'ok');
    else if (gone) setStatus(T.note.deleted, 'ok');
    else { status.className = 'note-status'; status.replaceChildren(el('span', 'muted', T.note.none)); }
  };
  settle(rec);
  const meta = el('div', 'note-meta');
  noteMeta(meta, rec);
  box.append(area, status, meta);

  /** 저장된 노트(없으면 null). 생기거나 없어질 때만 여백 표시를 다시 그린다 */
  let cur = rec;
  const auto = new Autosave<NoteRec | null>({
    key, what: T.note.unsaved(t.label), delay: SAVE_DELAY, saved,
    read: () => area.value,
    write: text => { setStatus(T.note.saving, 'busy'); return call('note_save', { target: t.target, label: t.label, body: text }); },
    editing: () => setStatus(T.note.editing, 'busy'),
    done: (text, r) => {
      for (const x of twins(t.target, area)) x.saved(text, r);
      const had = cur !== null;
      cur = r;
      if (area.value === text) settle(r, had);
      noteMeta(meta, r);
      emit('note', t.target, had !== (r !== null));
    },
    unchanged: text => {
      settle(cur);
      for (const x of twins(t.target, area)) x.saved(text, cur);
    },
    failed: (e, path) => setStatus(path ? T.note.rescued(String(e), path) : T.note.saveFailed(String(e)), 'bad'),
  });
  area.addEventListener('input', () => {
    for (const x of twins(t.target, area)) x.typed(area.value);
    auto.edit();
  });
  area.addEventListener('blur', () => void auto.save());
  live.push({
    target: t.target, area,
    typed: text => { area.value = text; setStatus(T.note.editing, 'busy'); },
    saved: (text, r) => {
      auto.adopt(text);
      const had = cur !== null;
      cur = r;
      if (area.value !== text) return;
      settle(r, had);
      noteMeta(meta, r);
    },
  });
  requestAnimationFrame(() => area.focus());
  return box;
}

function versePreview(a: number): HTMLElement {
  const box = el('div', 'note-verse');
  const id = firstVersion();
  if (!id) return box;
  void call('peek', { id, from: a, to: a }).then(p => {
    const t = el('p', 'note-verse-t');
    langOf(t, id);
    t.append(partsFrag(p.parts));
    const go = el('button', 'note-verse-r', refLabel(a));
    go.title = T.note.goVerse;
    go.addEventListener('click', () => nav.goAnchor(a));
    box.append(go, t);
  }, () => {});
  return box;
}

/** 노트 글에서 읽은 성구(누르면 그 절로)와 태그(누르면 그 태그의 노트 목록) */
function noteMeta(box: HTMLElement, rec: NoteRec | null) {
  box.replaceChildren();
  if (!rec) return;
  if (rec.cites.length) {
    const row = h('div', 'chips', el('span', 'chips-l', T.note.cites));
    for (const c of rec.cites) {
      const b = el('button', 'chip', c.label);
      b.title = T.note.goVerse;
      b.addEventListener('click', () => nav.goAnchor(c.from, c.to));
      row.append(b);
    }
    box.append(row);
  }
  if (rec.tags.length) {
    const row = h('div', 'chips', el('span', 'chips-l', T.note.tags));
    for (const tag of rec.tags) row.append(tagChip(tag));
    box.append(row);
  }
}

export function tagChip(tag: string, count?: number, onClick?: () => void): HTMLButtonElement {
  const b = el('button', 'chip tag');
  b.append(el('span', '', `#${tag}`));
  if (count !== undefined) b.append(el('span', 'n', String(count)));
  b.title = T.note.tagged(tag);
  b.addEventListener('click', onClick ?? (() => { nav.showView('notes'); nav.openNotesTag(tag); }));
  return b;
}
