//! OpenScriptures Hebrew Bible(OSHB) 품사 코드.
//!
//! 문서: morphhb 저장소의 parsing/HebrewMorphologyCodes.html (CC BY 4.0)
//!   맨 앞 한 글자는 언어(H 히브리어, A 아람어)이고, 그 뒤는 형태소마다 '/'로 나뉜다(HR/Ncfsa = 전치사 / 명사).
//!   형태소마다 첫 글자가 품사, 그다음 자리들이 품사마다 정해져 있다.
//!     A 형용사: 종류 성 수 상태      N 명사: 종류 성 수 상태      P 대명사: 종류 인칭 성 수
//!     R 전치사: [d 관사 포함]        S 접미: 종류 [인칭 성 수]    T 불변사: [종류]       C 접속사, D 부사
//!     V 동사: 어간 꼴 + 정형동사는 인칭 성 수 / 분사는 성 수 상태 / 부정사는 더 없다
//!   x 는 자리 채움(모르거나 없는 값)이다. 뒤쪽 자리는 비어 있을 수 있다.
//!   동사 어간은 히브리어와 아람어가 같은 글자를 다르게 쓴다(아람어 q = 페알).

use super::Expanded;
use crate::lang::{lang, pick, Lang};

/// (코드 글자, 줄임말, 풀어 쓴 말, 영어로 풀어 쓴 말)
type Tab = &'static [(char, &'static str, &'static str, &'static str)];

