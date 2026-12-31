import assert from "node:assert/strict";
import test from "node:test";
import fs from "node:fs";
import vm from "node:vm";
import ts from "typescript";

const source = fs.readFileSync(new URL("../src/welfare-safety.ts", import.meta.url), "utf8");
const code = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } }).outputText;
const exports = {};
vm.runInNewContext(code, { URL, exports });
const { safeWelfareExternalUrl, configuredWelfareBase } = exports;

test("welfare links accept only absolute HTTPS without userinfo or controls", () => {
  for (const unsafe of [null, undefined, {}, "javascript:alert(1)", "data:text/html,<script>alert(1)</script>",
    "http://host.example", "//host.example", "https://user:pw@host.example", "https://host.example/\nhttps://another.example",
    "https://host.example\\foo", "https:host.example", "https://host.example/\u0000"]) {
    assert.equal(safeWelfareExternalUrl(unsafe), null);
  }
  assert.equal(safeWelfareExternalUrl(" https://host.example/read?id=1 "), "https://host.example/read?id=1");
});

test("welfare stays disabled without a saved valid self-hosted sync server", () => {
  for (const [provider, url] of [["webdav", "https://example.test"], ["self_hosted", ""], ["self_hosted", undefined],
    ["self_hosted", "http://public.example"], ["self_hosted", "https://api.diehao.top"], ["self_hosted", "https://api.diehao.top."],
    ["self_hosted", "https://ldjx7.dpdns.org"], ["self_hosted", "https://user@host.example"],
    ["self_hosted", "https://host.example/?q=1"], ["self_hosted", "https://host.example/#"]]) {
    assert.equal(configuredWelfareBase(provider, url), null);
  }
  assert.equal(configuredWelfareBase("self_hosted", "https://self.example/api/"), "https://self.example/api");
  assert.equal(configuredWelfareBase("self_hosted", "http://127.0.0.1:8787/"), "http://127.0.0.1:8787");
});

test("announcement UI uses escaped text and guarded URL at every rendering and click path", () => {
  const main = fs.readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
  assert.match(main, /global-notice-text" title="\$\{escapeHtml\(title\)\}">\$\{escapeHtml\(title\)\}/);
  assert.match(main, /class="announcement-card-title">\$\{escapeHtml\(title\)\}/);
  assert.match(main, /class="announcement-card-body">\$\{escapeHtml\(body\)\}/);
  assert.match(main, /style="white-space:pre-wrap;">\$\{escapeHtml\(body\)\}/);
  assert.equal((main.match(/data-open-ann-url="\$\{escapeHtml\(actionUrl\)\}"/g) || []).length, 3);
  assert.match(main, /safeWelfareExternalUrl\(btn\.dataset\.openAnnUrl\)/);
  assert.match(main, /if \(url && currentWelfareBase\(\)\)/);
  assert.match(main, /if \(!scopeAtStart\) return/);
  assert.match(main, /scopeAtStart !== syncWelfareScope\(\)/);
});
