//! Maurice A. Robinson 의 헬라어 품사 코드(퍼블릭 도메인).
//!
//! 문서: byztxt/robinson-documentation 의 PARSING.COD(동사)와 DECLINE.COD(그 밖의 낱말).
//!   동사  V-[2]시제 태 법[-인칭 수 | -격 수 성][-ATT]     V-2AAI-3S, V-PAP-NSM, V-AAN
//!   변화  품사-격 수 성[-덧붙임]                          N-NSM, A-NSM-C, T-ASF
//!         F-(재귀) 와 P-(인칭) 는 격 앞에 인칭이 온다(F-3ASM, P-1GS). 1·2인칭 대명사는 성이 없다.
//!         S-(소유) 는 인칭과 가진 이의 수 뒤에 격 수 성이 온다(S-1SASF).
//!   불변  ADV, CONJ, COND, PRT, PREP, INJ, ARAM, HEB, N-PRI, A-NUI, N-LI, N-OI [-덧붙임]
//!   덧붙임 -S 최상급, -C 비교급, -ABB 약자, -I 의문, -N 부정, -K 크라시스(카이 등과 합친 꼴), -ATT 앗티카 형태
//!   "제2" 시제(2A 등)는 문서대로 뜻이 같은 꼴이다. 풀이에는 그대로 적는다.

use super::Expanded;
use crate::lang::{lang, pick, Lang};

type Item = (&'static str, &'static str);
/// (코드, 줄임말, 풀어 쓴 말, 영어로 풀어 쓴 말)
type Tab = &'static [(&'static str, &'static str, &'static str, &'static str)];

const CASE: Tab = &[("N", "주", "주격", "nominative"), ("G", "소", "소유격", "genitive"), ("D", "여", "여격", "dative"), ("A", "목", "목적격", "accusative"), ("V", "호", "호격", "vocative")];
const NUMBER: Tab = &[("S", "단", "단수", "singular"), ("P", "복", "복수", "plural")];
const GENDER: Tab = &[("M", "남", "남성", "masculine"), ("F", "여", "여성", "feminine"), ("N", "중", "중성", "neuter")];
const PERSON: Tab = &[("1", "1", "1인칭", "1st person"), ("2", "2", "2인칭", "2nd person"), ("3", "3", "3인칭", "3rd person")];
const TENSE: Tab = &[
    ("P", "현", "현재", "present"),
    ("I", "미", "미완료", "imperfect"),
    ("F", "래", "미래", "future"),
    ("2F", "래2", "제2미래", "second future"),
    ("A", "과", "과거", "aorist"),
    ("2A", "과2", "제2과거", "second aorist"),
    ("R", "완", "완료", "perfect"),
    ("2R", "완2", "제2완료", "second perfect"),
    ("L", "료", "과거완료", "pluperfect"),
    ("2L", "료2", "제2과거완료", "second pluperfect"),
];
const VOICE: Tab = &[
    ("A", "능", "능동태", "active"),
    ("M", "중", "중간태", "middle"),
    ("P", "수", "수동태", "passive"),
    ("E", "중수", "중간태 또는 수동태", "middle or passive"),
    ("D", "중디", "중간디포", "middle deponent"),
    ("O", "수디", "수동디포", "passive deponent"),
    ("N", "중수디", "중간 또는 수동디포", "middle or passive deponent"),
];
const MOOD: Tab = &[
    ("I", "직", "직설법", "indicative"),
    ("S", "가", "가정법", "subjunctive"),
    ("O", "소", "소원법", "optative"),
    ("M", "명", "명령법", "imperative"),
    ("N", "부", "부정사", "infinitive"),
    ("P", "분", "분사", "participle"),
];
const SUFFIX: Tab = &[
    ("S", "최", "최상급", "superlative"),
    ("C", "비", "비교급", "comparative"),
    ("ABB", "약", "약자", "abbreviated"),
    ("I", "의", "의문", "interrogative"),
    ("N", "부정", "부정", "negative"),
    ("K", "합", "크라시스(합친 꼴)", "crasis"),
    ("ATT", "앗", "앗티카 형태", "Attic form"),
];
/// 격 변화하는 낱말의 머리
const DECLINED: Tab = &[
    ("N", "명", "명사", "noun"),
    ("A", "형", "형용사", "adjective"),
    ("R", "관대", "관계대명사", "relative pronoun"),
    ("C", "상호대", "상호대명사", "reciprocal pronoun"),
    ("D", "지대", "지시대명사", "demonstrative pronoun"),
    ("T", "관", "관사", "article"),
    ("K", "상관대", "상관대명사", "correlative pronoun"),
    ("I", "의대", "의문대명사", "interrogative pronoun"),
    ("X", "부대", "부정대명사", "indefinite pronoun"),
    ("Q", "상의대", "상관·의문대명사", "correlative or interrogative pronoun"),
    ("F", "재대", "재귀대명사", "reflexive pronoun"),
    ("S", "소유형", "소유형용사", "possessive adjective"),
    ("P", "인대", "인칭대명사", "personal pronoun"),
];
/// 변하지 않는 낱말(코드 전체)
const UNDECLINED: Tab = &[
    ("ADV", "부", "부사", "adverb"),
    ("CONJ", "접", "접속사", "conjunction"),
    ("COND", "조건", "조건 접속사", "conditional conjunction"),
    ("PRT", "불", "불변사", "particle"),
    ("PREP", "전", "전치사", "preposition"),
    ("INJ", "감", "감탄사", "interjection"),
    ("ARAM", "아람", "아람어 음역", "Aramaic transliteration"),
    ("HEB", "히브", "히브리어 음역", "Hebrew transliteration"),
    ("N-PRI", "고명", "고유명사(불변)", "proper noun (indeclinable)"),
    ("A-NUI", "수", "수사(불변)", "numeral (indeclinable)"),
    ("N-LI", "글자", "글자(불변)", "letter (indeclinable)"),
    ("N-OI", "불명", "불변 명사", "indeclinable noun"),
];

