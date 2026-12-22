// 조사 고르기: 앞말의 끝소리(받침)로 을/를, 이/가, 은/는, 과/와, 으로/로를 고른다.
// 한글은 글자의 받침으로, 숫자는 읽는 소리로("3:15" → 오 → 받침 없음, "10" → 십 → 받침 있음) 정한다.
// 끝의 따옴표·괄호는 건너뛰고 본다. 한글·숫자가 아니면(영문 등) 받침 없는 것으로 본다.

type Pair = '을/를' | '이/가' | '은/는' | '과/와' | '으로/로';

type Final = 'none' | 'rieul' | 'other';

/** 숫자 0~9를 읽은 소리의 받침(영 일 이 삼 사 오 육 칠 팔 구) */
const DIGIT: Record<string, Final> = { 0: 'other', 1: 'rieul', 2: 'none', 3: 'other', 4: 'none', 5: 'none', 6: 'other', 7: 'rieul', 8: 'rieul', 9: 'none' };

function finalOf(word: string): Final {
  const s = word.replace(/[\s'"’”」』)\]}>.,…]+$/u, '');
  const last = s.at(-1);
  if (!last) return 'none';
  const code = last.charCodeAt(0);
  if (code >= 0xac00 && code <= 0xd7a3) {
    const jong = (code - 0xac00) % 28;
    return jong === 0 ? 'none' : jong === 8 ? 'rieul' : 'other';
  }
  // 끝이 0이면 영이나 십·백·천·만…: 모두 ㄹ 아닌 받침
  return DIGIT[last] ?? 'none';
}

/** 앞말에 맞는 조사 하나. josa('요 3:15', '을/를') → '를' */
export function josa(word: string, pair: Pair): string {
  const [withFinal = '', without = ''] = pair.split('/');
  const f = finalOf(word);
  if (f === 'none' || (pair === '으로/로' && f === 'rieul')) return without;
  return withFinal;
}

export const withJosa = (word: string, pair: Pair) => word + josa(word, pair);
