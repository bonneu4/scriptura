// 성경 보기의 본문 머리: 지금 위치와 역본 단추, 검색 결과 사이 이동(앞·다음 결과).

import type { Hit } from '../../api';
import { emit } from '../../events';
import { T, num } from '../../i18n';
import { nav } from '../../nav';
import { S, bibles, bookOf, chapterName, shownIds, split, titleOf } from '../../state';
import { btn, h, setLabel } from '../../ui/dom';
import { icon } from '../../ui/icons';
import { B } from './state';

/** 위치나 역본이 바뀐 뒤 머리를 다시 그리고, 위 막대에 알린다 */
export function updateBar() {
  const ui = B.ui;
  setLabel(ui.passage, bookOf(S.place.book) ? chapterName(S.place.book, S.place.chapter) : '');
  const ids = shownIds();
  ui.vers.disabled = bibles().length === 0;
  setLabel(ui.vers, ids.length ? ids.map(titleOf).join(' · ') : T.bible.noVersion);
  emit('place');
  renderHitNav();
}

// ── 검색 결과 사이 이동 ─────────────────────────

let hitNav: { query: string; hits: Hit[]; index: number } | null = null;

export function setHitNav(query: string, hits: Hit[], index: number) {
  // 같은 결과 안에서 옮겨 다니는 것은 이동 기록에 쌓지 않는다(뒤로 = 검색하기 전에 보던 곳)
  const same = hitNav?.hits === hits;
  hitNav = { query, hits, index };
  goHit(index, !same);
}

function goHit(i: number, record = false) {
  if (!hitNav) return;
  hitNav.index = Math.max(0, Math.min(hitNav.hits.length - 1, i));
  const hit = hitNav.hits[hitNav.index];
  if (!hit) return;
  const a = split(hit.anchor);
  emit('hit', hitNav.hits, hitNav.index);
  nav.go({ book: a.book, chapter: a.chapter, from: a.verse, to: a.verse, hl: hitNav.query }, record);
}

function renderHitNav() {
  const ui = B.ui;
  ui.hits.hidden = !hitNav;
  if (!hitNav) return;
  const n = hitNav;
  const back = h('button', 'hit-l', icon('textSearch'), h('span', 'hit-q', `'${n.query}' `), h('b', '', num(n.index + 1)), h('span', 'muted', ` / ${num(n.hits.length)}`));
  back.title = T.bible.backToList;
  back.addEventListener('click', () => nav.setList(true, true));
  ui.hits.replaceChildren(
    btn({ icon: 'chevronLeft', title: T.bible.prevHit, cls: 'ghost sm', disabled: n.index === 0, onClick: () => goHit(n.index - 1) }),
    back,
    btn({ icon: 'chevronRight', title: T.bible.nextHit, cls: 'ghost sm', disabled: n.index >= n.hits.length - 1, onClick: () => goHit(n.index + 1) }),
    btn({ icon: 'x', title: T.bible.endHits, cls: 'ghost sm', onClick: () => { hitNav = null; renderHitNav(); } }),
  );
}
