import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import vm from "node:vm";
import ts from "typescript";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const read = (file) => fs.readFileSync(path.join(root, file), "utf8");
const ast = (file) => ts.createSourceFile(file, read(file), ts.ScriptTarget.Latest, true);
const modules = ["src/main.ts", "src/account-alias.ts", "src/proxy_geo.ts", "src/liquid_glass.ts", "src/features/groupChat/streamMarkdown.ts", "src/extensions/index.ts"];

function loadLocale(systemLanguage, savedLanguage) {
  const store = new Map();
  if (savedLanguage !== undefined) store.set("maam_language", savedLanguage);
  const document = { documentElement: { lang: "" }, title: "" };
  const context = vm.createContext({
    document,
    navigator: { language: systemLanguage, languages: [systemLanguage] },
    localStorage: {
      getItem(key) { return store.get(key) ?? null; },
      setItem(key, value) { store.set(key, value); },
    },
  });
  const cache = new Map();
  function load(file) {
    if (cache.has(file)) return cache.get(file);
    const module = { exports: {} };
    cache.set(file, module.exports);
    const compiled = ts.transpileModule(read(file), {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
    }).outputText;
    const importer = (name) => load(path.posix.normalize(path.posix.join(path.posix.dirname(file), name) + ".ts"));
    const execute = vm.runInContext(`(function(require, exports, module) { ${compiled}\n})`, context);
    execute(importer, module.exports, module);
    return module.exports;
  }
  return { ...load("src/i18n.ts"), load, document, store };
}

function stringKeys(file, variable) {
  const tree = ast(file);
  const keys = [];
  function visit(node) {
    if (ts.isVariableDeclaration(node) && ts.isIdentifier(node.name) && node.name.text === variable) {
      let value = node.initializer;
      if (ts.isAsExpression(value)) value = value.expression;
      assert.ok(ts.isObjectLiteralExpression(value), variable);
      for (const property of value.properties) {
        if (ts.isPropertyAssignment(property) && (ts.isIdentifier(property.name) || ts.isStringLiteral(property.name))) keys.push(property.name.text);
      }
    }
    ts.forEachChild(node, visit);
  }
  visit(tree);
  assert.ok(keys.length > 0, variable);
  return keys;
}

function literalTranslationKeys(file) {
  const keys = [];
  function collect(node) {
    if (ts.isStringLiteralLike(node)) {
      if (/\p{Script=Han}/u.test(node.text)) keys.push(node.text);
    } else if (ts.isConditionalExpression(node)) {
      collect(node.whenTrue);
      collect(node.whenFalse);
    } else if (ts.isBinaryExpression(node) && [ts.SyntaxKind.BarBarToken, ts.SyntaxKind.QuestionQuestionToken].includes(node.operatorToken.kind)) {
      collect(node.left);
      collect(node.right);
    }
  }
  function visit(node) {
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && ["t", "tHtml", "tBackend", "localizeTaiwan"].includes(node.expression.text) && node.arguments[0]) {
      collect(node.arguments[0]);
    }
    ts.forEachChild(node, visit);
  }
  visit(ast(file));
  return keys;
}

const tw = loadLocale("zh-TW");
const taiwanDictionary = tw.load("src/locales/zh-TW.ts").traditionalChineseTaiwan;
const placeholders = (s) => [...s.matchAll(/\{\d+\}/g)].map((m) => m[0]).sort();

test("Taiwan locale matches Traditional Chinese BCP47 tags, preserves English and Simplified Chinese", () => {
  for (const tag of ["zh-TW", "zh_TW.UTF-8", "zh-Hant", "zh-Hant-TW", "zh-HK", "zh-MO", "ZH-tw"]) {
    assert.equal(tw.resolveAppLanguage(tag), "zh-TW", tag);
  }
  for (const tag of ["zh", "zh-CN", "zh_Hans_CN", "zh-Hans-TW", "zh-SG"]) {
    assert.equal(tw.resolveAppLanguage(tag), "zh-CN", tag);
  }
  for (const tag of ["en-US", "ja", "ko", "", "zhx"]) assert.equal(tw.resolveAppLanguage(tag), "en", tag);
  assert.equal(tw.getLanguage(), "zh-TW");
  assert.equal(tw.document.documentElement.lang, "zh-TW");
  assert.equal(tw.document.title, "MAAM Taiwan");
});

