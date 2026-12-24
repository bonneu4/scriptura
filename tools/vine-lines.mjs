// 성경 칸 덩굴 테두리에서 모서리 그림 넷 사이를 잇는 두 줄을 그린다.
//   node tools/vine-lines.mjs        src/assets/orn/line-*.png 을 다시 만든다(늘 같은 결과)
// 모서리 그림(vine-*.png)의 덩굴 없는 구간에서 줄의 굵기와 흔들림을 재고, 그 성질로 긴 줄을 새로 그린다.
// 토막을 되풀이하면 무늬가 생기므로 복사하지 않는다. 놓는 자리는 src/styles/bible.css 의 .vl-* 와 맞춘다.
import { readFileSync, writeFileSync } from 'node:fs';
import { deflateSync, inflateSync, crc32 } from 'node:zlib';

const ORN = new URL('../src/assets/orn/', import.meta.url);

// ── PNG ──
function readAlpha(name) {
  const b = readFileSync(new URL(name, ORN));
  let w = 0, h = 0;
  const idat = [];
  for (let p = 8; p < b.length;) {
    const n = b.readUInt32BE(p), type = b.toString('latin1', p + 4, p + 8), d = b.subarray(p + 8, p + 8 + n);
    if (type === 'IHDR') {
      w = d.readUInt32BE(0); h = d.readUInt32BE(4);
      if (d[8] !== 8 || d[9] !== 6 || d[12] !== 0) throw new Error(`${name}: 8비트 RGBA(인터레이스 없음)만 읽는다`);
    }
    if (type === 'IDAT') idat.push(d);
    p += n + 12;
  }
  const raw = inflateSync(Buffer.concat(idat)), s = w * 4, o = Buffer.alloc(s * h);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (s + 1)];
    for (let x = 0; x < s; x++) {
      const a = x > 3 ? o[y * s + x - 4] : 0, u = y ? o[(y - 1) * s + x] : 0, c = x > 3 && y ? o[(y - 1) * s + x - 4] : 0;
      const e = a + u - c, pa = Math.abs(e - a), pb = Math.abs(e - u), pc = Math.abs(e - c);
      const add = [0, a, u, (a + u) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? u : c][f];
      o[y * s + x] = raw[y * (s + 1) + 1 + x] + add;
    }
  }
  return { w, h, at: (x, y) => o[(y * w + x) * 4 + 3] / 255 };
}

function writeAlpha(name, w, h, at) {
  const raw = Buffer.alloc((w * 2 + 1) * h); // 회색 + 알파
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) raw[y * (w * 2 + 1) + 2 + x * 2] = Math.round(at(x, y) * 255);
  const chunk = (type, d) => {
    const body = Buffer.concat([Buffer.from(type, 'latin1'), d]), out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(d.length, 0); body.copy(out, 4); out.writeUInt32BE(crc32(body), body.length + 4);
    return out;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(w, 0); head.writeUInt32BE(h, 4); head[8] = 8; head[9] = 4;
  const png = Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
  writeFileSync(new URL(name, ORN), png);
  console.log(`${name} ${w}×${h} ${(png.length / 1024).toFixed(0)}KB`);
}

// ── 재기 ──
const img = Object.fromEntries(['tl', 'tr', 'bl', 'br'].map(k => [k, readAlpha(`vine-${k}.png`)]));
// i 째 자리를 가로지른 단면에서 near 둘레의 줄 하나: 가운데와 굵기
function slice(k, dir, i, near, reach = 3) {
  let m = 0, c = 0;
  for (let j = Math.floor(near - reach); j <= Math.ceil(near + reach); j++) {
    const v = dir === 'h' ? img[k].at(i, j) : img[k].at(j, i);
    m += v; c += v * (j + .5);
  }
  return { c: c / m, w: m };
}
const mean = a => a.reduce((s, v) => s + v, 0) / a.length;
const sd = a => { const m = mean(a); return Math.sqrt(mean(a.map(v => (v - m) ** 2))); };
// 구간 [from, to] 의 평균과, 이웃끼리의 닮음(흔들림이 얼마나 천천히 변하는지)
function stat(k, dir, from, to, near) {
  const s = [];
  for (let i = from; i <= to; i++) s.push(slice(k, dir, i, near));
  const lag = (a, n) => { const m = mean(a); return mean(a.slice(n).map((v, i) => (v - m) * (a[i] - m))) / (sd(a) ** 2 || 1); };
  const c = s.map(v => v.c), w = s.map(v => v.w);
  return { c: mean(c), w: mean(w), sc: sd(c), sw: sd(w), lc: lag(c, 4), lw: lag(w, 4) };
}
const CLEAN = [
  ['tl', 'h', 401, 441, 71.5, 80], ['tr', 'h', 0, 32, 71.5, 80], ['tr', 'v', 426, 458, 364.8, 376.2],
  ['bl', 'v', 288, 314, 85.8, 98.4], ['br', 'v', 0, 37, 365.6, 377.2], ['br', 'v', 140, 181, 365.6, 377.2],
];
const stats = CLEAN.flatMap(([k, d, a, b, ...n]) => n.map(v => ({ k, d, ...stat(k, d, a, b, v) })));
if (process.argv.includes('--stats')) {
  console.table(stats.map(s => Object.fromEntries(Object.entries(s).map(([k, v]) => [k, typeof v === 'number' ? +v.toFixed(2) : v]))));
}
const WIDTH = mean(stats.map(s => s.w)), WIDTH_SD = mean(stats.map(s => s.sw)), DRIFT_SD = mean(stats.map(s => s.sc));

