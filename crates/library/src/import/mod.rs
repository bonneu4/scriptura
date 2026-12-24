//! 중간 형식 → 자료 파일. `check`가 검증 리포트를 만들고(오류가 있으면 만들 수 없다, 경고는 확인하고 넘길 수 있다),
//! `write`가 SQLite 파일을 "<파일>.building"에 쓴 뒤 이름을 바꾼다.
//!
//! 넣을 수 있는 종류(Kind)와 레코드
//!   역본      {"ref":"JHN 3:16","text":"…"}
//!   원어분석  {"ref":"GEN 1:1","words":[{"w":"…","lemma":"…","strong":"H7225","morph":"…","morph_text":"…","gloss":{"krv":"…"}}]}
//!             본문(text)은 가져올 때 원문 낱말을 이어 만든다. 그래서 원어분석 자료도 본문 칸에 역본처럼 보이고 검색된다.
//!   사전      {"key":"H7225","title":"…","aliases":["…"],"body":"…"}
//!   문헌      {"id":"yh0001","title":"…","group":"기도","aliases":["…"],"body":"…"}
//!   주석, 참조는 commentary 를 본다.
//!   사전과 문헌 본문의 그림 ![설명](media:이름) 은 폴더의 media/이름 을 자료 파일에 담는다.
//!
//! 대응(versification.jsonl): 기준 장절과 다른 절만 적는다. 적지 않은 절은 번호가 같다고 본다.
//!   {"ref":"1SA 30:31","to":"1SA 30:30","kind":"합침"}   종류: 같음 · 번호다름 · 합침 · 일부 · 걸침

mod commentary;
mod entries;
mod report;
mod verses;
mod write;

pub use report::Report;
pub use write::write;

use crate::kind::Kind;
use scriptura_core::{tr, VerseRef};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "scriptura/1";
const VERSIFICATIONS: [&str; 4] = ["기준", "히브리어", "칠십인역", "자체"];

/// 원어 분석의 단어 하나. 원문(w) 말고는 모두 없을 수 있다.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(optional_fields))]
pub struct Token {
    /// 원문. 비어 있으면 이 본문에는 없고 다른 본문(alt)에만 있는 단어
    #[serde(default)]
    pub w: String,
    /// 다른 본문의 표기. 빈 문자열이면 다른 본문에는 없는 단어
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lemma: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strong: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morph: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morph_text: Option<String>,
    /// 대응 번역어: 역본 ID → 낱말
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gloss: BTreeMap<String, String>,
    /// 단락 표시(히브리어 ס, פ 등). 낱말이 아니다
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mark: bool,
    /// 품사 코드를 자료의 코드 체계로 푼 말(읽을 때 채운다. 자료 파일에는 없다)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morph_full: Option<String>,
    /// 같은 풀이의 줄임말 꼴(명남단연). 원본 줄임말(morph_text)과 다를 수 있다
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morph_short: Option<String>,
}

/// 원문 낱말을 이어 본문을 만든다. 단락 표시와 이 본문에 없는 낱말은 뺀다. 히브리어 마크프(־) 뒤에는 띄우지 않는다.
pub fn join_words(tokens: &[Token]) -> String {
    let mut out = String::new();
    for t in tokens.iter().filter(|t| !t.mark && !t.w.is_empty()) {
        if !out.is_empty() && !out.ends_with('\u{05BE}') {
            out.push(' ');
        }
        out.push_str(&t.w);
    }
    out
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub id: String,
    pub kind: String,
    pub title: String,
    pub language: String,
    #[serde(default = "ltr")]
    pub direction: String,
    #[serde(default)]
    pub versification: String,
    /// 원어분석의 품사 코드 체계(코어 morph::SCHEMES 의 이름). 있으면 화면이 코드를 풀어 보인다
    #[serde(default)]
    pub morph: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub made: String,
    /// 서재의 선반 이름(예: "성경 연구", "신앙 고전")과 선반 안의 차례. 종류와 상관없이 쓴다. 없으면 「그 밖의 책」
    #[serde(default)]
    pub series: String,
    #[serde(default)]
    pub series_order: i64,
    /// 자료 받기 목록에 보일 한두 줄 소개
    #[serde(default)]
    pub about: String,
}

fn ltr() -> String {
    "ltr".into()
}

pub struct Verse {
    pub r: VerseRef,
    pub text: String,
    pub anchor: VerseRef,
    pub anchor_to: VerseRef,
    pub map: String,
    /// 원어분석의 단어들(역본은 비어 있음)
    pub words: Vec<Token>,
}

/// 사전 항목 또는 문헌의 글
#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    /// 사전의 key, 문헌의 id
    #[serde(alias = "id")]
    pub key: String,
    pub title: String,
    /// 자료 안의 묶음(문헌의 분류). 사전에는 없다
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub body: String,
}