test("user locale selection persists and updates the document", () => {
  const local = loadLocale("zh-TW", "en");
  assert.equal(local.getLanguage(), "en");
  local.setLanguage("zh-TW");
  assert.equal(local.store.get("maam_language"), "zh-TW");
  assert.equal(local.document.documentElement.lang, "zh-TW");
  assert.equal(local.t("设置"), "設定");
  local.setLanguage("zh-CN");
  assert.equal(local.t("设置"), "设置");
  local.setLanguage("en");
  assert.equal(local.t("设置"), "Settings");
});

test("all base dictionary, backend exact status and literal UI translation keys exist", () => {
  const keys = new Set([
    ...stringKeys("src/locales/en.ts", "english"),
    ...stringKeys("src/i18n.ts", "BACKEND_EXACT_EN"),
    ...modules.flatMap(literalTranslationKeys),
  ]);
  for (const key of keys) {
    assert.ok(Object.hasOwn(taiwanDictionary, key), `Missing zh-TW key: ${key}`);
  }
  for (const [source, translated] of Object.entries(taiwanDictionary)) {
    assert.deepEqual(placeholders(translated), placeholders(source), source);
  }
});

test("dynamic backend status patterns remain aligned with the English rules", () => {
  const rules = new Map();
  function visit(node) {
    if (ts.isVariableDeclaration(node) && ts.isIdentifier(node.name) && ["BACKEND_PATTERN_RULES", "BACKEND_PATTERN_RULES_TW"].includes(node.name.text)) {
      assert.ok(ts.isArrayLiteralExpression(node.initializer), node.name.text);
      rules.set(node.name.text, node.initializer.elements.map((entry) => entry.elements[0].getText()));
    }
    ts.forEachChild(node, visit);
  }
  visit(ast("src/i18n.ts"));
  assert.deepEqual(rules.get("BACKEND_PATTERN_RULES_TW"), rules.get("BACKEND_PATTERN_RULES"));
});

test("Taiwan strings, runtime substitutions and escaping leave user data intact", () => {
  assert.equal(tw.t("界面语言"), "介面語言");
  assert.equal(tw.t("新增 {0} 账号", "ChatGPT"), "新增 ChatGPT 帳號");
  assert.equal(tw.tBackend("正在同步额度…"), "正在同步額度…");
  assert.equal(tw.tBackend("约 5 小时 3 分 后重置"), "約 5 小時 3 分鐘後重設");
  assert.equal(tw.tBackend("已切换到话题：用户原文"), "已切換至主題：用户原文");
  assert.equal(tw.tBackend("用户自定义未知文本"), "用户自定义未知文本");
  assert.equal(tw.escapeHtml('<script>'), "&lt;script&gt;");
  assert.equal(tw.tHtml("新增 {0} 账号", tw.escapeHtml('<script>')), "新增 &lt;script&gt; 帳號");
  const geo = tw.load("src/proxy_geo.ts");
  assert.equal(geo.parseProxyGeo("TW · Taipei").regionZh, "臺灣");
  assert.equal(geo.parseProxyGeo("TW · Taipei").cityZh, "臺北");
  assert.equal(geo.getGeoFilterKey("TW"), "台湾", "stable filter key must remain unchanged");
  assert.equal(geo.formatIpPurityTierLabel("high_risk"), "高風險");
});

