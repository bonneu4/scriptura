// 단추 정렬: 글자가 단추의 위아래 가운데에 있는지 화면을 찍어 잰다. 글자 크기 100%, 배율 1.
// 글꼴 기준선과 반 픽셀 자리 때문에 1~2px 은 어긋날 수 있다. 3px 이면 눈에 띄므로 실패다.

import { open } from './app.mjs';
import { ok } from './report.mjs';

const LIMIT = 3;
/** 높이를 정한 단추들. 빈 화면의 단추는 창 높이에 따라 반 픽셀 자리가 달라져 뺀다 */
const BUTTONS = '.btn, .seg button, .chip, .menu-i, .bk, .chs button, .more-btn';

/** 재는 동안: 단추는 흰 바탕에 검은 글자만 남긴다 */
const PLAIN = `* { transition: none !important; animation: none !important; }
button, button * { color: #000 !important; background: #fff !important; border-color: transparent !important; box-shadow: none !important; opacity: 1 !important; text-shadow: none !important; outline: 0 !important; }
button svg { visibility: hidden !important; } button::before, button::after { display: none !important; }`;

/** 가려지지 않은 단추마다 상자의 위아래(화면 픽셀)와 재어 볼 글자의 왼쪽·오른쪽 */
const boxes = `(async () => {
  document.head.append(Object.assign(document.createElement('style'), { id: 'align', textContent: ${JSON.stringify(PLAIN)} }));
  await document.fonts.ready;
  await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
  const out = [];
  for (const b of document.querySelectorAll(${JSON.stringify(BUTTONS)})) {
    if (b.closest('.empty, .welcome')) continue;
    const r = b.getBoundingClientRect();
    if (!r.width || r.top < 0 || r.bottom > innerHeight) continue;
    if (![r.top + 2, r.bottom - 2].every(y => b.contains(document.elementFromPoint(r.left + r.width / 2, y)))) continue;
    const texts = [];
    const walk = document.createTreeWalker(b, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; n = walk.nextNode()) if (n.textContent.trim()) texts.push(n);
    const node = texts.find(n => /[가-힣]/.test(n.textContent)) ?? texts[0];
    if (!node) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    const [t, more] = range.getClientRects();
    if (!t || more) continue;
    out.push({ text: b.textContent.trim().slice(0, 20), top: Math.floor(r.top + .5), bottom: Math.floor(r.bottom + .5), left: Math.floor(Math.max(t.left, r.left)), right: Math.ceil(Math.min(t.right, r.right)) });
  }
  return out;
})()`;

/** 사진에서 글자의 위아래 여백을 재고 재던 모양을 거둔다 */
const gaps = (png, list) => `(async () => {
  document.getElementById('align').remove();
  const img = new Image();
  img.src = 'data:image/png;base64,${png}';
  await img.decode();
  const c = new OffscreenCanvas(img.width, img.height).getContext('2d', { willReadFrequently: true });
  c.drawImage(img, 0, 0);
  return ${JSON.stringify(list)}.flatMap(b => {
    const w = b.right - b.left, h = b.bottom - b.top;
    const { data } = c.getImageData(b.left, b.top, w, h);
    const rows = [];
    for (let y = 1; y < h - 1; y++) for (let x = 0; x < w; x++) if (data[(y * w + x) * 4 + 1] < 150) { rows.push(y); break; }
    return rows.length ? [{ text: b.text, above: rows[0], below: h - 1 - rows.at(-1) }] : [];
  });
})()`;

export async function run() {
  const app = await open('align');
  const { innerWidth: width, innerHeight: height } = await app.js(`({ innerWidth, innerHeight })`);
  await app.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });

  const check = async (where, least = 1) => {
    const list = await app.js(boxes);
    const shot = await app.send('Page.captureScreenshot', { format: 'png', optimizeForSpeed: true });
    const found = await app.js(gaps(shot.result.data, list));
    const bad = found.filter(g => Math.abs(g.below - g.above) >= LIMIT).map(g => `${g.text} ${g.above}/${g.below}`);
    ok(found.length >= least && !bad.length, `${where}: 단추 ${found.length}개의 글자가 가운데 ${bad.join(', ')}`);
  };
  /** 연 것(팝오버, 메뉴, 대화상자)을 닫는다 */
  const shut = async () => {
    await app.js(`document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true, cancelable: true })); document.querySelector('dialog[open]')?.close()`);
    await app.until(`!document.querySelector('.popover, dialog[open]')`);
  };

  await app.click('.v[data-v="1"] .vn');
  await app.until(`!!document.querySelector('#panel .card')`);
  await check('성경과 연구 칸', 10);
  await app.click('.btn.passage');
  await app.until(`!!document.querySelector('.chs button')`);
  await check('책·장 고르기', 60);
  await shut();
  await app.click('#topbar .tb.dd');
  await app.until(`!!document.querySelector('.menu-i')`);
  await check('메뉴');
  await shut();

  await app.view('collect');
  await check('모음');
  await app.view('shelf');
  await app.until(`!!document.querySelector('#view-shelf .cover')`);
  await check('서재', 2);
  await app.view('settings');
  await check('설정', 5);
  await app.press('#view-settings', '백업 되살리기…');
  await app.until(`!!document.querySelector('dialog[open] .dlg-foot .btn')`);
  await check('대화상자', 2);
  await app.close();
}