pub struct Media {
    pub name: String,
    pub mime: &'static str,
    pub path: PathBuf,
}

/// 주석 한 문단: 기준 절 범위 from..=to
#[derive(Debug, Clone, Serialize)]
pub struct Note {
    pub from: u32,
    pub to: u32,
    /// 원고의 범위 표기(예: "1:2~3"). 없으면 화면이 범위로 만든다
    pub label: String,
    pub title: String,
    pub body: String,
    pub author: String,
}

/// 책 하나에 붙는 글(서론, 연구 등)
#[derive(Debug, Clone, Serialize)]
pub struct Intro {
    pub book: u8,
    pub part: String,
    pub title: String,
    pub body: String,
    pub author: String,
}

/// 참조 묶음 하나: 기준 절 from 에서 이어지는 절들(범위). label = 묶음 이름(예: TSK 의 핵심 낱말)
#[derive(Debug, Clone, Serialize)]
pub struct XrefGroup {
    pub from: u32,
    pub label: String,
    pub to: Vec<(u32, u32)>,
}

/// 검증한 내용. 종류에 맞는 것만 차 있다
#[derive(Default)]
pub struct Contents {
    pub verses: Vec<Verse>,
    pub entries: Vec<Entry>,
    pub media: Vec<Media>,
    pub notes: Vec<Note>,
    pub intros: Vec<Intro>,
    pub xrefs: Vec<XrefGroup>,
}

/// 자료 파일로 만들 수 있는 것
pub struct Prepared {
    pub manifest: Manifest,
    pub kind: Kind,
    pub contents: Contents,
}

/// 중간 형식 폴더를 검증한다. 오류가 하나라도 있으면 만들 것을 주지 않는다
pub fn check(dir: &Path) -> (Report, Option<Prepared>) {
    let mut rep = Report::default();
    let Some(manifest) = read_manifest(dir, &mut rep) else { return (rep, None) };
    // 모르는 종류는 이미 오류다. 나머지 잘못도 한 번에 알리려고 역본으로 보고 이어 간다
    let kind = check_manifest(&manifest, &mut rep).unwrap_or(Kind::Version);
    let contents = std::fs::read_to_string(dir.join("data.jsonl"))
        .map_err(|e| rep.errors.push(tr!(ko: "data.jsonl 을 읽지 못함: {e}", en: "Couldn't read data.jsonl: {e}")))
        .ok()
        .map(|data| match kind {
            Kind::Version | Kind::Original => verses::check(dir, &data, kind, &manifest, &mut rep),
            Kind::Commentary => commentary::check_notes(&data, &manifest, &mut rep),
            Kind::Reference => commentary::check_xrefs(&data, &manifest, &mut rep),
            Kind::Dictionary | Kind::Literature | Kind::Book => entries::check(dir, &data, kind, &manifest, &mut rep),
        });
    let ok = rep.errors.is_empty();
    (rep, contents.filter(|_| ok).map(|contents| Prepared { manifest, kind, contents }))
}

fn read_manifest(dir: &Path, rep: &mut Report) -> Option<Manifest> {
    std::fs::read_to_string(dir.join("manifest.json"))
        .map_err(|e| tr!(ko: "manifest.json 을 읽지 못함: {e}", en: "Couldn't read manifest.json: {e}"))
        .and_then(|s| serde_json::from_str(&s).map_err(|e| tr!(ko: "manifest.json 형식 오류: {e}", en: "manifest.json format error: {e}")))
        .map_err(|e| rep.errors.push(e))
        .ok()
}

