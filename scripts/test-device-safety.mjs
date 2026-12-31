import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
const read = file => fs.readFileSync(new URL("../" + file, import.meta.url), "utf8");

test("automatic approvals and switching are off by default, not imported as remote permissions", () => {
  const storage = read("src-tauri/src/storage.rs");
  const sync = read("src-tauri/src/session_manager/cloud_sync.rs");
  assert.match(storage, /auto_approve: false/);
  assert.match(storage, /muse_video_auto_switch_enabled: false/);
  for (const key of ["auto_approve", "muse_video_auto_switch_enabled", "muse_video_switch_scope", "muse_video_switch_group", "muse_video_cooldown_hours", "muse_video_max_switches"]) {
    assert.match(sync, new RegExp("\\b" + key + ": None,"));
    assert.doesNotMatch(sync, new RegExp("\\bprefs\\." + key + "\\b"), key + " must not be imported");
  }
});

test("security warnings are visible and linked to their toggles; strong passphrases are recommended without breaking legacy import", () => {
  const main = read("src/main.ts");
  const zh = read("src/locales/zh-TW.ts");
  assert.match(main, /aria-describedby="automation-approval-risk"/);
  assert.match(main, /id="automation-approval-risk" role="note"/);
  assert.match(main, /aria-describedby="automation-switch-risk"/);
  assert.match(main, /id="automation-switch-risk" role="note"/);
  assert.match(zh, /風險警告：預設關閉。開啟會自動允許部分工具授權/);
  assert.match(zh, /風險警告：預設關閉。開啟後，同一內容可能傳送給備用帳號/);
  assert.match(zh, /建議使用至少 16 個隨機字元/);
  assert.match(read("src-tauri/src/sync_bundle.rs"), /trimmed\.chars\(\)\.count\(\) < 4/);
});

test("persisted prompt content is inserted as stored rather than translated on interface change", () => {
  const main = read("src/main.ts");
  assert.match(main, /val\.slice\(0, activeStart\) \+ picked\.content \+ val\.slice\(cursor\)/);
  assert.match(main, /function getDefaultBroadcastPrompt\(\): string \{\s*return t\("你好"\)/);
});
