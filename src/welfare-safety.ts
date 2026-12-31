// Welfare links are untrusted server content. Validate separately from HTML
// escaping: a quoted javascript/data/http URL is still not an acceptable link.
function parseWelfareHttpUrl(raw: unknown): URL | null {
  if (typeof raw !== "string" || /[\u0000-\u001f\u007f-\u009f\\]/u.test(raw)) return null;
  const clean = raw.trim();
  if (!/^https?:\/\//i.test(clean)) return null;
  try {
    const url = new URL(clean);
    if (!["https:", "http:"].includes(url.protocol) || !url.hostname || url.username || url.password) return null;
    return url;
  } catch {
    return null;
  }
}

export function safeWelfareExternalUrl(raw: unknown): string | null {
  const url = parseWelfareHttpUrl(raw);
  return url?.protocol === "https:" ? url.href : null;
}

// The backend remains authoritative. This duplicate UI guard prevents
// stale data from a removed/changed sync server or unnecessary IPC at startup.
export function configuredWelfareBase(provider: unknown, raw: unknown): string | null {
  if (provider !== "self_hosted") return null;
  const url = parseWelfareHttpUrl(raw);
  if (!url || url.href.includes("?") || url.href.includes("#")) return null;
  const host = url.hostname.toLowerCase().replace(/\.+$/, "");
  if (host === "diehao.top" || host.endsWith(".diehao.top") || host === "ldjx7.dpdns.org") return null;
  if (url.protocol !== "https:" && !["127.0.0.1", "localhost", "[::1]"].includes(url.hostname.toLowerCase())) return null;
  return url.href.replace(/\/+$/, "");
}
