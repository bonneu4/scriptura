//! 자료 받기의 목록(`catalog.json`): 읽고 검사하고, 서가와 견주고, 받은 파일을 확인한다.
//! 인터넷은 여기서 쓰지 않는다(받는 일은 앱 틀이 한다). 목록은 `tools/catalog.mjs` 가 만든다.

use crate::import::FORMAT;
use crate::log_error;
use scriptura_core::tr;
use crate::store::Store;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

pub const CATALOG_FORMAT: &str = "scriptura-catalog/1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct Item {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub language: String,
    #[serde(default)]
    pub series: String,
    #[serde(default)]
    pub about: String,
    /// 서재에서 읽는 항목 수(역본처럼 셀 것이 없으면 0)
    #[serde(default)]
    pub items: usize,
    /// 만든 날(YYYY-MM-DD). 새 판인지는 이것으로 본다
    pub made: String,
    pub source: String,
    pub license: String,
    /// 자료 파일 형식(import::FORMAT)
    pub format: String,
    /// 이 자료를 읽을 수 있는 가장 낮은 앱 판(없으면 빈 글)
    #[serde(default)]
    pub app: String,
    /// 받는 파일(gzip)의 바이트 수와 sha256
    pub size: u64,
    pub sha256: String,
    pub url: String,
}

#[derive(Deserialize)]
struct Head {
    format: String,
}

#[derive(Deserialize)]
struct Catalog {
    items: Vec<Item>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Get,
    /// 같은 판이나 더 새 판이 있다
    Have,
    /// 서가의 것보다 새 판이다(받으면 지금 것을 바꾼다)
    Newer,
    /// 이 앱이 읽지 못한다
    UpdateApp,
}

fn bad_list() -> String {
    tr!(ko: "자료 목록의 형식이 잘못됐어요. 잠시 뒤 다시 해 보세요.", en: "The data list isn't in the right format. Try again later.")
}

fn date_ok(s: &str) -> bool {
    s.len() == 10 && s.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

/// id 는 파일 이름이 되므로 자료 넣기와 같은 규칙(영문 소문자와 숫자)만 받는다
fn check(i: &Item) -> Result<(), &'static str> {
    if i.id.is_empty() || !i.id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) {
        return Err("id");
    }
    if !date_ok(&i.made) {
        return Err("made");
    }
    if i.sha256.len() != 64 || !i.sha256.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
        return Err("sha256");
    }
    // http 는 내 컴퓨터(시험)만
    if !(i.url.starts_with("https://") || i.url.starts_with("http://127.0.0.1:")) {
        return Err("url");
    }
    Ok(())
}

/// 목록 글을 읽는다. 오류는 화면에 보일 우리말
pub fn parse(text: &str) -> Result<Vec<Item>, String> {
    let bad = |raw: String| {
        log_error(&format!("자료 목록: {raw}"));
        bad_list()
    };
    let head: Head = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
    if head.format != CATALOG_FORMAT {
        log_error(&format!("자료 목록: 모르는 형식 {}", head.format));
        return Err(tr!(ko: "앱을 새 판으로 올려야 자료 목록을 읽을 수 있어요.", en: "Update the app to read the data list."));
    }
    let list: Catalog = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
    let mut seen = std::collections::HashSet::new();
    for i in &list.items {
        check(i).map_err(|what| bad(format!("'{}'의 {what}", i.id)))?;
        if !seen.insert(i.id.as_str()) {
            return Err(bad(format!("'{}'가 두 번 있음", i.id)));
        }
    }
    Ok(list.items)
}

fn version(v: &str) -> (u32, u32, u32) {
    let mut n = v.split('.').map(|x| x.parse().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0))
}

pub fn readable(item: &Item, app_version: &str) -> bool {
    item.format == FORMAT && version(&item.app) <= version(app_version)
}

