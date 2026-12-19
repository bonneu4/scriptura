// 도구들이 쓰는 경로(운영체제마다). 앱(Rust, dirs 꾸러미)과 같은 자리를 가리킨다.
//   appData()      Windows %APPDATA%, macOS ~/Library/Application Support, Linux $XDG_DATA_HOME 또는 ~/.local/share
//   userFile()     사용자 데이터 파일(SCRIPTURA_USER, 없으면 <appData>/app.scriptura.desktop/user.db)
//   libraryDir()   자료 서가(SCRIPTURA_LIBRARY, 없으면 <appData>/app.scriptura.desktop/library)
//   documentsDir() 문서 폴더(Windows 는 OneDrive 로 옮긴 자리도 따른다, Linux 는 xdg-user-dir)
//   keepDir()      보관 폴더(SCRIPTURA_KEEP, 앱 설정 keep_dir, 문서/Scriptura 의 차례: 앱과 같다)

import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export function appData() {
  if (process.platform === 'win32') return process.env.APPDATA || join(homedir(), 'AppData', 'Roaming');
  if (process.platform === 'darwin') return join(homedir(), 'Library', 'Application Support');
  return process.env.XDG_DATA_HOME || join(homedir(), '.local', 'share');
}

export const userFile = () => process.env.SCRIPTURA_USER || join(appData(), 'app.scriptura.desktop', 'user.db');
export const libraryDir = () => process.env.SCRIPTURA_LIBRARY || join(appData(), 'app.scriptura.desktop', 'library');

/** 변환 자료: SCRIPTURA_DATA, 없으면 저장소 옆 ../source/Scriptura-data/data, 그것도 없으면 저장소의 data */
export function dataDir() {
  if (process.env.SCRIPTURA_DATA) return process.env.SCRIPTURA_DATA;
  const root = join(dirname(fileURLToPath(import.meta.url)), '..');
  const beside = join(root, '..', 'source', 'Scriptura-data', 'data');
  return existsSync(beside) ? beside : join(root, 'data');
}

export function documentsDir() {
  const ask = (cmd, args) => {
    try { return execFileSync(cmd, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim() || null; } catch { return null; }
  };
  if (process.platform === 'win32') {
    const p = ask('powershell', ['-NoProfile', '-Command', "[Console]::OutputEncoding=[Text.Encoding]::UTF8; [Environment]::GetFolderPath('MyDocuments')"]);
    if (p) return p;
  } else if (process.platform !== 'darwin') {
    const p = ask('xdg-user-dir', ['DOCUMENTS']);
    if (p && p !== homedir()) return p;
  }
  return join(homedir(), 'Documents');
}

/** 앱 설정의 보관 폴더(keep_dir). 사용자 데이터 파일을 읽기만 한다 */
async function keepSetting() {
  const file = userFile();
  if (!existsSync(file)) return null;
  try {
    const { DatabaseSync } = await import('node:sqlite');
    const db = new DatabaseSync(file, { readOnly: true });
    const row = db.prepare("SELECT v FROM setting WHERE k = 'keep_dir'").get();
    db.close();
    return row?.v?.trim() || null;
  } catch {
    return null;
  }
}

export async function keepDir() {
  return process.env.SCRIPTURA_KEEP || (await keepSetting()) || join(documentsDir(), 'Scriptura');
}
