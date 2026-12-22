// 자료 넣기 대화상자: 폴더를 창에 끌어다 놓거나 경로를 붙여 넣는다 → 검증 리포트 → 오류가 없으면 넣기.
// 경고가 있으면 "확인했어요", 같은 ID 의 자료가 있으면 "바꾸기"를 골라야 넣을 수 있다.

import { call, type ImportCheck } from '../api';
import { el, h, btn, field } from '../ui/dom';
import { icon } from '../ui/icons';
import { dialog, toast } from '../ui/overlay';
import { dropImages } from '../render';
import { setLibrary } from '../state';
import { T, kindName } from '../i18n';

/** 리포트의 한 묶음(오류, 경고, 정보) */
function reportList(title: string, lines: string[], cls: string): HTMLElement {
  const sec = el('section', `rep ${cls}`);
  sec.append(h('h3', '', icon(cls ? 'alert' : 'info'), T.library.count(title, lines.filter(l => !l.startsWith(' ')).length)));
  const ul = el('ul');
  // 예시 줄(들여 쓴 줄)은 앞 항목 아래에 한 줄로 이어 붙인다
  let ex: string[] = [];
  const flush = () => { if (ex.length) ul.append(el('li', 'ex', ex.join(', '))); ex = []; };
  for (const l of lines) {
    if (l.startsWith(' ')) { ex.push(l.trim()); continue; }
    flush();
    ul.append(el('li', '', l.trim()));
  }
  flush();
  sec.append(ul);
  return sec;
}

/** 검증 결과와, 넣기 전에 골라야 하는 칸(경고 확인, 바꾸기). 필요 없는 칸은 null */
function reportView(r: ImportCheck, update: () => void): { parts: HTMLElement[]; confirm: HTMLInputElement | null; replace: HTMLInputElement | null } {
  const parts: HTMLElement[] = [];
  if (r.id) parts.push(h('div', 'import-what', el('b', '', r.title), el('span', 'pill plain', r.kind ? kindName(r.kind) : ''), el('span', 'muted', r.id.toUpperCase())));
  if (r.errors.length) parts.push(reportList(T.library.errors, r.errors, 'bad'));
  if (r.warnings.length) parts.push(reportList(T.library.warnings, r.warnings, 'warn'));
  if (r.notes.length) parts.push(reportList(T.library.notes, r.notes, ''));
  if (r.errors.length) {
    parts.push(el('p', 'notice bad', T.library.hasErrors));
    return { parts, confirm: null, replace: null };
  }
  const tick = (text: string) => {
    const cb = el('input');
    cb.type = 'checkbox';
    cb.addEventListener('change', update);
    parts.push(h('label', 'tick', cb, el('span', '', text)));
    return cb;
  };
  const confirm = r.warnings.length ? tick(T.library.confirm) : null;
  const replace = r.exists ? tick(T.library.replace(r.exists)) : r.unopened ? tick(T.library.replaceUnopened(r.unopened)) : null;
  return { parts, confirm, replace };
}

let importing = false;
let pending: ((dir: string) => void) | null = null;

/** 자료 넣기 창. dir 를 주면 바로 검증한다(폴더를 끌어다 놓았을 때) */
export function openImport(dir?: string) {
  if (pending) { if (dir !== undefined) pending(dir); return; }
  const box = el('div', 'import');
  const drop = h('div', 'drop', icon('upload'), el('b', '', T.library.drop), el('span', '', T.library.dropSub));
  const f = field(T.library.path, 'folderOpen');
  const check = btn({ text: T.library.check, cls: 'secondary' });
  const report = el('div', 'import-report');
  report.setAttribute('aria-live', 'polite');
  const run = btn({ icon: 'upload', text: T.library.run, cls: 'primary', disabled: true });
  box.append(drop, h('div', 'import-path', f.box, check), report);
  let checked: { r: ImportCheck; confirm: HTMLInputElement | null; replace: HTMLInputElement | null } | null = null;
  const update = () => {
    const c = checked;
    run.disabled = importing || !c || c.r.errors.length > 0 || (c.confirm !== null && !c.confirm.checked) || (c.replace !== null && !c.replace.checked);
  };
  const doCheck = async () => {
    const dir2 = f.input.value.trim();
    checked = null;
    update();
    if (!dir2) { report.replaceChildren(el('p', 'notice bad', T.library.noPath)); return; }
    report.replaceChildren(h('p', 'notice busy', icon('refresh'), el('span', '', T.library.checking)));
    let r: ImportCheck;
    try { r = await call('import_check', { dir: dir2 }); } catch (e) { report.replaceChildren(el('p', 'notice bad', String(e))); return; }
    if (f.input.value.trim() !== dir2) return;
    f.input.value = r.dir;
    const { parts, confirm, replace } = reportView(r, update);
    report.replaceChildren(...parts);
    checked = { r, confirm, replace };
    update();
  };
  check.addEventListener('click', () => void doCheck());
  f.input.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); void doCheck(); } });
  f.input.addEventListener('input', () => { checked = null; update(); });
  const d = dialog(T.library.title, box, {
    cls: 'dlg-import',
    actions: [btn({ text: T.library.close, cls: 'ghost', onClick: () => d.close() }), run],
    onClose: () => { pending = null; },
    // 넣는 중에는 닫지 않는다(진행과 실패 알림이 이 상자에 나온다)
    canClose: () => !importing,
  });
  run.addEventListener('click', async () => {
    const c = checked;
    if (!c) return;
    importing = true;
    update();
    const status = h('p', 'notice busy', icon('refresh'), el('span', '', T.library.adding(c.r.title)));
    report.append(status);
    try {
      const lib = await call('import_run', { dir: c.r.dir, confirm: c.confirm?.checked ?? false, replace: c.replace?.checked ?? false });
      importing = false;
      dropImages();
      d.close();
      setLibrary(lib);
      toast(T.library.added(c.r.title));
    } catch (e) {
      status.replaceWith(el('p', 'notice bad', T.library.failed(String(e))));
      importing = false;
      update();
    }
  });
  pending = (dir2: string) => { if (importing) return; f.input.value = dir2; void doCheck(); };
  if (dir !== undefined) pending(dir);
  else requestAnimationFrame(() => f.input.focus());
}

export const isImporting = () => importing;
