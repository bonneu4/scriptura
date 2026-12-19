// 화면 개발 서버. Tauri 가 1420 번 포트를 보고 창을 연다(src-tauri/tauri.conf.json 의 devUrl).
// 화면 시험(src/**/*.test.ts)은 vitest 로 돌린다. 브라우저 대신 happy-dom 을 쓴다.
import { defineConfig } from 'vitest/config';

export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/src-tauri/**', '**/target/**'] } },
  build: { target: 'es2022', outDir: 'dist', emptyOutDir: true },
  test: { environment: 'happy-dom', include: ['src/**/*.test.ts'], restoreMocks: true },
});