const STEM_HEBREW: Tab = &[
    ('q', "칼", "칼(Qal)", "Qal"),
    ('N', "닢", "닢알(Niphal)", "Niphal"),
    ('p', "피", "피엘(Piel)", "Piel"),
    ('P', "푸", "푸알(Pual)", "Pual"),
    ('h', "일", "히프일(Hiphil)", "Hiphil"),
    ('H', "알", "호프알(Hophal)", "Hophal"),
    ('t', "히", "히트파엘(Hithpael)", "Hithpael"),
    ('o', "포렐", "포렐(Polel)", "Polel"),
    ('O', "폴랄", "폴랄(Polal)", "Polal"),
    ('r', "히트포렐", "히트포렐(Hithpolel)", "Hithpolel"),
    ('m', "포엘", "포엘(Poel)", "Poel"),
    ('M', "포알", "포알(Poal)", "Poal"),
    ('k', "팔렐", "팔렐(Palel)", "Palel"),
    ('K', "풀랄", "풀랄(Pulal)", "Pulal"),
    ('Q', "칼수", "칼 수동(Qal passive)", "Qal passive"),
    ('l', "필펠", "필펠(Pilpel)", "Pilpel"),
    ('L', "폴팔", "폴팔(Polpal)", "Polpal"),
    ('f', "히트팔펠", "히트팔펠(Hithpalpel)", "Hithpalpel"),
    ('D', "니트파엘", "니트파엘(Nithpael)", "Nithpael"),
    ('j', "페알랄", "페알랄(Pealal)", "Pealal"),
    ('i', "필렐", "필렐(Pilel)", "Pilel"),
    ('u', "호트파알", "호트파알(Hothpaal)", "Hothpaal"),
    ('c', "티프일", "티프일(Tiphil)", "Tiphil"),
    ('v', "히쉬타펠", "히쉬타펠(Hishtaphel)", "Hishtaphel"),
    ('w', "니트팔렐", "니트팔렐(Nithpalel)", "Nithpalel"),
    ('y', "니트포엘", "니트포엘(Nithpoel)", "Nithpoel"),
    ('z', "히트포엘", "히트포엘(Hithpoel)", "Hithpoel"),
];
const STEM_ARAMAIC: Tab = &[
    ('q', "페알", "페알(Peal)", "Peal"),
    ('Q', "페일", "페일(Peil)", "Peil"),
    ('u', "히트페엘", "히트페엘(Hithpeel)", "Hithpeel"),
    ('p', "파엘", "파엘(Pael)", "Pael"),
    ('P', "이트파알", "이트파알(Ithpaal)", "Ithpaal"),
    ('M', "히트파알", "히트파알(Hithpaal)", "Hithpaal"),
    ('a', "아펠", "아펠(Aphel)", "Aphel"),
    ('h', "하펠", "하펠(Haphel)", "Haphel"),
    ('s', "사펠", "사펠(Saphel)", "Saphel"),
    ('e', "샤펠", "샤펠(Shaphel)", "Shaphel"),
    ('H', "호프알", "호프알(Hophal)", "Hophal"),
    ('i', "이트페엘", "이트페엘(Ithpeel)", "Ithpeel"),
    ('t', "히쉬타펠", "히쉬타펠(Hishtaphel)", "Hishtaphel"),
    ('v', "이쉬타펠", "이쉬타펠(Ishtaphel)", "Ishtaphel"),
    ('w', "히트아펠", "히트아펠(Hithaphel)", "Hithaphel"),
    ('o', "포렐", "포렐(Polel)", "Polel"),
    ('z', "이트포엘", "이트포엘(Ithpoel)", "Ithpoel"),
    ('r', "히트포렐", "히트포렐(Hithpolel)", "Hithpolel"),
    ('f', "히트팔펠", "히트팔펠(Hithpalpel)", "Hithpalpel"),
    ('b', "헤팔", "헤팔(Hephal)", "Hephal"),
    ('c', "티펠", "티펠(Tiphel)", "Tiphel"),
    ('m', "포엘", "포엘(Poel)", "Poel"),
    ('l', "팔펠", "팔펠(Palpel)", "Palpel"),
    ('L', "이트팔펠", "이트팔펠(Ithpalpel)", "Ithpalpel"),
    ('O', "이트포렐", "이트포렐(Ithpolel)", "Ithpolel"),
    ('G', "이타팔", "이타팔(Ittaphal)", "Ittaphal"),
];
/// 동사의 꼴. 분사(r, s)와 부정사(a, c)는 뒤 자리가 다르다
const CONJUGATION: Tab = &[
    ('p', "완", "완료(카탈)", "perfect (qatal)"),
    ('q', "연완", "연속 완료(웨카탈)", "sequential perfect (weqatal)"),
    ('i', "미", "미완료(이크톨)", "imperfect (yiqtol)"),
    ('w', "연미", "연속 미완료(와이이크톨)", "sequential imperfect (wayyiqtol)"),
    ('h', "청", "청유형", "cohortative"),
    ('j', "지", "지시형", "jussive"),
    ('v', "명", "명령형", "imperative"),
    ('r', "분능", "능동 분사", "active participle"),
    ('s', "분수", "수동 분사", "passive participle"),
    ('a', "부절", "부정사 절대형", "infinitive absolute"),
    ('c', "부연", "부정사 연계형", "infinitive construct"),
];
const PERSON: Tab = &[('1', "1", "1인칭", "1st person"), ('2', "2", "2인칭", "2nd person"), ('3', "3", "3인칭", "3rd person")];
const GENDER: Tab = &[('m', "남", "남성", "masculine"), ('f', "여", "여성", "feminine"), ('b', "통", "통성", "both genders"), ('c', "공", "공성", "common gender")];
const NUMBER: Tab = &[('s', "단", "단수", "singular"), ('p', "복", "복수", "plural"), ('d', "쌍", "쌍수", "dual")];
const STATE: Tab = &[('a', "절", "절대형", "absolute"), ('c', "연", "연계형", "construct"), ('d', "한", "한정형", "determined")];

