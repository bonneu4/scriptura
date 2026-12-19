// 화면 설정: 밝기, 글자 크기, 본문 글꼴, 본문 폭, 본문 모양, 대조 방식. 바꾸면 바로 적용하고 저장한다.
// 고를 수 있는 값과 이름(아이콘)은 여기 표에만 둔다. 설정 보기, 보기 판, 역본 고르기, 팔레트가 이 표를 쓴다.

import { getCurrentWindow } from '@tauri-apps/api/window';
import type { IconName } from './ui/icons';
import { T } from './i18n';

export type Theme = 'auto' | 'light' | 'sepia' | 'dark';
export type ReadFont = 'sans' | 'serif';
export type Measure = 'narrow' | 'normal' | 'wide';
export type Layout = 'lines' | 'flow';
export type Parallel = 'rows' | 'cols';

export const THEMES: { value: Theme; label: string; icon: IconName }[] = [
  { value: 'auto', label: T.prefs.auto, icon: 'monitor' }, { value: 'light', label: T.prefs.light, icon: 'sun' },
  { value: 'sepia', label: T.prefs.sepia, icon: 'scrollText' }, { value: 'dark', label: T.prefs.dark, icon: 'moon' },
];
export const FONTS: { value: ReadFont; label: string }[] = [{ value: 'sans', label: T.prefs.sans }, { value: 'serif', label: T.prefs.serif }];
export const MEASURES: { value: Measure; label: string; width: string }[] = [
  { value: 'narrow', label: T.prefs.narrow, width: '30em' }, { value: 'normal', label: T.prefs.normal, width: '36em' }, { value: 'wide', label: T.prefs.wide, width: '46em' },
];
export const LAYOUTS: { value: Layout; label: string }[] = [{ value: 'lines', label: T.prefs.lines }, { value: 'flow', label: T.prefs.flow }];
export const PARALLELS: { value: Parallel; label: string }[] = [{ value: 'rows', label: T.prefs.rows }, { value: 'cols', label: T.prefs.cols }];
export const SCALES = [0.875, 0.9375, 1, 1.0625, 1.125, 1.25, 1.375, 1.5];
export const DEFAULT_SCALE = 2;

/** 무엇이 바뀌었나. 본문을 다시 그려야 하는 것은 layout 과 parallel 뿐(나머지는 CSS 변수로 바뀐다) */
export type PrefKind = 'theme' | 'scale' | 'font' | 'measure' | 'layout' | 'parallel';

const root = document.documentElement;
const listeners: ((k: PrefKind) => void)[] = [];
export const onPrefs = (f: (k: PrefKind) => void) => listeners.push(f);
const changed = (k: PrefKind) => listeners.forEach(f => f(k));

export const prefs = {
  get theme(): Theme { return (localStorage.getItem('theme') as Theme) || 'auto'; },
  get scale(): number { const i = Number(localStorage.getItem('scale') ?? DEFAULT_SCALE); return Number.isInteger(i) ? Math.max(0, Math.min(SCALES.length - 1, i)) : DEFAULT_SCALE; },
  get readFont(): ReadFont { return localStorage.getItem('readFont') === 'serif' ? 'serif' : 'sans'; },
  get measure(): Measure { const m = localStorage.getItem('measure'); return m === 'narrow' || m === 'wide' ? m : 'normal'; },
  get layout(): Layout { return localStorage.getItem('layout') === 'flow' ? 'flow' : 'lines'; },
  get parallel(): Parallel { return localStorage.getItem('parallel') === 'cols' ? 'cols' : 'rows'; },
};

const dark = window.matchMedia('(prefers-color-scheme: dark)');

/** 지금 화면에 쓰는 밝기(자동이면 시스템을 따른다) */
export const effectiveTheme = (): Exclude<Theme, 'auto'> => {
  const t = prefs.theme;
  return t === 'auto' ? (dark.matches ? 'dark' : 'light') : t;
};

function paintTheme() {
  const t = effectiveTheme();
  root.dataset.theme = t;
  // 창 제목줄도 밝기에 맞춘다(양피지는 밝게)
  void getCurrentWindow().setTheme(t === 'dark' ? 'dark' : 'light').catch(() => {});
}

export function setTheme(t: Theme) {
  localStorage.setItem('theme', t);
  paintTheme();
  changed('theme');
}

export function setScale(i: number) {
  const idx = Math.max(0, Math.min(SCALES.length - 1, i));
  localStorage.setItem('scale', String(idx));
  root.style.setProperty('--scale', String(SCALES[idx]));
  changed('scale');
}
export const scalePercent = () => `${Math.round((SCALES[prefs.scale] ?? 1) * 100)}%`;

export function setReadFont(f: ReadFont) {
  localStorage.setItem('readFont', f);
  root.dataset.readFont = f;
  changed('font');
}

const measureWidth = (m: Measure) => MEASURES.find(x => x.value === m)!.width;

export function setMeasure(m: Measure) {
  localStorage.setItem('measure', m);
  root.style.setProperty('--measure', measureWidth(m));
  changed('measure');
}

export function setLayout(l: Layout) { localStorage.setItem('layout', l); changed('layout'); }
export function setParallel(p: Parallel) { localStorage.setItem('parallel', p); changed('parallel'); }

export function applyPrefs() {
  paintTheme();
  dark.addEventListener('change', () => { if (prefs.theme === 'auto') { paintTheme(); changed('theme'); } });
  root.style.setProperty('--scale', String(SCALES[prefs.scale]));
  root.dataset.readFont = prefs.readFont;
  root.style.setProperty('--measure', measureWidth(prefs.measure));
}