test("browser companion ships the same key set in zh-TW, zh-CN and English", () => {
  const tree = ast("browser-extension/sidepanel.js");
  let values;
  function visit(node) {
    if (ts.isVariableDeclaration(node) && node.name.getText(tree) === "I18N") {
      values = vm.runInNewContext("(" + node.initializer.getText(tree) + ")");
    }
    ts.forEachChild(node, visit);
  }
  visit(tree);
  assert.ok(values);
  assert.deepEqual(Object.keys(values["zh-TW"]).sort(), Object.keys(values.zh).sort());
  assert.deepEqual(Object.keys(values["zh-TW"]).sort(), Object.keys(values.en).sort());
  assert.ok(read("src-tauri/src/browser_bridge.rs").includes('_locales/zh_TW/messages.json'));

  const bg = ast("browser-extension/background.js");
  let translated = 0;
  function verifyBackground(node) {
    if (ts.isCallExpression(node) && node.expression.getText(bg) === "trBg") {
      assert.equal(node.arguments.length, 3, `Missing zh-TW background translation: ${node.getText(bg)}`);
      translated++;
    }
    ts.forEachChild(node, verifyBackground);
  }
  verifyBackground(bg);
  assert.ok(translated > 20);
});

test("account display name editor is translated, safely escaped and keeps originals unchanged", () => {
  const editor = tw.load("src/account-alias.ts");
  const account = {
    providerId: "muse",
    uuid: '00000000-0000-4000-8000-000000000001',
    alias: "舊備註",
    authState: "authenticated",
    proxyUrl: "sensitive proxy configuration",
    cookieDraft: "sensitive test value",
    timezone: "Asia/Taipei",
  };
  const normalized = (value) => JSON.parse(JSON.stringify(value));
  const old = structuredClone(account);
  const button = editor.renderAccountAliasEditButton(account, '<svg aria-hidden="true"></svg>', true);
  assert.match(button, /data-rename-alias="1"/);
  assert.match(button, /data-provider-id="muse"/);
  assert.match(button, /data-rename-uuid="00000000-0000-4000-8000-000000000001"/);
  assert.match(button, /aria-label="修改備註名稱"/);
  assert.match(button, /<span>修改備註名稱<\/span>/);
  const popup = editor.renderAccountAliasEditor("inline-modal", '舊備註"<test>', false);
  assert.match(popup, /id="modal-alias-input"/);
  assert.match(popup, /value="舊備註&quot;&lt;test&gt;"/);
  assert.match(popup, /不影響登入狀態、Cookie 或代理設定/);
  assert.doesNotMatch(popup, /modal-proxy-input|modal-cookie-input|modal-timezone-input/);
  assert.deepEqual(normalized(editor.prepareAccountAliasRename(account, " 新備註 ", account.alias)), {
    kind: "rename",
    args: { providerId: account.providerId, uuid: account.uuid, alias: "新備註" },
  });
  assert.deepEqual(normalized(editor.prepareAccountAliasRename(account, " 舊備註 ", account.alias)), { kind: "unchanged" });
  assert.deepEqual(normalized(editor.prepareAccountAliasRename(account, "已登入帳號", "已登入帳號")), { kind: "unchanged" });
  assert.deepEqual(normalized(editor.prepareAccountAliasRename(account, " ", account.alias)), { kind: "invalid", error: "備註名稱不能為空白" });
  assert.equal(editor.prepareAccountAliasRename(account, "字".repeat(61), account.alias).kind, "invalid");
  assert.equal(editor.prepareAccountAliasRename(account, "字".repeat(60), account.alias).kind, "rename");
  assert.deepEqual(account, old);
});

test("alias-only shortcuts are wired into the account rows, active header and isolated rename command", () => {
  const main = read("src/main.ts");
  assert.equal((main.match(/renderAccountAliasEditButton\(acc, ICON_EDIT\)/g) ?? []).length, 5);
  assert.match(main, /renderAccountAliasEditButton\(activeAcc, ICON_EDIT, true\)/);
  assert.match(main, /const aliasOnly = btn\.hasAttribute\("data-rename-alias"\)/);
  assert.match(main, /draft: aliasOnly \? originalAliasDisplay : acc\.autoAlias \? "" : acc\.alias/);
  assert.match(main, /modal\.kind === "rename" && modal\.aliasOnly/);
  assert.match(main, /callCommand\("rename_account", update\.args\)/);
  assert.match(main, /if \(!aliasOnly && pluginsBridge/);
});