const ADJECTIVE: Tab = &[('a', "형", "형용사", "adjective"), ('c', "형수기", "기수", "cardinal number"), ('g', "형지", "지파·종족 표시 형용사", "gentilic adjective"), ('o', "형수서", "서수", "ordinal number")];
const NOUN: Tab = &[('c', "명", "명사", "noun"), ('g', "명종", "인종표시명사", "gentilic noun"), ('p', "명고", "고유명사", "proper noun")];
const PRONOUN: Tab = &[
    ('d', "대지", "지시대명사", "demonstrative pronoun"),
    ('f', "대부", "부정대명사", "indefinite pronoun"),
    ('i', "대의", "의문대명사", "interrogative pronoun"),
    ('p', "대인", "인칭대명사", "personal pronoun"),
    ('r', "대관", "관계대명사", "relative pronoun"),
];
const SUFFIX: Tab = &[('d', "방", "방향 접미 he", "directional he"), ('h', "장he", "연장 접미 he", "paragogic he"), ('n', "장nun", "연장 접미 nun", "paragogic nun"), ('p', "접미", "대명 접미", "pronominal suffix")];
const PARTICLE: Tab = &[
    ('a', "긍", "긍정 불변사", "affirmation particle"),
    ('d', "관", "관사", "article"),
    ('e', "권", "권유 불변사", "exhortation particle"),
    ('i', "의", "의문 불변사", "interrogative particle"),
    ('j', "감", "감탄사", "interjection"),
    ('m', "지", "지시 불변사", "demonstrative particle"),
    ('n', "부정", "부정어", "negative"),
    ('o', "격", "목적어 표시", "object marker"),
    ('r', "계", "관계사", "relative"),
];

pub fn expand(code: &str) -> Option<Expanded> {
    let mut cs = code.chars();
    let aramaic = match cs.next()? {
        'H' => false,
        'A' => true,
        _ => return None,
    };
    let rest = cs.as_str();
    if rest.is_empty() {
        return None;
    }
    let (mut full, mut short) = (Vec::new(), Vec::new());
    for seg in rest.split('/') {
        let (s, f) = segment(seg, aramaic)?;
        short.push(s);
        full.push(f);
    }
    let mut full = full.join(" · ");
    if aramaic {
        full = format!("{}{full}", pick("아람어 · ", "Aramaic · "));
    }
    let short = match lang() {
        Lang::Ko => short.join("."),
        Lang::En => code.to_string(),
    };
    Some(Expanded { full, short })
}

/// 형태소 하나: (줄임말, 풀어 쓴 말)
fn segment(seg: &str, aramaic: bool) -> Option<(String, String)> {
    let cs: Vec<char> = seg.chars().collect();
    let (&pos, rest) = cs.split_first()?;
    let mut out = Out::default();
    // 종류 글자 하나로 품사 이름이 정해지는 것: 종류가 x 이거나 없으면 기본 이름
    let mut typed = |tab: Tab, plain: (&'static str, &'static str), rest: &[char], slots: &[Tab]| -> Option<()> {
        match rest.first() {
            None | Some('x') => out.push(plain),
            Some(&c) => out.push(find(tab, c)?),
        }
        out.slots(rest.get(1..).unwrap_or(&[]), slots)
    };
    match pos {
        'A' => typed(ADJECTIVE, w("형", "형용사", "adjective"), rest, &[GENDER, NUMBER, STATE])?,
        'N' => typed(NOUN, w("명", "명사", "noun"), rest, &[GENDER, NUMBER, STATE])?,
        'P' => typed(PRONOUN, w("대", "대명사", "pronoun"), rest, &[PERSON, GENDER, NUMBER])?,
        'S' => match rest.first() {
            Some('p') => typed(SUFFIX, w("접미", "접미", "suffix"), rest, &[PERSON, GENDER, NUMBER])?,
            _ => typed(SUFFIX, w("접미", "접미", "suffix"), rest, &[])?,
        },
        'T' => typed(PARTICLE, w("불", "불변사", "particle"), rest, &[])?,
        'R' => match rest {
            [] => out.push(w("전", "전치사", "preposition")),
            ['d'] => out.push(w("전관", "전치사(관사 포함)", "preposition with article")),
            _ => return None,
        },
        'C' if rest.is_empty() => out.push(w("접", "접속사", "conjunction")),
        'D' if rest.is_empty() => out.push(w("부", "부사", "adverb")),
        'V' => {
            out.push(w("동", "동사", "verb"));
            let (&stem, rest) = rest.split_first()?;
            out.push(find(if aramaic { STEM_ARAMAIC } else { STEM_HEBREW }, stem)?);
            let (&form, rest) = rest.split_first()?;
            out.push(find(CONJUGATION, form)?);
            let slots: &[Tab] = match form {
                'r' | 's' => &[GENDER, NUMBER, STATE],
                'a' | 'c' => &[],
                _ => &[PERSON, GENDER, NUMBER],
            };
            out.slots(rest, slots)?;
        }
        _ => return None,
    }
    Some((out.short.concat(), out.full.join(" ")))
}

