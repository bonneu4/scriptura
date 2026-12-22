// 명령을 부르는 곳. 명령의 뜻은 src-tauri/src 의 같은 이름 함수에 있다. 명령을 더하면 Commands 표에도 더한다.
// 주고받는 값의 형(types.ts)은 Rust 에서 만든다. 화면에서 자주 쓰는 것은 짧은 이름으로 내보낸다.

import { invoke, type InvokeArgs } from '@tauri-apps/api/core';
import type {
  Added, AddReq, BackupLine, BookView as Book, CatalogLine, ChapterView, CItemView as CItem, CollectState, DocSearchView, EntryList, EntryView,
  ImportCheck, IntroView, KeepInfo, LibraryView, NoteLine, NoteRec, PeekView, ReadView, Resolved, SearchView, Startup, StrongLine, Unsaved,
  VerseView, WordStudy,
} from './types';

export type * from './types';
export type { BookView as Book, CItemView as CItem, MentionItem as Mention, ShelfItem as Info } from './types';

type Cmd<A, R> = { args: A; ret: R };
type BookCh = { book: number; chapter: number };

export interface Commands {
  // 자료 서가와 성구
  books: Cmd<void, Book[]>;
  resolve: Cmd<{ input: string }, Resolved>;
  library: Cmd<void, LibraryView>;
  reload_library: Cmd<void, LibraryView>;
  shelf_set: Cmd<{ order: string[]; off: string[]; shelf: Record<string, string>; arranged: boolean; hue: Record<string, string> }, LibraryView>;
  shelf_delete: Cmd<{ id: string }, LibraryView>;
  import_check: Cmd<{ dir: string }, ImportCheck>;
  import_run: Cmd<{ dir: string; confirm: boolean; replace: boolean }, LibraryView>;
  startup: Cmd<void, Startup>;
  /** 바뀌었으면 true */
  set_lang: Cmd<{ lang: 'ko' | 'en' }, boolean>;
  // 자료 받기(인터넷). null = 그만둠
  catalog: Cmd<void, CatalogLine[]>;
  fetch_start: Cmd<{ id: string; replace: boolean }, LibraryView | null>;
  fetch_cancel: Cmd<void, void>;
  // 본문과 연구
  chapter: Cmd<BookCh & { ids: string[]; hl: string | null; words: boolean }, ChapterView>;
  verse: Cmd<{ anchor: number; hl: string | null }, VerseView>;
  comment_verses: Cmd<BookCh, number[]>;
  note_item: Cmd<{ id: string; note: number; hl: string | null }, IntroView | null>;
  intro: Cmd<{ id: string; book: number; part: string; hl: string | null }, IntroView | null>;
  peek: Cmd<{ id: string; from: number; to: number }, PeekView>;
  search: Cmd<{ query: string; id: string; scope: string }, SearchView>;
  search_docs: Cmd<{ query: string; id: string | null; offset: number }, DocSearchView>;
  /** gloss = [역본 ID, 번역어] 로 거르기, version = 용례마다 절 본문을 붙일 역본, all = offset 부터 남은 용례 모두 */
  word_study: Cmd<{ strong: string; book: number | null; gloss: [string, string] | null; version: string | null; offset: number; all: boolean }, WordStudy>;
  // 사전·문헌·서재
  lookup: Cmd<{ key: string }, EntryView[]>;
  strong_find: Cmd<{ query: string }, StrongLine[]>;
  entry: Cmd<{ id: string; key: string; hl: string | null }, EntryView | null>;
  toc: Cmd<{ id: string; query: string; group: string; offset: number }, EntryList>;
  toc_groups: Cmd<{ id: string }, [string, number][]>;
  toc_read: Cmd<{ id: string; key: string }, ReadView | null>;
  media: Cmd<{ id: string; name: string }, ArrayBuffer>;
  // 노트와 보관
  note_get: Cmd<{ target: string }, NoteRec | null>;
  note_save: Cmd<{ target: string; label: string; body: string }, NoteRec | null>;
  note_list: Cmd<{ query: string }, NoteLine[]>;
  note_count: Cmd<void, number>;
  note_verses: Cmd<BookCh, number[]>;
  note_items: Cmd<{ id: string }, string[]>;
  note_file: Cmd<void, string>;
  note_tags: Cmd<void, [string, number][]>;
  keep_get: Cmd<void, KeepInfo>;
  keep_set: Cmd<{ dir: string }, KeepInfo>;
  note_export: Cmd<{ stamp: string; when: string }, string>;
  user_backup: Cmd<{ stamp: string; auto: boolean }, string | null>;
  keep_open: Cmd<{ backup: boolean }, void>;
  backup_list: Cmd<void, BackupLine[]>;
  user_restore: Cmd<{ name: string; stamp: string }, number>;
  log_write: Cmd<{ level: string; msg: string }, void>;
  note_rescue: Cmd<{ items: Unsaved[]; stamp: string; when: string }, string>;
  // 자료 모음
  collect_list: Cmd<void, CollectState>;
  collect_open: Cmd<{ id: number }, CollectState>;
  collect_new: Cmd<{ title: string }, CollectState>;
  collect_rename: Cmd<{ id: number; title: string }, CollectState>;
  collect_delete: Cmd<{ id: number }, CollectState>;
  collect_add: Cmd<{ req: AddReq }, Added>;
  collect_items: Cmd<{ id: number }, CItem[]>;
  collect_place: Cmd<{ item: number; to: number }, void>;
  collect_remove: Cmd<{ item: number }, void>;
  collect_memo: Cmd<{ item: number; body: string }, void>;
  collect_markdown: Cmd<{ id: number; when: string }, string>;
  collect_export: Cmd<{ id: number; stamp: string; when: string }, string>;
}

export function call<K extends keyof Commands>(cmd: K, ...args: Commands[K]['args'] extends void ? [] : [Commands[K]['args']]): Promise<Commands[K]['ret']> {
  return invoke<Commands[K]['ret']>(cmd, args[0] as InvokeArgs | undefined);
}