// ── 그리기 ──
function random(seed) { // mulberry32
  return () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
const ease = t => { t = Math.min(1, Math.max(0, t)); return t * t * (3 - 2 * t); };
const clamp = (v, r) => Math.max(-r, Math.min(r, v));
// 마디 사이가 고르지 않은 부드러운 흔들림, 표준편차 1
function wobble(rnd, n, step) {
  const a = new Float64Array(n);
  let x = 0, from = rnd() * 2 - 1;
  while (x < n) {
    const len = step * (.5 + rnd()), to = rnd() * 2 - 1;
    for (let i = Math.ceil(x); i < Math.min(n, x + len); i++) a[i] = from + (to - from) * ease((i - x) / len);
    x += len; from = to;
  }
  const d = sd([...a]), m = mean([...a]);
  return a.map(v => (v - m) / d);
}
// 줄 하나: 잘린 면(near)의 자리와 굵기에서 나와 맞은쪽 그림의 자리(far) 둘레로 흔들린다.
// 원본처럼 짧은 마디마다 굵기가 변하고 조금씩 오르내린다. 가장 가는 데도 끊겨 보이지 않게 한다.
function stroke(rnd, n, near, far) {
  const slow = wobble(rnd, n, 90), mid = wobble(rnd, n, 20), fine = wobble(rnd, n, 7);
  const wide = wobble(rnd, n, 15), grain = wobble(rnd, n, 5);
  return i => {
    const t = ease((i + 1) / 24);
    const c = far + clamp(DRIFT_SD * (.8 * slow[i] + 1.15 * mid[i] + .6 * fine[i]), .5);
    const w = Math.max(1.15, WIDTH + WIDTH_SD * (.95 * wide[i] + .65 * grain[i]));
    return { c: near.c + (c - near.c) * t, w: near.w + (w - near.w) * t };
  };
}
// 원본은 먹이 또렷하다: 걸친 픽셀의 진하기를 조금 세운다
const ink = v => Math.max(0, Math.min(1, (v - .5) * 1.5 + .5));
// 그림의 폭(cross)과 줄의 자리는 이어지는 모서리 그림과 같다: 화면에서 픽셀에 똑같이 맞춰져야 꺾이지 않는다
function strip(name, seed, n, cross, vertical, lines) {
  const rnd = random(seed), px = new Float64Array(n * cross);
  for (const [near, far] of lines) {
    const at = stroke(rnd, n, near, far);
    for (let i = 0; i < n; i++) {
      const { c, w } = at(i);
      for (let j = Math.floor(c - 4); j < c + 4; j++) {
        const cover = Math.max(0, Math.min(1, Math.min(c + w / 2, j + 1) - Math.max(c - w / 2, j)));
        px[i * cross + j] = Math.max(px[i * cross + j], ink(cover));
      }
    }
  }
  if (vertical) writeAlpha(name, cross, n, (x, y) => px[y * cross + x]);
  else writeAlpha(name, n, cross, (x, y) => px[x * cross + y]);
}
// 잘린 면에서 from~to 자리의 평균. shift 는 맞은쪽 그림의 좌표를 이쪽 그림의 좌표로 옮기는 값
function end(k, dir, from, to, near, shift = 0) {
  const s = stat(k, dir, from, to, near);
  return { c: s.c + shift, w: s.w };
}

// 4K 창의 빈 구간까지 되풀이하지 않는 길이
const LONG = 6400, TALL = 2400;
const { tl, tr, bl, br } = img;
const pair = (near, far, f) => near.map((v, i) => f(v, far[i]));
strip('line-t.png', 11, LONG, 442, false, pair([71.5, 79.5], [71.5, 79.5], (a, b) =>
  [end('tl', 'h', tl.w - 4, tl.w - 1, a), end('tr', 'h', 0, 12, b).c]));
strip('line-b.png', 23, LONG, 443, false, pair([58, 48], [58, 48], (a, b) =>
  [end('bl', 'h', bl.w - 2, bl.w - 1, bl.h - a, 443 - bl.h), end('br', 'h', 0, 2, br.h - b, 443 - br.h).c]));
strip('line-l.png', 41, TALL, tl.w, true, pair([85.5, 98], [85.5, 98], (a, b) =>
  [end('tl', 'v', tl.h - 4, tl.h - 1, a), end('bl', 'v', 0, 6, b).c]));
strip('line-r.png', 37, TALL, tr.w, true, pair([365, 376.5], [366, 377.5], (a, b) =>
  [end('tr', 'v', tr.h - 4, tr.h - 1, a), end('br', 'v', 0, 12, b, tr.w - br.w).c]));
