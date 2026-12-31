import assert from "node:assert/strict";
import { createHmac, webcrypto } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const read = (file) => fs.readFileSync(path.join(root, file), "utf8");
const manifest = JSON.parse(read("browser-extension/manifest.json"));

function helper() {
  const local = new Map();
  const browserPermissions = new Set();
  const ctx = vm.createContext({
    URL, TextEncoder, Uint8Array, crypto: webcrypto,
    chrome: {
      permissions: { contains: async ({ origins }) => origins.every((p) => browserPermissions.has(p) || browserPermissions.has("https://*/*")) },
      storage: { local: {
        get: async (k) => ({ [k]: local.get(k) }),
        set: async (data) => { for (const [k, v] of Object.entries(data)) local.set(k, v); },
      } },
    },
  });
  vm.runInContext(read("browser-extension/browser_security.js"), ctx);
  return { api: ctx.MaamBrowserSecurity, browserPermissions, local };
}

test("manifest grants only the local bridge, disables debugger, and declares optional per-site access", () => {
  assert.deepEqual(manifest.host_permissions, ["http://127.0.0.1/*"]);
  assert.deepEqual(manifest.optional_host_permissions, ["http://*/*", "https://*/*"]);
  assert.ok(!manifest.permissions.includes("debugger"));
  assert.ok(!manifest.permissions.includes("tabs"));
  assert.ok(!manifest.permissions.includes("webNavigation"));
  assert.ok(!manifest.permissions.includes("cookies"));
  assert.deepEqual(manifest.optional_permissions, ["cookies"]);
  const background = read("browser-extension/background.js");
  assert.doesNotMatch(background, /chrome\.debugger|cdp_engine\.js/);
  assert.doesNotMatch(background, /permissions\.request/); // only a side-panel click can ask
  assert.match(read("browser-extension/sidepanel.js"), /chrome\.permissions\.request\(\{ origins: \[pattern\],/);
  assert.match(background, /await requireSiteGrant\(tab\.url\)/);
  assert.match(background, /await requireSiteGrant\(targetUrl\)/);
  assert.match(background, /location\.origin !== origin/);
  assert.match(background, /if \(!await security\.granted\(security\.sitePattern\(t\.url\)\)\) continue/);
  assert.match(background, /geminiLoginTabs\.has\(tabId\)/);
  assert.match(background, /url: "https:\/\/gemini\.google\.com\/"/);
});

test("optional grant must be narrow, explicit and actually present in the browser", async () => {
  const { api, browserPermissions } = helper();
  const site = api.sitePattern("https://example.invalid:8443/a?search=fake");
  assert.equal(site, "https://example.invalid/*");
  for (const bad of ["https://*/*", "https://*.example.invalid/", "file:///secret",
    "http://127.0.0.1:17865/health", "https://user:fake@example.invalid/",
    "http://169.254.169.254/", "http://localhost/"]) {
    assert.equal(api.sitePattern(bad), null, bad);
  }
  assert.equal(await api.granted(site), false);
  browserPermissions.add("https://*/*"); // previously broad Chrome grant
  assert.equal(await api.granted(site), false, "old broad grant must not authorize");
  await api.rememberGrant(site, true);
  assert.equal(await api.granted(site), true);
  assert.equal(await api.granted("https://other.invalid/*"), false);
  await api.rememberGrant(site, false);
  assert.equal(await api.granted(site), false);
  await api.rememberGrant(site, true);
  browserPermissions.clear();
  assert.equal(await api.granted(site), false, "browser-revoked grant must not authorize");
});

test("privileged messages must originate in the packaged panel, overlays only in tracked authorized tabs", () => {
  const { api } = helper();
  const id = "abcdefghijklmnopabcdefghijklmnop";
  const url = "chrome-extension://" + id + "/sidepanel.html";
  const controlled = new Set([43]);
  assert.equal(api.trustedSender({ id, url }, id, url, false, controlled), true);
  assert.equal(api.trustedSender({}, id, url, false, controlled), false);
  assert.equal(api.trustedSender({ id, url: url + "?spoof" }, id, url, false, controlled), false);
  assert.equal(api.trustedSender({ id, url, tab: { id: 43 } }, id, url, false, controlled), false);
  const tab = { id: 43, url: "https://example.invalid/" };
  assert.equal(api.trustedSender({ id, url: tab.url, tab, frameId: 0 }, id, url, true, controlled), true);
  assert.equal(api.trustedSender({ id, url: tab.url, tab, frameId: 1 }, id, url, true, controlled), false);
  assert.equal(api.trustedSender({ id, url: "https://other.invalid/", tab, frameId: 0 }, id, url, true, controlled), false);
  assert.equal(api.trustedSender({ id, url: tab.url, tab: { ...tab, id: 44 }, frameId: 0 }, id, url, true, controlled), false);
});

test("mutual pairing uses nonce-bound proofs; no client bearer-token broadcast or saved profile token", async () => {
  const { api } = helper();
  const fakeKey = "ab".repeat(24);
  const cNonce = "01".repeat(32);
  const sNonce = "02".repeat(32);
  const proof = (role, key=fakeKey, n=sNonce) =>
    createHmac("sha256", key).update(`maam-browser-bridge-v1:${role}:${cNonce}:${n}`).digest("hex");
  assert.equal(await api.verifyServerAndProof(fakeKey, cNonce, sNonce, proof("server")), proof("client"));
  await assert.rejects(api.verifyServerAndProof(fakeKey, cNonce, sNonce, proof("client")));
  await assert.rejects(api.verifyServerAndProof("ff".repeat(24), cNonce, sNonce, proof("server")));
  await assert.rejects(api.verifyServerAndProof(fakeKey, cNonce, "03".repeat(32), proof("server")));
  assert.match(api.nonce(), /^[0-9a-f]{64}$/);
  const bg = read("browser-extension/background.js");
  assert.doesNotMatch(bg, /type: "auth",|token: currentConfig\.token|config: currentConfig/);
  assert.match(bg, /chrome\.storage\.session\.set\(\{ \[SESSION_TOKEN_KEY\]: token \}\)/);
  assert.match(bg, /chrome\.storage\.local\.set\(\{ \[STORAGE_CONFIG_KEY\]: \{ port: cfg\.port \} \}\)/);
  assert.match(bg, /authChallenge\?\.verified/);
  assert.match(bg, /if \(connectionStatus !== "connected"\) return/);
});