/// installed = 서가에 있는 같은 ID 자료의 만든 날, unopened = 같은 이름의 파일이 있는데 열지 못한다
pub fn status(item: &Item, installed: Option<&str>, unopened: bool, app_version: &str) -> Status {
    if installed.is_some_and(|made| made >= item.made.as_str()) {
        Status::Have
    } else if !readable(item, app_version) {
        Status::UpdateApp
    } else if installed.is_some() || unopened {
        Status::Newer
    } else {
        Status::Get
    }
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// 받은 파일(gz)이 목록과 같은지 보고 to 에 푼 뒤, 자료 파일로 열리는지 본다. 실패하면 to 를 지운다
pub fn unpack(gz: &Path, to: &Path, item: &Item) -> Result<(), String> {
    let res = unpack_in(gz, to, item);
    if res.is_err() {
        let _ = std::fs::remove_file(to);
    }
    res
}

fn unpack_in(gz: &Path, to: &Path, item: &Item) -> Result<(), String> {
    let different = || tr!(ko: "받은 파일이 목록과 달라요. 잠시 뒤 다시 받아 주세요.", en: "The downloaded file doesn't match the list. Download it again later.");
    let io = |e: std::io::Error| {
        log_error(&format!("{}: 받은 파일을 풀지 못함: {e}", item.id));
        tr!(ko: "받은 파일을 풀지 못했어요. 디스크에 빈자리가 있는지 보고 다시 받아 주세요.", en: "Couldn't unpack the downloaded file. Check there's free disk space and download again.")
    };
    let size = std::fs::metadata(gz).map_err(io)?.len();
    let sum = sha256_file(gz).map_err(io)?;
    if size != item.size || sum != item.sha256 {
        log_error(&format!("{}: 받은 파일이 목록과 다름(크기 {size}, sha256 {sum})", item.id));
        return Err(different());
    }
    let mut src = flate2::read::GzDecoder::new(std::io::BufReader::new(std::fs::File::open(gz).map_err(io)?));
    let mut out = std::fs::File::create(to).map_err(io)?;
    std::io::copy(&mut src, &mut out).map_err(io)?;
    drop(out);
    let store = Store::open(to).map_err(|e| {
        log_error(&e);
        different()
    })?;
    let i = &store.info;
    if i.id != item.id || i.made != item.made {
        log_error(&format!("{}: 받은 자료는 id '{}', 만든 날 '{}'", item.id, i.id, i.made));
        return Err(different());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::{check as check_src, write};
    use std::io::Write;

    fn item(made: &str) -> Item {
        Item {
            id: "t".into(),
            title: "시험".into(),
            kind: "역본".into(),
            language: "ko".into(),
            series: String::new(),
            about: "소개".into(),
            items: 0,
            made: made.into(),
            source: "시험".into(),
            license: "시험".into(),
            format: FORMAT.into(),
            app: String::new(),
            size: 1,
            sha256: "0".repeat(64),
            url: "https://example.com/t.gz".into(),
        }
    }

    fn catalog(items: &[Item]) -> String {
        format!(r#"{{"format":"{CATALOG_FORMAT}","items":{}}}"#, serde_json::to_string(items).unwrap())
    }

    #[test]
    fn parses_and_rejects() {
        assert_eq!(parse(&catalog(&[item("2026-12-01")])).unwrap()[0].about, "소개");
        assert!(parse(r#"{"format":"scriptura-catalog/2","items":"?"}"#).unwrap_err().contains("새 판"));
        assert_eq!(parse("<html>").unwrap_err(), bad_list());
        let bad = |f: fn(&mut Item)| {
            let mut i = item("2026-12-01");
            f(&mut i);
            assert_eq!(parse(&catalog(&[i])).unwrap_err(), bad_list());
        };
        bad(|i| i.id = "../x".into());
        bad(|i| i.made = "어제".into());
        bad(|i| i.sha256 = "abc".into());
        bad(|i| i.url = "http://example.com/t.gz".into());
        assert_eq!(parse(&catalog(&[item("2026-12-01"), item("2026-12-02")])).unwrap_err(), bad_list());
    }

    #[test]
    fn four_states() {
        let i = item("2026-12-02");
        assert_eq!(status(&i, None, false, "1.0.4"), Status::Get);
        assert_eq!(status(&i, Some("2026-12-02"), false, "1.0.4"), Status::Have);
        assert_eq!(status(&i, Some("2026-12-03"), false, "1.0.4"), Status::Have);
        assert_eq!(status(&i, Some("2026-12-01"), false, "1.0.4"), Status::Newer);
        assert_eq!(status(&i, None, true, "1.0.4"), Status::Newer);
        let mut new = item("2026-12-02");
        new.app = "1.10.0".into();
        assert_eq!(status(&new, None, false, "1.9.0"), Status::UpdateApp);
        assert_eq!(status(&new, None, false, "1.10.0"), Status::Get);
        new.app.clear();
        new.format = "scriptura/2".into();
        assert_eq!(status(&new, Some("2026-12-01"), false, "1.0.4"), Status::UpdateApp);
    }

    #[test]
    fn unpacks_only_what_the_catalog_says() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("manifest.json"),
            r#"{"format":"scriptura/1","id":"t","kind":"역본","title":"시험","language":"ko","versification":"기준","source":"시험","license":"시험","made":"2026-12-02","about":"소개 글"}"#,
        )
        .unwrap();
        std::fs::write(src.join("data.jsonl"), r#"{"ref":"JHN 1:1","text":"태초에 말씀이 계시니라"}"#).unwrap();
        let file = d.path().join("t.scriptura");
        write(&check_src(&src).1.unwrap(), &file, false).unwrap();
        assert_eq!(Store::open(&file).unwrap().info.about, "소개 글");

        let gz = d.path().join("t.gz.part");
        let mut enc = flate2::write::GzEncoder::new(std::fs::File::create(&gz).unwrap(), flate2::Compression::default());
        enc.write_all(&std::fs::read(&file).unwrap()).unwrap();
        enc.finish().unwrap();
        let mut good = item("2026-12-02");
        good.size = std::fs::metadata(&gz).unwrap().len();
        good.sha256 = sha256_file(&gz).unwrap();

        let to = d.path().join("t.scriptura.part");
        unpack(&gz, &to, &good).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), std::fs::read(&file).unwrap());

        for wrong in [
            Item { sha256: "0".repeat(64), ..good.clone() },
            Item { size: good.size + 1, ..good.clone() },
            Item { id: "u".into(), ..good.clone() },
            Item { made: "2026-12-03".into(), ..good.clone() },
        ] {
            assert!(unpack(&gz, &to, &wrong).is_err());
            assert!(!to.exists());
        }
    }
}
