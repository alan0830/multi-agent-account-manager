import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const read = (name) => readFileSync(join(root, name), 'utf8');

test('injected protocol capture records only typed metadata, not bodies, URLs, frames or scripts', async () => {
  const source = read('src-tauri/src/session_manager/webview_scripts.rs');
  const script = source.match(/pub\(super\) const PROTOCOL_CAPTURE_INIT_JS: &str = r#"([\s\S]*?)"#;/)?.[1];
  assert.ok(script);
  const clicks = {};
  let responseCloneAttempted = false;
  let fetchCount = 0;
  class FakeXhr {
    listeners = {};
    status = 201;
    open() {}
    addEventListener(name, cb) { this.listeners[name] = cb; }
    send() { this.listeners.loadend?.(); }
  }
  class FakeWs {
    listeners = {};
    constructor(url) { this.url = url; }
    send() {}
    addEventListener(name, cb) { this.listeners[name] = cb; }
    receive(data) { this.listeners.message?.({ data }); }
  }
  const window = {
    __maamProtoCapture: true,
    WebSocket: FakeWs,
    fetch: async () => {
      fetchCount++;
      return {
        status: 204,
        clone() { responseCloneAttempted = true; throw new Error('fictional-opaque-secret'); },
        text() { responseCloneAttempted = true; throw new Error('fictional-opaque-secret'); },
      };
    },
  };
  window.top = window;
  const context = vm.createContext({
    window,
    location: new URL('https://example.invalid/?token=fictional-page-token'),
    document: { addEventListener(name, cb) { clicks[name] = cb; } },
    XMLHttpRequest: FakeXhr,
    URL,
  });
  vm.runInContext(script, context);
  await window.fetch('https://example.invalid/api/approval?auth=fictional-opaque-token', {
    method: 'POST',
    headers: { Cookie: 'fictional-cookie' },
    body: JSON.stringify({ unknown: 'fictional-passphrase', apiKey: 'fictional-key' }),
  });
  const xhr = new FakeXhr();
  xhr.open('PUT', 'https://example.invalid/upload?secret=fictional-url-secret');
  xhr.send('fictional-body');
  const ws = new window.WebSocket('wss://example.invalid/chat?secret=fictional-socket-secret');
  ws.send('fictional-frame-with-secret');
  ws.receive('fictional-reply-secret');
  clicks.click({ target: { closest() { return { innerText: 'Allow fictional-label-secret' }; } } });
  window.__maamScanCaptureScripts();
  assert.equal(fetchCount, 1, 'script scan must not issue requests');
  assert.equal(responseCloneAttempted, false, 'capture must not read response bodies');
  assert.equal(window.__maamProtoScriptHints.length, 0);
  assert.equal(window.__maamProtoScripts.length, 0);
  const serialized = JSON.stringify(window.__maamProtoCaptureLogs);
  assert.doesNotMatch(serialized, /fictional-|example\.invalid|token=|auth=/);
  const logs = JSON.parse(serialized);
  assert.deepEqual(logs, [
    {kind:'fetch',method:'POST',route:'approval',status:204},
    {kind:'xhr',method:'PUT',route:'upload',status:201},
    {kind:'ws_send',method:null,route:'other',status:null},
    {kind:'ws_recv',method:null,route:'other',status:null},
    {kind:'ui_click',method:null,route:'approval',status:null},
  ]);
});

test('app-owned runtime stderr sites use the metadata-only wrapper', () => {
  const srcDir = join(root, 'src-tauri/src');
  const files = [];
  const walk = (dir) => {
    for (const item of readdirSync(dir, { withFileTypes: true })) {
      if (item.isDirectory()) walk(join(dir, item.name));
      else if (item.name.endsWith('.rs')) files.push(join(dir, item.name));
    }
  };
  walk(srcDir);
  for (const file of files) {
    const source = readFileSync(file, 'utf8');
    const direct = source.match(/(?<![\w])(?:eprintln|println|dbg)!\s*\(/g) || [];
    if (file.endsWith('observability.rs')) {
      assert.equal(direct.length, 2, 'stderr may only write template and static panic notice');
      assert.match(source, /eprintln!\("\[\{\}\] \{\}", module_path!\(\), \$template\)/);
      assert.match(source, /eprintln!\("\[PANIC\] runtime panic; payload omitted"\)/);
    } else {
      assert.equal(direct.length, 0, `unwrapped runtime print: ${file.slice(root.length)}`);
    }
  }
});

test('runtime exports project untrusted data instead of saving a raw capture or frontend log', () => {
  const obs = read('src-tauri/src/observability.rs');
  const lib = read('src-tauri/src/lib.rs');
  const lifecycle = read('src-tauri/src/session_manager/webview_lifecycle.rs');
  const capture = read('src-tauri/src/session_manager/notes_desktop_tools.rs');
  assert.match(obs, /LOG_FILE_NAME: &str = "diagnostics-v2\.log"/);
  assert.match(obs, /protocol_capture_metadata/);
  assert.match(lib, /fn record_client_diagnostic_log[\s\S]{0,300}log_frontend_event/);
  const page = lifecycle.match(/pub\(super\) async fn record_page_error_diag[\s\S]*?\n  }/)?.[0];
  assert.ok(page);
  assert.doesNotMatch(page, /write_all|OpenOptions|page_error_diag\.log/);
  const exported = capture.match(/pub async fn export_protocol_capture[\s\S]*?pub async fn reload_account/)?.[0];
  assert.ok(exported);
  assert.match(exported, /protocol_capture_metadata\(&parsed\)/);
  assert.match(exported, /protocol-capture-v2\.json/);
  assert.doesNotMatch(exported, /"raw": raw|"alias": alias|"uuid": key\.uuid|"capture": parsed/);
});
