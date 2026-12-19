// 시험 결과를 모은다.

const failed = [];

export function ok(cond, what) {
  console.log(`${cond ? '통과' : '실패'}  ${what}`);
  if (!cond) failed.push(what);
}

/** 빠르기(밀리초). 기준을 넘으면 실패 */
export function speed(what, ms, limit) {
  const over = ms > limit;
  console.log(`${over ? '넘음' : '    '}  ${what.padEnd(16)} ${String(Math.round(ms)).padStart(6)}ms (기준 ${limit})`);
  if (over) failed.push(`빠르기: ${what}`);
}

/** 끝 코드 */
export function finish() {
  console.log(failed.length ? `\n실패 ${failed.length}건: ${failed.join(', ')}` : '\n모두 통과');
  return failed.length ? 1 : 0;
}