/// 원본이 풀이를 둘 적은 낱말은 변환기가 "/"로 이어 둔다(N-NSF/N-VSF = 주격 또는 호격)
pub fn expand(code: &str) -> Option<Expanded> {
    let (mut full, mut short) = (Vec::new(), Vec::new());
    for one in code.trim().split('/') {
        let e = expand_one(one)?;
        full.push(e.full);
        short.push(e.short);
    }
    let short = match lang() {
        Lang::Ko => short.join("/"),
        Lang::En => code.trim().to_string(),
    };
    Some(Expanded { full: full.join(pick(" 또는 ", " or ")), short })
}

fn expand_one(code: &str) -> Option<Expanded> {
    let parts: Vec<&str> = code.split('-').collect();
    let mut out: Vec<Item> = Vec::new();
    // 불변 낱말: 앞 한 조각(N-PRI 같은 것은 두 조각)이 표에 있다
    let head2 = parts.get(..2).map(|p| p.join("-"));
    let (rest, done) = if let Some(i) = head2.as_deref().and_then(|h| find(UNDECLINED, h)) {
        out.push(i);
        (&parts[2..], true)
    } else if let Some(i) = find(UNDECLINED, parts[0]) {
        out.push(i);
        (&parts[1..], true)
    } else {
        (&parts[..], false)
    };
    let rest = if done {
        rest
    } else if parts[0] == "V" {
        out.push(("동", pick("동사", "verb")));
        verb(&parts[1..], &mut out)?
    } else {
        out.push(find(DECLINED, parts[0])?);
        declined(parts[0], parts.get(1)?, &mut out)?;
        &parts[2..]
    };
    for s in rest {
        out.push(find(SUFFIX, s)?);
    }
    Some(Expanded {
        full: out.iter().map(|i| i.1).collect::<Vec<_>>().join(" "),
        short: out.iter().map(|i| i.0).collect(),
    })
}

