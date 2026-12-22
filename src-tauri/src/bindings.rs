//! 화면의 형(src/types.ts)을 명령이 주고받는 Rust 형에서 만든다. 손으로 고치지 않는다.
//! `npm run check` 의 Rust 테스트가 견주고, 다르면 새로 쓴 뒤 실패한다(다시 돌리면 통과한다).

use crate::{collect, entries, fetch, keep, search, shelf, views, Startup};
use scriptura_library::notes;
use std::any::TypeId;
use std::collections::{BTreeMap, HashSet};
use ts_rs::{Config, TypeVisitor, TS};

const HEAD: &str = "// 명령이 주고받는 형. Rust 에서 만든다(src-tauri/src/bindings.rs). 고치지 않는다: Rust 의 형을 고치고 npm run check\n";

struct Types {
    cfg: Config,
    seen: HashSet<TypeId>,
    /// 이름 → 선언(이름 차례로 쓴다)
    out: BTreeMap<String, String>,
}

impl TypeVisitor for Types {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if !self.seen.insert(TypeId::of::<T>()) {
            return;
        }
        // 우리가 만든 형만 선언이 있다(숫자, 목록 등은 없다)
        if T::output_path().is_some() {
            let docs = T::docs().unwrap_or_default().replace("/**\n * ", "/** ").replace("\n */", " */");
            // 칸의 설명은 그 칸 바로 앞 줄에
            let decl = T::decl(&self.cfg).replace(" \n/**\n * ", "\n  /** ").replace("\n */\n", " */\n  ");
            let name = T::ident(&self.cfg);
            let before = self.out.insert(name.clone(), format!("{docs}export {decl}"));
            assert!(before.is_none(), "이름이 같은 형이 둘: {name}");
        }
        T::visit_dependencies(self);
        T::visit_generics(self);
    }
}

#[test]
fn types_file_is_up_to_date() {
    // 절 ID, 시각(밀리초), 바이트 수는 모두 2^53 안이라 number 로 정확하다
    let mut t = Types { cfg: Config::new().with_large_int("number"), seen: HashSet::new(), out: BTreeMap::new() };
    // 명령이 받거나 돌려주는 형과 이벤트. 그 안의 형은 저절로 따라온다
    t.visit::<Startup>();
    t.visit::<shelf::BookView>();
    t.visit::<shelf::ImportCheck>();
    t.visit::<views::Resolved>();
    t.visit::<views::LibraryView>();
    t.visit::<views::ChapterView>();
    t.visit::<views::VerseView>();
    t.visit::<views::PeekView>();
    t.visit::<views::IntroView>();
    t.visit::<views::SearchView>();
    t.visit::<search::DocSearchView>();
    t.visit::<search::WordStudy>();
    t.visit::<entries::StrongLine>();
    t.visit::<entries::EntryList>();
    t.visit::<entries::ReadView>();
    t.visit::<notes::NoteRec>();
    t.visit::<notes::NoteLine>();
    t.visit::<keep::KeepInfo>();
    t.visit::<keep::BackupLine>();
    t.visit::<keep::Unsaved>();
    t.visit::<collect::CollectState>();
    t.visit::<collect::Added>();
    t.visit::<collect::AddReq>();
    t.visit::<collect::CItemView>();
    t.visit::<fetch::CatalogLine>();
    t.visit::<fetch::Progress<'static>>();

    let text = format!("{HEAD}\n{}", t.out.into_values().map(|d| format!("{d}\n")).collect::<Vec<_>>().join("\n"));
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/types.ts");
    if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
        std::fs::write(&file, text).unwrap();
        panic!("src/types.ts 를 새로 썼어요. 화면 타입 검사를 다시 돌리세요");
    }
}