/// manifest 의 값들을 본다. 돌려주는 값 = 자료 종류(모르는 종류면 None)
fn check_manifest(m: &Manifest, rep: &mut Report) -> Option<Kind> {
    let mut bad = |text: String| rep.errors.push(text);
    if m.format != FORMAT {
        let got = &m.format;
        bad(tr!(ko: "format 이 {FORMAT} 이 아님: {got}", en: "format isn't {FORMAT}: {got}"));
    }
    if m.id.is_empty() || !m.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) {
        let id = &m.id;
        bad(tr!(ko: "id 는 영문 소문자와 숫자만 쓴다: '{id}'", en: "id uses only lowercase letters and digits: '{id}'"));
    }
    let kind = Kind::from_name(&m.kind);
    if kind.is_none() {
        let (kind, kinds) = (&m.kind, Kind::ALL.map(Kind::name).join(", "));
        bad(tr!(ko: "아직 넣을 수 없는 종류: '{kind}' (지금은 {kinds})", en: "This kind can't be added yet: '{kind}' (now: {kinds})"));
    }
    // 장절 체계는 절에 붙는 자료만 적는다
    if !kind.is_some_and(Kind::has_entries) && !VERSIFICATIONS.contains(&m.versification.as_str()) {
        let (v, all) = (&m.versification, VERSIFICATIONS.join(", "));
        bad(tr!(
            ko: "알 수 없는 장절 체계: '{v}' ({all} 중 하나. 기준과 다른 절은 versification.jsonl 로 적는다)",
            en: "Unknown versification: '{v}' (one of {all}. Write verses that differ from the base in versification.jsonl)"
        ));
    }
    if !m.morph.is_empty() && scriptura_core::morph::scheme(&m.morph).is_none() {
        let names: Vec<&str> = scriptura_core::morph::SCHEMES.iter().map(|(n, _)| *n).collect();
        let (morph, all) = (&m.morph, names.join(", "));
        bad(tr!(ko: "알 수 없는 품사 코드 체계: '{morph}' ({all} 중 하나)", en: "Unknown morphology scheme: '{morph}' (one of {all})"));
    }
    if !["ltr", "rtl"].contains(&m.direction.as_str()) {
        let d = &m.direction;
        bad(tr!(ko: "direction 은 ltr 또는 rtl: '{d}'", en: "direction is ltr or rtl: '{d}'"));
    }
    for (name, v) in
        [("title", &m.title), ("language", &m.language), ("source", &m.source), ("license", &m.license), ("made", &m.made)]
    {
        if v.trim().is_empty() {
            bad(tr!(ko: "{name} 이 비어 있음", en: "{name} is empty"));
        }
    }
    kind
}

/// 한 줄에 하나씩 적은 JSON: (줄 번호, 읽은 것). 빈 줄은 건너뛴다. 형식이 틀린 줄은 None
fn json_lines<T: DeserializeOwned>(data: &str) -> impl Iterator<Item = (usize, Option<T>)> + '_ {
    data.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()).map(|(i, l)| (i + 1, serde_json::from_str(l).ok()))
}

#[cfg(test)]
mod tests {
    use super::verses::{basis_span, markup_ok};
    use super::*;
    use crate::text::is_strong;
    use std::fs;

    #[test]
    fn 서식_검사() {
        assert!(markup_ok("darkness <i>was</i> upon"));
        assert!(markup_ok("서식 없음"));
        assert!(!markup_ok("<b>굵게</b>"));
        assert!(!markup_ok("<i>닫지 않음"));
        assert!(!markup_ok("</i>먼저 닫음"));
        assert!(!markup_ok("<i><i>겹침</i></i>"));
        // 태그처럼 생기지 않은 < 는 글자(시편 표제, 부등호)
        assert!(markup_ok("<다윗의 시, 그가 압살롬을 피할 때.> 주여"));
        assert!(markup_ok("<찬양> 여호와여, <i>주</i>님은"));
        assert!(markup_ok("a < b"));
        assert!(!markup_ok("<찬양> <span>"));
    }

    #[test]
    fn 원어_낱말() {
        assert!(is_strong("H7225") && is_strong("G26"));
        assert!(is_strong("H1254A") && !is_strong("H1254a") && !is_strong("H1254AB") && !is_strong("HA") && !is_strong("H0A"));
        assert!(!is_strong("G0026") && !is_strong("7225") && !is_strong("H") && !is_strong("hb7225"));
        let t = |w: &str| Token { w: w.into(), ..Token::default() };
        let mark = Token { w: "ס".into(), mark: true, ..Token::default() };
        // 마크프 뒤에는 띄우지 않고, 단락 표시와 이 본문에 없는 낱말(빈 원문)은 뺀다
        assert_eq!(join_words(&[t("עַל־"), t("פְּנֵי"), t(""), t("תְהוֹם׃"), mark]), "עַל־פְּנֵי תְהוֹם׃");
    }

