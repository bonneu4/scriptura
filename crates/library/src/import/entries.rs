//! 항목으로 읽는 자료(사전, 문헌, 서재의 책)의 검증.

use super::report::{line_no, Bucket};
use super::{json_lines, Contents, Entry, Manifest, Media, Report};
use crate::kind::Kind;
use crate::markdown::{images, links, mentions};
use scriptura_core::{parse_usfm_range, tr};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

fn image_mime(name: &str) -> Option<&'static str> {
    match name.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        _ => None,
    }
}

/// media/ 안의 파일 하나만 가리키는 이름인가(경로를 쓰지 못한다)
fn media_name_ok(name: &str) -> bool {
    !name.starts_with('.') && !name.chars().any(|c| matches!(c, '/' | '\\' | ':') || c.is_control())
}

/// 사전 {"key","title","aliases","body"}, 문헌·책 {"id","title","group","aliases","body"} 한 줄에 하나
pub(super) fn check(dir: &Path, data: &str, kind: Kind, manifest: &Manifest, rep: &mut Report) -> Contents {
    let dict = kind == Kind::Dictionary;
    // 서재의 책은 성경과 잇지 않는다: 성구 링크는 화면에서 글자만 남기므로 기준 장절에 맞는지 보지 않는다
    let book = kind == Kind::Book;
    let key = if dict { "key" } else { "id" };
    let mut bad_json = Bucket::new(tr!(ko: "JSON 형식 오류({key}, title 이 있어야 한다)", en: "JSON format errors (needs {key} and title)"));
    let mut dup = Bucket::new(tr!(ko: "같은 {key} 가 두 번 나옴", en: "Same {key} appears twice"));
    let mut no_title = Bucket::new(tr!(ko: "{key} 나 title 이 비어 있음", en: "Empty {key} or title"));
    let mut empty = Bucket::new(tr!(ko: "본문이 빈 항목", en: "Entries with empty text"));
    let mut bad_link = Bucket::new(tr!(ko: "이어지지 않는 성구 링크", en: "Reference links that don't resolve"));
    let mut bad_name = Bucket::new(tr!(ko: "그림 이름에 경로를 쓸 수 없음", en: "Image names can't contain a path"));
    let mut no_image = Bucket::new(tr!(ko: "찾지 못한 그림 파일(media/ 에 없거나 jpg, png, gif, webp, bmp 가 아님)", en: "Image files not found (not in media/, or not jpg, png, gif, webp, bmp)"));
    let mut media: BTreeMap<String, Option<Media>> = BTreeMap::new();
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    let (mut refs, mut items, mut written) = (0usize, 0usize, 0usize);
    for (n, line) in json_lines::<Entry>(data) {
        let Some(e) = line else {
            bad_json.add(line_no(n));
            continue;
        };
        if e.key.trim().is_empty() || e.title.trim().is_empty() {
            no_title.add(line_no(n));
            continue;
        }
        if !seen.insert(e.key.clone()) {
            dup.add(format!("{}: {}", line_no(n), e.key));
            continue;
        }
        if e.body.trim().is_empty() {
            empty.add(e.key.clone());
        }
        for l in links(&e.body) {
            if let Some(r) = l.strip_prefix("ref:") {
                refs += 1;
                if !book && !parse_usfm_range(r).is_some_and(|(a, b)| a.in_basis() && b.in_basis()) {
                    bad_link.add(format!("{}: {r}", e.key));
                }
            } else {
                items += 1;
            }
        }
        for name in images(&e.body) {
            if !media_name_ok(&name) {
                bad_name.add(format!("{}: {name}", e.key));
                continue;
            }
            let found = media.entry(name.clone()).or_insert_with(|| {
                let path = dir.join("media").join(&name);
                let mime = image_mime(&name).filter(|_| path.is_file())?;
                Some(Media { name: name.clone(), mime, path })
            });
            if found.is_none() {
                no_image.add(format!("{}: {name}", e.key));
            }
        }
        written += mentions(&e.body).1;
        entries.push(e);
    }
    let media: Vec<Media> = media.into_values().flatten().collect();
    bad_json.flush(&mut rep.errors);
    no_title.flush(&mut rep.errors);
    dup.flush(&mut rep.errors);
    bad_name.flush(&mut rep.errors);
    empty.flush(&mut rep.warnings);
    bad_link.flush(&mut rep.warnings);
    no_image.flush(&mut rep.warnings);
    let (title, id, ne, nm) = (&manifest.title, &manifest.id, entries.len(), media.len());
    rep.notes.push(tr!(
        ko: "{title} ({id}): 항목 {ne}개, 성구 링크 {refs}개, 다른 항목 링크 {items}개, 그림 {nm}개",
        en: "{title} ({id}): {ne} entries, {refs} reference links, {items} links to other entries, {nm} images"
    ));
    if book {
        rep.notes.push(tr!(
            ko: "서재의 책: 성경과 잇지 않아요(글 속 성구를 색인에 넣지 않고, 절 연구에 나오지 않아요)",
            en: "A library book: not linked to the Bible (references in the text aren't indexed and don't show in verse study)"
        ));
    } else {
        rep.notes.push(tr!(ko: "글 속 성구 표기 {written}개(성구 색인에 넣음)", en: "{written} references written in the text (added to the reference index)"));
    }
    if !dict {
        let groups: HashSet<&str> = entries.iter().map(|e| e.group.as_str()).filter(|g| !g.is_empty()).collect();
        let none = entries.iter().filter(|e| e.group.is_empty()).count();
        let ng = groups.len();
        rep.notes.push(tr!(ko: "묶음 {ng}개, 묶음 없는 글 {none}개", en: "{ng} groups, {none} entries without a group"));
    }
    Contents { entries, media, ..Contents::default() }
}