/// 동사: 시제 태 법, 그 뒤 인칭·수 또는 격·수·성. 남은 조각(덧붙임)을 돌려준다
fn verb<'a>(parts: &'a [&'a str], out: &mut Vec<Item>) -> Option<&'a [&'a str]> {
    let (tvm, rest) = parts.split_first()?;
    let (tense, vm) = if tvm.starts_with('2') { tvm.split_at(2) } else { tvm.split_at(1) };
    out.push(find(TENSE, tense)?);
    let mut vm = vm.chars();
    let (v, m) = (vm.next()?, vm.next()?);
    if vm.next().is_some() {
        return None;
    }
    out.push(find(VOICE, &v.to_string())?);
    out.push(find(MOOD, &m.to_string())?);
    match (m, rest.first()) {
        ('N', _) => Some(rest),
        ('P', Some(cng)) => {
            letters(cng, &[CASE, NUMBER, GENDER], out)?;
            Some(&rest[1..])
        }
        (_, Some(pn)) => {
            letters(pn, &[PERSON, NUMBER], out)?;
            Some(&rest[1..])
        }
        _ => None,
    }
}

/// 격 변화 조각: 머리에 따라 인칭이 앞에 온다
fn declined(head: &str, body: &str, out: &mut Vec<Item>) -> Option<()> {
    match head {
        // 재귀대명사: 인칭 격 수 성. 인칭 없이 격 수 성만 적은 곳도 있다(F-GPF, 공인본문에 한 번)
        "F" if body.len() == 3 => letters(body, &[CASE, NUMBER, GENDER], out),
        "F" => letters(body, &[PERSON, CASE, NUMBER, GENDER], out),
        // 소유형용사: 인칭 (가진 이의) 수, 그다음 격 수 성
        "S" => {
            let mut cs = body.chars();
            let (p, n) = (cs.next()?, cs.next()?);
            out.push(find(PERSON, &p.to_string())?);
            let owner = find(NUMBER, &n.to_string())?;
            let owner_full = match owner.0 {
                "단" => pick("단수(가진 이)", "singular (possessor)"),
                _ => pick("복수(가진 이)", "plural (possessor)"),
            };
            out.push((owner.0, owner_full));
            letters(cs.as_str(), &[CASE, NUMBER, GENDER], out)
        }
        // 인칭대명사: 1·2인칭은 인칭 격 수, 3인칭(αὐτός)은 격 수 성
        "P" if body.starts_with(['1', '2']) => letters(body, &[PERSON, CASE, NUMBER], out),
        _ => letters(body, &[CASE, NUMBER, GENDER], out),
    }
}

/// 한 글자씩 자리대로. 글자 수가 자리 수와 같아야 한다
fn letters(s: &str, slots: &[Tab], out: &mut Vec<Item>) -> Option<()> {
    if s.chars().count() != slots.len() {
        return None;
    }
    for (c, tab) in s.chars().zip(slots) {
        out.push(find(tab, &c.to_string())?);
    }
    Some(())
}

fn find(tab: Tab, code: &str) -> Option<Item> {
    tab.iter().find(|t| t.0 == code).map(|t| (t.1, pick(t.2, t.3)))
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
    fn 동사() {
        assert_eq!(f("V-AAI-3S"), "동사 과거 능동태 직설법 3인칭 단수");
        assert_eq!(f("V-2AAI-3P"), "동사 제2과거 능동태 직설법 3인칭 복수");
        assert_eq!(f("V-PAP-NSM"), "동사 현재 능동태 분사 주격 단수 남성");
        assert_eq!(f("V-AAN"), "동사 과거 능동태 부정사");
        assert_eq!(f("V-PNI-3S"), "동사 현재 중간 또는 수동디포 직설법 3인칭 단수");
        assert_eq!(f("V-RAI-3S-ATT"), "동사 완료 능동태 직설법 3인칭 단수 앗티카 형태");
        assert_eq!(s("V-AAI-3S"), "동과능직3단");
    }

    #[test]
    fn 격_변화() {
        assert_eq!(f("N-NSF"), "명사 주격 단수 여성");
        assert_eq!(f("T-ASM"), "관사 목적격 단수 남성");
        assert_eq!(f("P-GSM"), "인칭대명사 소유격 단수 남성");
        assert_eq!(f("P-1GS"), "인칭대명사 1인칭 소유격 단수");
        assert_eq!(f("P-1NS-K"), "인칭대명사 1인칭 주격 단수 크라시스(합친 꼴)");
        assert_eq!(f("F-3ASM"), "재귀대명사 3인칭 목적격 단수 남성");
        assert_eq!(f("F-GPF"), "재귀대명사 소유격 복수 여성");
        assert_eq!(f("S-1SASF"), "소유형용사 1인칭 단수(가진 이) 목적격 단수 여성");
        assert_eq!(f("A-NSM-C"), "형용사 주격 단수 남성 비교급");
        assert_eq!(s("N-GSM"), "명소단남");
    }

    #[test]
    fn 불변() {
        assert_eq!(f("CONJ"), "접속사");
        assert_eq!(f("PRT-N"), "불변사 부정");
        assert_eq!(f("ADV-I"), "부사 의문");
        assert_eq!(f("N-PRI"), "고유명사(불변)");
        assert_eq!(f("A-NUI-ABB"), "수사(불변) 약자");
        assert_eq!(f("COND-K"), "조건 접속사 크라시스(합친 꼴)");
    }

    #[test]
    fn 풀이가_둘() {
        assert_eq!(f("N-NSF/N-VSF"), "명사 주격 단수 여성 또는 명사 호격 단수 여성");
        assert_eq!(s("V-PAI-2P/V-PAM-2P"), "동현능직2복/동현능명2복");
        assert_eq!(f("N-NSF/"), "(없음)");
    }

    #[test]
    fn 표에_없으면_풀지_않는다() {
        assert_eq!(f(""), "(없음)");
        assert_eq!(f("V-AAI"), "(없음)");
        assert_eq!(f("V-AAI-3"), "(없음)");
        assert_eq!(f("N-NS"), "(없음)");
        assert_eq!(f("N-NSMX"), "(없음)");
        assert_eq!(f("Z-NSM"), "(없음)");
        assert_eq!(f("CONJ-Q"), "(없음)");
        assert_eq!(f("V-ZAI-3S"), "(없음)");
    }
}