    /// 종류마다 잘못된 줄을 어떤 오류와 경고로 알리는가("제목 건수"와 예시)
    #[test]
    fn reports_name_every_problem() {
        let report = |kind: &str, lines: &[&str]| -> (Vec<String>, Vec<String>) {
            let d = tempfile::tempdir().unwrap();
            let manifest = format!(r#"{{"format":"scriptura/1","id":"t","kind":"{kind}","title":"시험","language":"ko","versification":"기준","source":"시험","license":"시험","made":"2026-12-19"}}"#);
            fs::write(d.path().join("manifest.json"), manifest).unwrap();
            fs::write(d.path().join("data.jsonl"), lines.join("\n")).unwrap();
            let (rep, prepared) = check(d.path());
            assert_eq!(prepared.is_some(), rep.errors.is_empty());
            (rep.errors, rep.warnings)
        };
        let (errors, warnings) = report(
            "주석",
            &[
                r#"{"title":"자리가 없다"}"#,
                r#"{"from":"ZZZ 1:1","body":"글"}"#,
                r#"{"from":"JHN 2:1","to":"JHN 1:1","body":"글"}"#,
                r#"{"from":"JHN 1:1","to":"JHN 1:99"}"#,
                r#"{"book":"JHN","part":"서론","body":"글"}"#,
                r#"{"book":"JHN","part":"서론","body":"또"}"#,
            ],
        );
        assert_eq!(
            errors,
            [
                "JSON 형식 오류(from 이나 book 이 있어야 한다) 1건", "  1줄",
                "알 수 없는 성구 표기나 책 코드 1건", "  2줄: ZZZ 1:1 ~ ZZZ 1:1",
                "범위가 거꾸로이거나 책이 다름 1건", "  3줄: JHN 2:1 ~ JHN 1:1",
                "같은 책의 같은 글이 두 번 나옴 1건", "  6줄: JHN 서론",
            ]
        );
        assert_eq!(warnings, ["기준 장절에 없는 절 1건", "  4줄: JHN 1:1 ~ JHN 1:99", "본문이 빈 문단 1건", "  JHN 1:1"]);

        let (errors, warnings) = report("참조", &[r#"{"from":"JHN 1:1"}"#, r#"{"from":"JHN 1:1","to":["GEN 1:1","GEN 1:99","?"]}"#]);
        assert_eq!(errors, ["JSON 형식 오류(from, to 가 있어야 한다) 1건", "  1줄", "알 수 없는 성구 표기 1건", "  2줄: ?"]);
        assert_eq!(warnings, ["기준 장절에 없는 절(그 참조는 뺀다) 1건", "  2줄: GEN 1:99"]);

        let (errors, warnings) = report(
            "사전",
            &[
                r#"{"key":"","title":"가"}"#,
                r#"{"key":"a","title":"가","body":"[요](ref:JHN 99:1)\n\n![x](media:../x.png)\n\n![y](media:y.png)"}"#,
                r#"{"key":"a","title":"또"}"#,
                r#"{"key":"b","title":"나"}"#,
            ],
        );
        assert_eq!(
            errors,
            ["key 나 title 이 비어 있음 1건", "  1줄", "같은 key 가 두 번 나옴 1건", "  3줄: a", "그림 이름에 경로를 쓸 수 없음 1건", "  a: ../x.png"]
        );
        assert_eq!(
            warnings,
            [
                "본문이 빈 항목 1건", "  b", "이어지지 않는 성구 링크 1건", "  a: JHN 99:1",
                "찾지 못한 그림 파일(media/ 에 없거나 jpg, png, gif, webp, bmp 가 아님) 1건", "  a: y.png",
            ]
        );

        let (errors, _) = report("원어분석", &[r#"{"ref":"JHN 1:1","text":"낱말이 없다"}"#, r#"{"ref":"X 1:1","words":[]}"#]);
        assert_eq!(errors, ["알 수 없는 성구 표기 1건", "  2줄: 'X 1:1'", "words 가 없는 줄 1건", "  1줄: JHN 1:1"]);
    }

    /// 리포트는 돌릴 때마다 같다: 본문에 없는 대응은 성경 순서로 알린다
    #[test]
    fn unused_mapping_is_reported_in_bible_order() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        fs::write(
            dir.join("manifest.json"),
            r#"{"format":"scriptura/1","id":"t","kind":"역본","title":"시험","language":"ko","versification":"자체","source":"시험","license":"시험","made":"2026-12-19"}"#,
        )
        .unwrap();
        fs::write(dir.join("data.jsonl"), r#"{"ref":"JHN 1:1","text":"태초에"}"#).unwrap();
        let verses: Vec<u16> = (2..=40).collect();
        let lines: Vec<String> = verses.iter().rev().map(|v| format!(r#"{{"ref":"JHN 1:{v}","to":"JHN 1:{v}","kind":"같음"}}"#)).collect();
        fs::write(dir.join("versification.jsonl"), lines.join("\n")).unwrap();
        let got: Vec<String> = check(dir).0.warnings.into_iter().filter(|w| w.contains("대응표의")).collect();
        let want: Vec<String> = verses.iter().map(|v| format!("대응표의 JHN 1:{v} 이 본문에 없음")).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn 기준_범위() {
        let r = |c, v| VerseRef::new(22, c, v);
        assert_eq!(basis_span(&r(6, 13), &r(6, 14)), vec![r(6, 13).id(), r(6, 14).id()]);
        // 장을 넘는 범위: 아가 6장은 14절까지(개역)
        assert_eq!(basis_span(&r(6, 14), &r(7, 1)), vec![r(6, 14).id(), r(7, 1).id()]);
        assert_eq!(basis_span(&r(6, 13), &r(6, 13)), vec![r(6, 13).id()]);
    }
}
