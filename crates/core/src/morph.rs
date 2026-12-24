//! 품사 코드를 정해진 표대로 기계적으로 푼다. 표에 없는 글자가 있거나 자리가 맞지 않으면 풀지 않는다(None).
//!
//! 체계(manifest 의 morph 이름): oshb(히브리어·아람어), robinson(헬라어). 둘 다 자리마다 글자가 정해져 있다.
//! short 는 한국어 줄임말(명남단절). 영어 화면에서는 원래 코드 그대로다.

mod oshb;
mod robinson;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    Oshb,
    Robinson,
}

pub const SCHEMES: [(&str, Scheme); 2] = [("oshb", Scheme::Oshb), ("robinson", Scheme::Robinson)];

/// manifest 의 morph 이름 → 체계
pub fn scheme(name: &str) -> Option<Scheme> {
    SCHEMES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expanded {
    /// 풀어 쓴 말: "전치사 · 관사 · 명사 남성 단수"
    pub full: String,
    /// 원본 꼴 줄임말: "전.관.명남단"
    pub short: String,
}

pub fn expand(s: Scheme, code: &str) -> Option<Expanded> {
    match s {
        Scheme::Oshb => oshb::expand(code),
        Scheme::Robinson => robinson::expand(code),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 체계_이름() {
        assert_eq!(scheme("oshb"), Some(Scheme::Oshb));
        assert_eq!(scheme("robinson"), Some(Scheme::Robinson));
        assert_eq!(scheme("unknown-scheme"), None);
        assert_eq!(expand(Scheme::Oshb, "HNp").unwrap().full, "고유명사");
        assert_eq!(expand(Scheme::Robinson, "N-PRI").unwrap().short, "고명");
    }

    #[test]
    fn 영어_풀이() {
        crate::lang::set_lang(crate::lang::Lang::En);
        let e = expand(Scheme::Robinson, "V-AAI-3S").unwrap();
        assert_eq!(e.full, "verb aorist active indicative 3rd person singular");
        assert_eq!(e.short, "V-AAI-3S");
        assert_eq!(expand(Scheme::Robinson, "N-NSF/N-VSF").unwrap().full, "noun nominative singular feminine or noun vocative singular feminine");
        assert_eq!(expand(Scheme::Robinson, "S-1SASF").unwrap().full, "possessive adjective 1st person singular (possessor) accusative singular feminine");
        let h = expand(Scheme::Oshb, "HC/Vqw3ms").unwrap();
        assert_eq!(h.full, "conjunction · verb Qal sequential imperfect (wayyiqtol) 3rd person masculine singular");
        assert_eq!(h.short, "HC/Vqw3ms");
        assert_eq!(expand(Scheme::Oshb, "AVqp3ms").unwrap().full, "Aramaic · verb Peal perfect (qatal) 3rd person masculine singular");
        assert_eq!(expand(Scheme::Oshb, "HRd/Ncbsa").unwrap().full, "preposition with article · noun both genders singular absolute");
        crate::lang::set_lang(crate::lang::Lang::Ko);
        assert_eq!(expand(Scheme::Robinson, "V-AAI-3S").unwrap().short, "동과능직3단");
    }
}
