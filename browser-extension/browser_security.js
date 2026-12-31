/* Shared permission and pairing rules. No user secret is persisted here. */
(() => {
  const GRANT_KEY = "maam_explicit_site_grants_v1";
  const GEMINI = "https://gemini.google.com/*";

  function sitePattern(raw) {
    try {
      const u = new URL(String(raw || ""));
      if (!["https:", "http:"].includes(u.protocol) || u.username || u.password) return null;
      const host = u.hostname.toLowerCase();
      // Browser automation must not grant the bridge itself or special
      // loopback/link-local addresses, even if Chrome gives a host permission.
      if (!/^[a-z0-9.-]+$/.test(host) || host === "localhost" || host.endsWith(".localhost") ||
          host === "0.0.0.0" || host.startsWith("127.") ||
          host.startsWith("169.254.") || host.startsWith("[") || host === "localhost.") return null;
      return `${u.protocol}//${host}/*`;
    } catch { return null; }
  }

  async function granted(pattern) {
    if (!pattern || sitePattern(pattern) !== pattern) return false;
    const saved = await chrome.storage.local.get(GRANT_KEY);
    const explicit = Array.isArray(saved?.[GRANT_KEY]) ? saved[GRANT_KEY] : [];
    return explicit.includes(pattern) && Boolean(await chrome.permissions.contains({ origins: [pattern] }));
  }

  async function rememberGrant(pattern, enabled) {
    if (!pattern || sitePattern(pattern) !== pattern) throw new Error("Invalid site permission");
    const saved = await chrome.storage.local.get(GRANT_KEY);
    const list = new Set(Array.isArray(saved?.[GRANT_KEY]) ? saved[GRANT_KEY] : []);
    if (enabled) list.add(pattern);
    else list.delete(pattern);
    await chrome.storage.local.set({ [GRANT_KEY]: Array.from(list).filter((p) => sitePattern(p) === p) });
  }

  function trustedSender(sender, runtimeId, sidepanelUrl, isOverlay, controlled) {
    if (!sender || sender.id !== runtimeId) return false;
    if (isOverlay) {
      if (sender.frameId !== 0 || !Number.isInteger(sender.tab?.id) || !controlled.has(sender.tab.id)) return false;
      const a = sitePattern(sender.url), b = sitePattern(sender.tab.url);
      return Boolean(a && a === b);
    }
    // Only the packaged side panel may access bridge state, configuration,
    // approvals and page requests. A content script is never a privileged UI.
    return !sender.tab && sender.url === sidepanelUrl;
  }

  function isHex64(value) { return typeof value === "string" && /^[0-9a-f]{64}$/.test(value); }
  function isPairToken(value) { return typeof value === "string" && /^[0-9a-f]{48}$/.test(value); }
  function hex(bytes) { return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join(""); }
  function nonce() { return hex(crypto.getRandomValues(new Uint8Array(32))); }
  function unhex(value) { return Uint8Array.from(value.match(/../g), (p) => Number.parseInt(p, 16)); }
  function pairingMessage(role, clientNonce, serverNonce) {
    return new TextEncoder().encode(`maam-browser-bridge-v1:${role}:${clientNonce}:${serverNonce}`);
  }
  async function pairingKey(token) {
    if (!isPairToken(token)) throw new Error("Invalid pair token");
    return crypto.subtle.importKey("raw", new TextEncoder().encode(token), { name: "HMAC", hash: "SHA-256" }, false, ["sign", "verify"]);
  }
  async function verifyServerAndProof(token, clientNonce, serverNonce, serverProof) {
    if (![clientNonce, serverNonce, serverProof].every(isHex64)) throw new Error("Invalid bridge challenge");
    const key = await pairingKey(token);
    const verified = await crypto.subtle.verify("HMAC", key, unhex(serverProof), pairingMessage("server", clientNonce, serverNonce));
    if (!verified) throw new Error("Invalid bridge server proof");
    return hex(new Uint8Array(await crypto.subtle.sign("HMAC", key, pairingMessage("client", clientNonce, serverNonce))));
  }

  // This helper is used by both the service worker and the bundled side panel.
  globalThis.MaamBrowserSecurity = { sitePattern, granted, rememberGrant, trustedSender, isPairToken, nonce, verifyServerAndProof, GEMINI };
})();