fn find(tab: Tab, c: char) -> Option<(&'static str, &'static str)> {
    tab.iter().find(|t| t.0 == c).map(|t| (t.1, pick(t.2, t.3)))
}

/// 표 밖의 이름 하나: (줄임말, 지금 언어로 풀어 쓴 말)
fn w(short: &'static str, ko: &'static str, en: &'static str) -> (&'static str, &'static str) {
    (short, pick(ko, en))
}

#[derive(Default)]
struct Out {
    short: Vec<&'static str>,
    full: Vec<&'static str>,
}

impl Out {
    fn push(&mut self, (s, f): (&'static str, &'static str)) {
        self.short.push(s);
        self.full.push(f);
    }
    /// 자리마다 한 글자씩. x 는 건너뛴다. 자리보다 글자가 많으면 None
    fn slots(&mut self, rest: &[char], slots: &[Tab]) -> Option<()> {
        if rest.len() > slots.len() {
            return None;
        }
        for (&c, tab) in rest.iter().zip(slots) {
            if c != 'x' {
                self.push(find(tab, c)?);
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(code: &str) -> String {
        expand(code).map(|e| e.full).unwrap_or_else(|| "(없음)".into())
    }
    fn s(code: &str) -> String {
        expand(code).map(|e| e.short).unwrap_or_else(|| "(없음)".into())
    }

    #[test]
    fn 문서의_예() {
        assert_eq!(f("HR/Ncfsa"), "전치사 · 명사 여성 단수 절대형");
        assert_eq!(f("HVqp3ms"), "동사 칼(Qal) 완료(카탈) 3인칭 남성 단수");
        assert_eq!(f("HNcmpa"), "명사 남성 복수 절대형");
        assert_eq!(f("HTo"), "목적어 표시");
        assert_eq!(f("HTd/Ncmpa"), "관사 · 명사 남성 복수 절대형");
        assert_eq!(f("HC/To"), "접속사 · 목적어 표시");
        assert_eq!(f("HRd/Ncbsa"), "전치사(관사 포함) · 명사 통성 단수 절대형");
        assert_eq!(s("HR/Ncfsa"), "전.명여단절");
        assert_eq!(s("HC/Vqw3ms"), "접.동칼연미3남단");
    }

    #[test]
    fn 자리마다_다른_꼴() {
        // 분사: 인칭 없이 성 수 상태
        assert_eq!(f("HVqrmsa"), "동사 칼(Qal) 능동 분사 남성 단수 절대형");
        // 부정사 + 대명 접미
        assert_eq!(f("HVqc/Sp3ms"), "동사 칼(Qal) 부정사 연계형 · 대명 접미 3인칭 남성 단수");
        // x 자리 채움
        assert_eq!(f("HPdxms"), "지시대명사 남성 단수");
        assert_eq!(f("HNxxxa"), "명사 절대형");
        assert_eq!(f("HNp"), "고유명사");
        assert_eq!(f("HSd"), "방향 접미 he");
        assert_eq!(f("HT"), "불변사");
        // 아람어 어간: 같은 q 가 페알
        assert_eq!(f("AVqp3ms"), "아람어 · 동사 페알(Peal) 완료(카탈) 3인칭 남성 단수");
        assert_eq!(f("ANcmsd"), "아람어 · 명사 남성 단수 한정형");
    }

    #[test]
    fn 표에_없으면_풀지_않는다() {
        assert_eq!(f(""), "(없음)");
        assert_eq!(f("H"), "(없음)");
        assert_eq!(f("XNcmsa"), "(없음)");
        assert_eq!(f("HNcmsaa"), "(없음)");
        assert_eq!(f("HVZp3ms"), "(없음)");
        assert_eq!(f("HVqc3ms"), "(없음)");
        assert_eq!(f("HCx"), "(없음)");
        assert_eq!(f("HRx"), "(없음)");
    }
}
