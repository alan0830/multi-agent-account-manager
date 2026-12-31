importScripts("browser_security.js");
const security = self.MaamBrowserSecurity;
const SESSION_TOKEN_KEY = "maam_bridge_token_session";
let authChallenge = null;
let authTimeout = null;
let geminiLoginTabs = new Set();


const DEFAULT_CONFIG = {
  port: 17865,
  token: "",
};

const STORAGE_CONFIG_KEY = "diehao_bridge_config";
const AUTO_RELOAD_KEY = "diehao_ext_auto_reload";
const DISMISSED_UPDATE_KEY = "diehao_ext_dismissed_ver";
const PANEL_LANG_KEY = "diehao_panel_lang";
const KEEPALIVE_ALARM = "diehao-bridge-keepalive";
const DNR_RULE_IDS = [101, 102, 103];

let currentLang = /^zh(?:[-_]|$)/i.test(
  (chrome.i18n?.getUILanguage?.() || navigator.language || "").trim()
)
  ? (/zh[-_](?:TW|HK|MO|Hant)/i.test(navigator.language || "") ? "zh-TW" : "zh")
  : "en";

function trBg(zh, en, tw) {
  return currentLang === "en" ? en : currentLang === "zh-TW" ? tw : zh;
}

void chrome.storage.local
  .get(PANEL_LANG_KEY)
  .then((res) => {
    const l = res?.[PANEL_LANG_KEY];
    if (l === "zh" || l === "zh-TW" || l === "en") {
      currentLang = l;
    }
  })
  .catch(() => {});

chrome.storage?.onChanged?.addListener((changes, areaName) => {
  if (areaName !== "local") return;
  const nextLang = changes?.[PANEL_LANG_KEY]?.newValue;
  if (nextLang === "zh" || nextLang === "zh-TW" || nextLang === "en") {
    currentLang = nextLang;
  }
});

let ws = null;
let connectSeq = 0;
let reconnectTimer = null;
let reconnectAttempt = 0;
let connectionStatus = "disconnected"; // disconnected | connecting | authenticating | connected | auth_failed
let lastError = "";
let currentConfig = { ...DEFAULT_CONFIG };
let accounts = [];
let activeTask = null;
let activeEngine = "";
let extensionUpdate = null;
let pendingReloadTimer = null;
let updatedBannerTimer = null;
let activeAgentTabId = null;
let takeoverPaused = false;
let controlledTabIds = new Set();
let dnrSyncQueue = Promise.resolve();
const cancelledTaskIds = new Set();
const pendingNoteRpc = new Map();

function callNoteRpc(payload, timeoutMs = 12000) {
  if (connectionStatus !== "connected") {
    return Promise.reject(
      new Error(trBg("尚未连接到本地叠号桌面端", "Not connected to Diehao Desktop", "尚未連線至本機 MAAM Taiwan 桌面端"))
    );
  }
  const requestId = `note_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      pendingNoteRpc.delete(requestId);
      reject(new Error(trBg("请求叠号笔记本超时", "Notebook request timed out", "MAAM Taiwan 筆記本請求逾時")));
    }, timeoutMs);
    pendingNoteRpc.set(requestId, { resolve, reject, timer });
    if (!sendWs({ ...payload, requestId })) {
      clearTimeout(timer);
      pendingNoteRpc.delete(requestId);
      reject(new Error(trBg("WebSocket 未连接", "WebSocket not connected", "WebSocket 未連線")));
    }
  });
}

function resolveNoteRpc(msg) {
  const rid = msg?.requestId;
  if (!rid || !pendingNoteRpc.has(rid)) return false;
  const entry = pendingNoteRpc.get(rid);
  pendingNoteRpc.delete(rid);
  clearTimeout(entry.timer);
  entry.resolve(msg);
  return true;
}

function markTaskCancelled(taskId) {
  if (!taskId) return;
  cancelledTaskIds.add(taskId);
  while (cancelledTaskIds.size > 20) {
    const oldest = cancelledTaskIds.values().next().value;
    cancelledTaskIds.delete(oldest);
  }
}

chrome.sidePanel?.setPanelBehavior?.({ openPanelOnActionClick: true }).catch(() => {});

function delay(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

// Keep the token in the extension's session-only trusted storage. Existing
// persisted bearer tokens are removed on migration, not silently reused.
async function loadConfig() {
  try {
    if (chrome.storage.local.setAccessLevel) {
      await chrome.storage.local.setAccessLevel({ accessLevel: "TRUSTED_CONTEXTS" });
    }
    if (chrome.storage.session?.setAccessLevel) {
      await chrome.storage.session.setAccessLevel({ accessLevel: "TRUSTED_CONTEXTS" });
    }
    const res = await chrome.storage.local.get(STORAGE_CONFIG_KEY);
    const saved = res?.[STORAGE_CONFIG_KEY];
    if (saved && Object.hasOwn(saved, "token")) {
      await chrome.storage.local.set({ [STORAGE_CONFIG_KEY]: { port: saved.port } });
    }
    const session = await chrome.storage.session.get(SESSION_TOKEN_KEY);
    currentConfig = {
      port: Number(saved?.port) >= 1024 && Number(saved?.port) <= 65535 ? Number(saved.port) : 17865,
      token: security.isPairToken(session?.[SESSION_TOKEN_KEY]) ? session[SESSION_TOKEN_KEY] : "",
    };
  } catch {
    currentConfig = { ...DEFAULT_CONFIG };
  }
  return currentConfig;
}

function publicConfig() {
  return { port: currentConfig.port, hasToken: Boolean(currentConfig.token) };
}

async function saveConfig(next) {
  const port = Number(next?.port);
  const token = typeof next?.token === "string" ? next.token.trim() : "";
  if (token && !security.isPairToken(token)) throw new Error(trBg("配对密钥格式无效", "Invalid pair token format", "配對金鑰格式無效"));
  const cfg = {
    port: Number.isInteger(port) && port >= 1024 && port <= 65535 ? port : 17865,
    token,
  };
  try {
    await chrome.storage.local.set({ [STORAGE_CONFIG_KEY]: { port: cfg.port } });
    if (token) await chrome.storage.session.set({ [SESSION_TOKEN_KEY]: token });
    else await chrome.storage.session.remove(SESSION_TOKEN_KEY);
    currentConfig = cfg;
  } catch {
    // Never keep a token in memory after failure to store/clear the session.
    currentConfig = { ...DEFAULT_CONFIG };
    await chrome.storage.session?.remove(SESSION_TOKEN_KEY).catch(() => {});
    const old = ws;
    ws = null;
    authChallenge = null;
    geminiLoginTabs.clear();
    accounts = [];
    if (old) old.close();
    connectionStatus = "disconnected";
    await cleanupAutomationSession();
    throw new Error(trBg("无法保存安全配对会话", "Unable to save secure pairing session", "無法儲存安全配對工作階段"));
  }
  return publicConfig();
}


function broadcastToUi(payload) {
  chrome.runtime.sendMessage(payload).catch(() => {});
}

function getCurrentExtensionVersion() {
  return String(chrome.runtime.getManifest?.()?.version || "0.2.0").trim();
}

function compareSemver(a, b) {
  const pa = String(a || "")
    .trim()
    .split(".")
    .map((x) => Number.parseInt(x, 10) || 0);
  const pb = String(b || "")
    .trim()
    .split(".")
    .map((x) => Number.parseInt(x, 10) || 0);
  const len = Math.max(pa.length, pb.length);
  for (let i = 0; i < len; i += 1) {
    const da = pa[i] || 0;
    const db = pb[i] || 0;
    if (da > db) return 1;
    if (da < db) return -1;
  }
  return 0;
}

function isTaskBusy() {
  return Boolean(
    activeTask &&
      (activeTask.status === "running" ||
        activeTask.status === "waiting_approval" ||
        activeTask.status === "waiting_user")
  );
}

async function performExtensionReload(targetVersion, currentVersion, manual = false) {
  if (pendingReloadTimer) {
    clearTimeout(pendingReloadTimer);
    pendingReloadTimer = null;
  }
  try {
    if (manual) {
      await chrome.storage.local.remove([AUTO_RELOAD_KEY, DISMISSED_UPDATE_KEY]);
    } else {
      await chrome.storage.local.remove(DISMISSED_UPDATE_KEY);
    }
    await chrome.storage.local.set({
      [AUTO_RELOAD_KEY]: {
        targetVersion,
        fromVersion: currentVersion,
        attemptedAt: Date.now(),
      },
    });
  } catch {}
  extensionUpdate = {
    status: "reloading",
    currentVersion,
    targetVersion,
  };
  broadcastState();
  if (reconnectTimer) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }
  setTimeout(() => {
    try {
      if (ws) {
        const prev = ws;
        ws = null;
        prev.close();
      }
    } catch {}
    try {
      chrome.runtime.reload();
    } catch {}
  }, 380);
}

async function handleBundledExtensionVersion(bundledVersion) {
  const target = String(bundledVersion || "").trim();
  if (!target) return;
  const current = getCurrentExtensionVersion();
  let saved = {};
  try {
    saved = await chrome.storage.local.get([AUTO_RELOAD_KEY, DISMISSED_UPDATE_KEY]);
  } catch {}
  const autoReload = saved?.[AUTO_RELOAD_KEY];
  const dismissedVer = saved?.[DISMISSED_UPDATE_KEY];

  if (compareSemver(target, current) <= 0) {
    if (autoReload && autoReload.targetVersion === current) {
      try {
        await chrome.storage.local.remove([AUTO_RELOAD_KEY, DISMISSED_UPDATE_KEY]);
      } catch {}
      extensionUpdate = {
        status: "updated",
        currentVersion: current,
        targetVersion: current,
      };
      broadcastState();
      if (updatedBannerTimer) clearTimeout(updatedBannerTimer);
      updatedBannerTimer = setTimeout(() => {
        updatedBannerTimer = null;
        if (extensionUpdate?.status === "updated") {
          extensionUpdate = null;
          broadcastState();
        }
      }, 6000);
    } else if (extensionUpdate && extensionUpdate.status !== "updated") {
      extensionUpdate = null;
      broadcastState();
    }
    return;
  }

  if (autoReload && autoReload.targetVersion === target) {
    if (dismissedVer === target) {
      extensionUpdate = null;
    } else {
      extensionUpdate = {
        status: "manual_required",
        currentVersion: current,
        targetVersion: target,
      };
    }
    broadcastState();
    return;
  }

  if (!isTaskBusy()) {
    await performExtensionReload(target, current, false);
    return;
  }

  extensionUpdate = {
    status: "pending_idle",
    currentVersion: current,
    targetVersion: target,
  };
  broadcastState();
}

function maybeTriggerPendingReload() {
  if (extensionUpdate?.status !== "pending_idle" || isTaskBusy()) {
    return;
  }
  const target = extensionUpdate.targetVersion;
  const current = extensionUpdate.currentVersion || getCurrentExtensionVersion();
  if (pendingReloadTimer) clearTimeout(pendingReloadTimer);
  pendingReloadTimer = setTimeout(() => {
    pendingReloadTimer = null;
    if (extensionUpdate?.status === "pending_idle" && !isTaskBusy()) {
      void performExtensionReload(target, current, false);
    }
  }, 1500);
}

function broadcastState() {
  broadcastToUi({
    type: "bridge_state",
    connectionStatus,
    lastError,
    config: publicConfig(),
    accounts,
    activeTask,
    activeEngine,
    extensionUpdate,
  });
}

function sendWs(msg) {
  if (!ws || ws.readyState !== WebSocket.OPEN) return false;
  try {
    ws.send(JSON.stringify(msg));
    return true;
  } catch {
    return false;
  }
}

function scheduleReconnect() {
  if (reconnectTimer) return;
  if (!currentConfig.token) {
    connectionStatus = "disconnected";
    broadcastState();
    return;
  }
  const waitMs = Math.min(30000, Math.round(3000 * Math.pow(1.6, Math.min(reconnectAttempt, 6))));
  reconnectAttempt += 1;
  reconnectTimer = setTimeout(() => {
    reconnectTimer = null;
    void connectWs();
  }, waitMs);
}

async function probeBridgeHealth(port) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 1200);
  try {
    const res = await fetch(`http://127.0.0.1:${port}/health`, {
      method: "GET",
      cache: "no-store",
      signal: controller.signal,
    });
    return Boolean(res && res.ok);
  } catch {
    return false;
  } finally {
    clearTimeout(timer);
  }
}

async function connectWs(force = false) {
  if (!force && ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) {
    return;
  }
  const mySeq = ++connectSeq;
  await loadConfig();
  if (mySeq !== connectSeq) return;
  if (reconnectTimer) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }
  if (!currentConfig.token) {
    authChallenge = null;
    geminiLoginTabs.clear();
    accounts = [];
    await cancelCurrentTask();
    if (ws) {
      try {
        ws.close();
      } catch {}
      ws = null;
    }
    connectionStatus = "disconnected";
    lastError = "";
    broadcastState();
    return;
  }
  if (!force && ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) {
    return;
  }
  if (ws) {
    try {
      ws.close();
    } catch {}
    ws = null;
    accounts = [];
    if (isTaskBusy()) {
      activeTask = { ...activeTask, status: "cancelled", pendingApproval: null, pendingUserPrompt: null };
      await cleanupAutomationSession();
    }
  }
  authChallenge = null;
  geminiLoginTabs.clear();

  const reachable = await probeBridgeHealth(currentConfig.port);
  if (mySeq !== connectSeq) return;
  if (!reachable) {
    connectionStatus = "disconnected";
    lastError = "";
    broadcastState();
    scheduleReconnect();
    return;
  }
  if (ws) {
    try {
      ws.close();
    } catch {}
    ws = null;
  }

  connectionStatus = "connecting";
  lastError = "";
  broadcastState();

  const url = `ws://127.0.0.1:${currentConfig.port}/ws`;
  let socket;
  try {
    socket = new WebSocket(url);
  } catch (err) {
    connectionStatus = "disconnected";
    lastError = String(err?.message || err);
    broadcastState();
    scheduleReconnect();
    return;
  }
  ws = socket;

  socket.addEventListener("open", () => {
    if (ws !== socket) return;
    connectionStatus = "authenticating";
    broadcastState();
    authChallenge = { clientNonce: security.nonce(), verified: false, processing: false, socket };
    clearTimeout(authTimeout);
    authTimeout = setTimeout(() => {
      if (ws === socket && connectionStatus === "authenticating") {
        connectionStatus = "auth_failed";
        lastError = trBg("本地服务验证超时，请重新配对。", "Local service authentication timed out. Pair again.", "本機服務驗證逾時，請重新配對。");
        broadcastState();
        socket.close();
      }
    }, 6000);
    sendWs({ type: "auth_begin", clientNonce: authChallenge.clientNonce });
  });

  socket.addEventListener("message", (event) => {
    if (ws !== socket) return;
    let msg;
    try {
      msg = JSON.parse(String(event.data || ""));
    } catch {
      return;
    }
    void handleServerMessage(msg);
  });

  socket.addEventListener("close", (ev) => {
    if (ws !== socket) return;
    ws = null;
    clearTimeout(authTimeout);
    authChallenge = null;
    geminiLoginTabs.clear();
    if (connectionStatus !== "auth_failed") {
      connectionStatus = "disconnected";
    }
    for (const entry of pendingNoteRpc.values()) {
      clearTimeout(entry.timer);
      entry.reject(
        new Error(trBg("与叠号桌面端的连接已断开", "Disconnected from Diehao Desktop", "與 MAAM Taiwan 桌面端的連線已中斷"))
      );
    }
    pendingNoteRpc.clear();
    if (
      activeTask &&
      (activeTask.status === "running" ||
        activeTask.status === "waiting_approval" ||
        activeTask.status === "waiting_user")
    ) {
      activeTask = {
        ...activeTask,
        status: "error",
        pendingApproval: null,
        pendingUserPrompt: null,
        error:
          ev?.reason ||
          trBg("与叠号桌面端的连接已断开", "Disconnected from Diehao Desktop", "與 MAAM Taiwan 桌面端的連線已中斷"),
      };
    }
    void cleanupAutomationSession();
    broadcastState();
    if (connectionStatus !== "auth_failed") {
      scheduleReconnect();
    }
  });

  socket.addEventListener("error", () => {
    if (ws !== socket) return;
    if (connectionStatus === "connecting") {
      lastError = trBg("无法连接到本地叠号桌面端", "Unable to connect to Diehao Desktop", "無法連線至本機 MAAM Taiwan 桌面端");
    }
  });
}

async function resolveTargetTab(preferredTabId) {
  if (typeof preferredTabId === "number") {
    try {
      const tab = await chrome.tabs.get(preferredTabId);
      if (tab && tab.id) return tab;
    } catch {}
    // A closed task tab must not redirect the task to an unrelated active tab.
    return null;
  }
  if (typeof activeAgentTabId === "number") {
    try {
      const tab = await chrome.tabs.get(activeAgentTabId);
      if (tab && tab.id) return tab;
    } catch {}
  }
  const tabs = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  if (tabs && tabs[0]) return tabs[0];
  const anyTabs = await chrome.tabs.query({ active: true });
  return anyTabs[0] || null;
}

function isScriptableUrl(url) {
  return security.sitePattern(url) !== null;
}

async function requireSiteGrant(url) {
  if (!await security.granted(security.sitePattern(url))) {
    throw new Error(trBg(
      "未授权目标网站，请在侧栏设置明确授权网站后重试。",
      "Site access is not granted. Authorize this site in the side panel first.",
      "尚未授權目標網站，請在側欄設定明確授權網站後重試。"
    ));
  }
}


function syncManagedTabNetworkGuard() {
  if (!chrome.declarativeNetRequest?.updateSessionRules) return Promise.resolve();
  const tabIds = Array.from(controlledTabIds).filter((id) => Number.isInteger(id) && id > 0);
  dnrSyncQueue = dnrSyncQueue.then(async () => {
    const port = Number(currentConfig.port) || 17865;
    const addRules =
      tabIds.length === 0
        ? []
        : [
            {
              id: 101,
              priority: 1,
              action: { type: "block" },
              condition: {
                tabIds,
                regexFilter: "^https?://(localhost|127\\.0\\.0\\.1|0\\.0\\.0\\.0|\\[::1\\]):9222([/?#]|$)",
                resourceTypes: ["main_frame", "sub_frame"],
              },
            },
            {
              id: 102,
              priority: 1,
              action: { type: "block" },
              condition: {
                tabIds,
                regexFilter: `^https?://(localhost|127\\.0\\.0\\.1|0\\.0\\.0\\.0|\\[::1\\]):${port}([/?#]|$)`,
                resourceTypes: ["main_frame", "sub_frame"],
              },
            },
            {
              id: 103,
              priority: 1,
              action: { type: "block" },
              condition: {
                tabIds,
                regexFilter: "^https?://169\\.254\\.169\\.254([/?#]|$)",
                resourceTypes: ["main_frame", "sub_frame"],
              },
            },
          ];
    try {
      await chrome.declarativeNetRequest.updateSessionRules({
        removeRuleIds: DNR_RULE_IDS,
        addRules,
      });
    } catch {}
  });
  return dnrSyncQueue;
}

function trackControlledTab(tabId) {
  if (typeof tabId !== "number") return;
  controlledTabIds.add(tabId);
  void syncManagedTabNetworkGuard();
}

async function syncTabOverlay(tabId, stateOpts) {
  if (typeof tabId !== "number") return;
  try {
    const tab = await chrome.tabs.get(tabId);
    if (!tab || !isScriptableUrl(tab.url || "")) return;
    await requireSiteGrant(tab.url);
    await chrome.scripting.executeScript({
      target: { tabId },
      files: ["takeover_overlay.js"],
    });
    await chrome.scripting.executeScript({
      target: { tabId },
      func: (opts, origin) => {
        if (location.origin === origin) window.__diehaoOverlay?.show(opts);
      },
      args: [{ ...stateOpts, lang: stateOpts?.lang || currentLang }, new URL(tab.url).origin],
    });
  } catch {}
}

async function hideTabOverlay(tabId) {
  if (typeof tabId !== "number") return;
  try {
    await chrome.scripting.executeScript({
      target: { tabId },
      func: () => window.__diehaoOverlay?.hide(),
    });
  } catch {}
}

async function cleanupAutomationSession() {
  const ids = Array.from(controlledTabIds);
  controlledTabIds.clear();
  activeAgentTabId = null;
  takeoverPaused = false;
  activeEngine = "";
  await Promise.allSettled([
    syncManagedTabNetworkGuard(),
    ...ids.map((id) => hideTabOverlay(id)),
  ]);
}

function currentOverlayLabel(actionDetail) {
  const acc = (accounts || []).find(
    (a) => activeTask && a.providerId === activeTask.providerId && a.uuid === activeTask.accountUuid
  );
  const who = acc ? acc.alias : "AI";
  const engineTag = activeEngine === "cdp" ? "CDP" : "DOM";
  return actionDetail
    ? trBg(`叠号 (${engineTag}) · ${who}：${actionDetail}`, `Diehao (${engineTag}) · ${who}: ${actionDetail}`, `MAAM Taiwan (${engineTag}) · ${who}：${actionDetail}`)
    : trBg(`叠号 (${engineTag}) · ${who} 正在操控页面…`, `Diehao (${engineTag}) · ${who} controlling page…`, `MAAM Taiwan (${engineTag}) · ${who} 正在操控網頁…`);
}

// Tab updates replace the broad webNavigation permission. Host metadata is
// available only for granted sites (or the user-invoked activeTab).
chrome.tabs?.onUpdated?.addListener((tabId, change, tab) => {
  if (!change.url && change.status !== "complete") return;
  if (!activeTask || activeTask.mode !== "agent") return;
  const st = activeTask.status;
  if (st !== "running" && st !== "waiting_user" && st !== "waiting_approval") return;
  if (!controlledTabIds.has(tabId) || !isScriptableUrl(tab.url || "")) return;
  void syncTabOverlay(tabId, {
    mode: takeoverPaused || st === "waiting_user" ? "takeover" : "running",
    label: takeoverPaused || st === "waiting_user"
      ? trBg("已暂停 AI · 人工接管中，操作完成后点恢复", "AI Paused · Manual takeover active", "已暫停 AI · 人工接管中，操作完成後點選恢復")
      : currentOverlayLabel(trBg("页面导航加载中…", "Navigating…", "網頁載入中…")),
  });
});

chrome.tabs?.onRemoved?.addListener((tabId) => {
  geminiLoginTabs.delete(tabId);
  if (controlledTabIds.delete(tabId)) {
    void syncManagedTabNetworkGuard();
  }
  if (activeAgentTabId === tabId) {
    activeAgentTabId = null;
  }
});

async function collectDomSnapshot(tab, opts = {}) {
  await chrome.scripting.executeScript({
    target: { tabId: tab.id },
    files: ["content_bridge.js"],
  });

  const execRes = await chrome.scripting.executeScript({
    target: { tabId: tab.id },
    func: (options, origin) => {
      if (location.origin !== origin) return null;
      return window.__diehaoBridge?.collectSnapshot(options);
    },
    args: [{ maxTextChars: opts.maxTextChars || 6000, maxElements: opts.maxElements || 80 }, new URL(tab.url).origin],
  });

  const snapshot = execRes?.[0]?.result;
  if (!snapshot) {
    throw new Error(trBg("未能提取当前页面内容", "Failed to extract page content", "無法擷取目前網頁內容"));
  }

  let screenshotBase64 = null;
  let screenshotMime = null;
  if (opts.includeScreenshot) {
    try {
      await chrome.scripting.executeScript({
        target: { tabId: tab.id },
        func: (origin) => {
          if (location.origin === origin) window.__diehaoBridge?.setRedaction?.(true);
        },
        args: [new URL(tab.url).origin],
      });
      await delay(40);
      const before = (await chrome.tabs.query({ windowId: tab.windowId, active: true }))[0];
      if (before?.id !== tab.id || before.url !== tab.url) throw new Error("Active tab changed");
      await requireSiteGrant(before.url);
      const dataUrl = await chrome.tabs.captureVisibleTab(tab.windowId, {
        format: "jpeg",
        quality: 68,
      });
      const after = (await chrome.tabs.query({ windowId: tab.windowId, active: true }))[0];
      if (after?.id !== tab.id || after.url !== tab.url) throw new Error("Active tab changed");
      if (typeof dataUrl === "string" && dataUrl.startsWith("data:")) {
        const comma = dataUrl.indexOf(",");
        if (comma > 0) {
          screenshotMime = "image/jpeg";
          screenshotBase64 = dataUrl.slice(comma + 1);
        }
      }
    } catch {
      // Ignore screenshot failure on restricted/occluded windows
    } finally {
      await chrome.scripting
        .executeScript({
          target: { tabId: tab.id },
          func: () => window.__diehaoBridge?.setRedaction?.(false),
        })
        .catch(() => {});
    }
  }

  return {
    engine: "dom",
    ...snapshot,
    screenshotBase64,
    screenshotMime,
  };
}

async function collectTabSnapshot(tabId, opts = {}) {
  const tab = await resolveTargetTab(tabId);
  if (!tab || !tab.id) {
    throw new Error(trBg("未找到可读取的浏览器标签页", "No readable browser tab found", "找不到可讀取的瀏覽器分頁"));
  }
  if (!isScriptableUrl(tab.url || "")) {
    throw new Error(
      trBg(
        "当前页面不支持读取或操作",
        "This page does not allow reading or automation",
        "目前網頁不支援讀取或操作"
      )
    );
  }

  await requireSiteGrant(tab.url);
  const agentMode = Boolean(opts.preferCdp) && !takeoverPaused;
  const snapshot = await collectDomSnapshot(tab, opts);

  if (opts.updateGlobalEngine !== false) {
    activeEngine = snapshot.engine || "dom";
  }
  if (agentMode) {
    activeAgentTabId = tab.id;
    trackControlledTab(tab.id);
    void syncTabOverlay(tab.id, {
      mode: "running",
      label: currentOverlayLabel(),
    });
  }

  const allTabs = await chrome.tabs.query({ windowId: tab.windowId });
  // Do not expose the URL/title of pages that have not been explicitly granted.
  const tabsSummary = [];
  for (const t of allTabs) {
    if (tabsSummary.length >= 12) break;
    if (!await security.granted(security.sitePattern(t.url))) continue;
    tabsSummary.push({ id: t.id, title: t.title || "", url: t.url || "", active: Boolean(t.active) });
  }

  broadcastState();

  return {
    tabId: tab.id,
    ...snapshot,
    tabs: tabsSummary,
  };
}

async function waitForTabLoad(tabId, timeoutMs = 8000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const t = await chrome.tabs.get(tabId);
      if (t.status === "complete") return;
    } catch {
      return;
    }
    await delay(250);
  }
}

async function executeBrowserAction(tabId, action, opts = {}) {
  const kind = String(action?.type || "");
  const includeScreenshot = Boolean(opts.includeScreenshot);
  const preferCdp = opts.preferCdp !== false && !takeoverPaused;

  if (kind === "observe") {
    const snap = await collectTabSnapshot(tabId, { includeScreenshot, preferCdp });
    return { ok: true, detail: "observed", snapshot: snap };
  }

  if (kind === "wait") {
    const ms = Math.max(200, Math.min(8000, Number(action?.ms || 1500)));
    await delay(ms);
    const snap = await collectTabSnapshot(tabId, { includeScreenshot, preferCdp });
    return { ok: true, detail: `waited ${ms}ms`, snapshot: snap };
  }

  if (kind === "open_tab") {
    const targetUrl = String(action?.url || "").trim();
    if (!isScriptableUrl(targetUrl)) {
      return { ok: false, error: trBg("仅允许打开 http/https 链接", "Only http/https URLs are allowed", "僅允許開啟 http/https 連結") };
    }
    await requireSiteGrant(targetUrl);
    const cur = await resolveTargetTab(tabId);
    if (!cur) return { ok: false, error: trBg("任务标签页已关闭", "Task tab was closed", "任務分頁已關閉") };
    const created = await chrome.tabs.create({
      url: targetUrl,
      active: true,
      windowId: cur?.windowId,
    });
    if (created?.id) {
      activeAgentTabId = created.id;
      trackControlledTab(created.id);
      await waitForTabLoad(created.id, 9000);
      await delay(300);
      const snap = await collectTabSnapshot(created.id, { includeScreenshot, preferCdp });
      return { ok: true, detail: `opened tab ${created.id}`, snapshot: snap };
    }
    return { ok: false, error: trBg("打开新标签页失败", "Failed to open new tab", "開啟新分頁失敗") };
  }

  if (kind === "switch_tab") {
    const targetId = Number(action?.tabId ?? action?.tab_id);
    if (!Number.isInteger(targetId)) {
      return { ok: false, error: trBg("无效的标签页 ID", "Invalid tab ID", "無效的分頁 ID") };
    }
    const cur = await resolveTargetTab(tabId);
    const targetTab = await chrome.tabs.get(targetId).catch(() => null);
    if (!targetTab) {
      return { ok: false, error: trBg("目标标签页不存在或已关闭", "Target tab does not exist or was closed", "目標分頁不存在或已關閉") };
    }
    if (
      cur &&
      targetTab.windowId !== cur.windowId &&
      !controlledTabIds.has(targetId)
    ) {
      return { ok: false, error: trBg("不允许切换到未授权窗口的标签页", "Cannot switch to a tab in an unauthorized window", "不允許切換至未授權視窗的分頁") };
    }
    if (!cur) return { ok: false, error: trBg("任务标签页已关闭", "Task tab was closed", "任務分頁已關閉") };
    await requireSiteGrant(targetTab.url);
    await chrome.tabs.update(targetId, { active: true });
    activeAgentTabId = targetId;
    await delay(250);
    const snap = await collectTabSnapshot(targetId, { includeScreenshot, preferCdp });
    return { ok: true, detail: `switched to tab ${targetId}`, snapshot: snap };
  }

  const tab = await resolveTargetTab(tabId);
  if (!tab || !tab.id) {
    return { ok: false, error: trBg("未找到当前活动标签页", "No active browser tab found", "找不到目前使用中的分頁") };
  }

  if (kind === "navigate") {
    const targetUrl = String(action?.url || "").trim();
    if (!isScriptableUrl(targetUrl)) {
      return { ok: false, error: trBg("仅允许导航到 http/https 网页", "Only http/https URLs are allowed", "僅允許前往 http/https 網頁") };
    }
    await requireSiteGrant(tab.url);
    await requireSiteGrant(targetUrl);
    trackControlledTab(tab.id);
    await chrome.tabs.update(tab.id, { url: targetUrl });
    await waitForTabLoad(tab.id, 9000);
    await delay(350);
    const snap = await collectTabSnapshot(tab.id, { includeScreenshot, preferCdp });
    return { ok: true, detail: `navigated to ${targetUrl}`, snapshot: snap };
  }

  if (kind === "go_back") {
    await requireSiteGrant(tab.url);
    await chrome.tabs.goBack(tab.id).catch(() => {});
    await delay(600);
    const snap = await collectTabSnapshot(tab.id, { includeScreenshot, preferCdp });
    return { ok: true, detail: "went back", snapshot: snap };
  }

  if (!isScriptableUrl(tab.url || "")) {
    return { ok: false, error: trBg("当前页面不支持执行页面操作", "Actions are not supported on this page", "目前網頁不支援網頁操作") };
  }

  void syncTabOverlay(tab.id, {
    mode: "running",
    label: currentOverlayLabel(`${kind} ${action?.elementId || action?.key || ""}`.trim()),
  });

  await requireSiteGrant(tab.url);
  await chrome.scripting.executeScript({
    target: { tabId: tab.id },
    files: ["content_bridge.js"],
  });
  const resList = await chrome.scripting.executeScript({
    target: { tabId: tab.id },
    func: (act, origin, lang) => {
      if (location.origin !== origin) return { ok: false, error: lang === "zh-TW" ? "網頁來源已切換" : lang === "zh" ? "网页来源已切换" : "Page origin changed" };
      return window.__diehaoBridge?.performAction(act, lang);
    },
    args: [action, new URL(tab.url).origin, currentLang],
  });
  const actRes = resList?.[0]?.result || { ok: false, error: trBg("页面脚本未返回结果", "Page script returned no result", "網頁指令碼未傳回結果") };

  await delay(kind === "click" || action?.pressEnter ? 650 : 250);

  let snap = null;
  try {
    snap = await collectTabSnapshot(tab.id, { includeScreenshot, preferCdp });
  } catch {
    await delay(800);
    try {
      snap = await collectTabSnapshot(tab.id, { includeScreenshot, preferCdp });
    } catch {}
  }

  return {
    ok: Boolean(actRes.ok),
    detail: actRes.detail || "",
    error: actRes.error || null,
    snapshot: snap,
  };
}

async function triggerUserTakeover() {
  if (!activeTask || activeTask.mode !== "agent") return;
  if (activeTask.status !== "running" && activeTask.status !== "waiting_approval") return;

  takeoverPaused = true;
  activeTask = {
    ...activeTask,
    status: "waiting_user",
    pendingApproval: null,
    pendingUserPrompt: trBg(
      "已切换为人工接管。请直接在网页完成登录/验证或操作，完成后点击「继续执行」。",
      "Switched to manual takeover. Complete sign-in, CAPTCHA, or steps in the page, then click Continue.", "已切換為人工接管。請直接在網頁完成登入／驗證或操作，完成後點選「繼續執行」。"),
  };
  broadcastState();
  if (typeof activeAgentTabId === "number") {
    void syncTabOverlay(activeAgentTabId, {
      mode: "takeover",
      label: trBg(
        "已暂停 AI · 人工接管中，操作完成后点「交还 AI 继续」",
        "AI Paused · Manual takeover active — click Hand Back when done", "已暫停 AI · 人工接管中，操作完成後點選「交還 AI 繼續」"),
    });
  }
  sendWs({
    type: "user_takeover",
    taskId: activeTask.taskId,
  });
}

async function resumeFromUserStep(note = "") {
  if (!activeTask) return;
  takeoverPaused = false;
  activeTask = {
    ...activeTask,
    status: "running",
    pendingUserPrompt: null,
  };
  broadcastState();
  if (typeof activeAgentTabId === "number") {
    void syncTabOverlay(activeAgentTabId, {
      mode: "running",
      label: currentOverlayLabel(trBg("恢复执行中…", "Resuming…", "恢復執行中…")),
    });
  }
  sendWs({
    type: "resume_user_step",
    taskId: activeTask.taskId,
    note: note || "",
  });
}

async function cancelCurrentTask() {
  if (activeTask && activeTask.taskId) {
    const tid = activeTask.taskId;
    markTaskCancelled(tid);
    activeTask = {
      ...activeTask,
      status: "cancelled",
      pendingApproval: null,
      pendingUserPrompt: null,
    };
    sendWs({ type: "cancel_task", taskId: tid });
    broadcastState();
  }
  await cleanupAutomationSession();
  maybeTriggerPendingReload();
}

async function handleServerMessage(msg) {
  const type = msg?.type;
  if (type === "auth_challenge" && connectionStatus === "authenticating" && authChallenge && !authChallenge.processing) {
    const challenge = authChallenge;
    challenge.processing = true;
    try {
      const proof = await security.verifyServerAndProof(currentConfig.token, challenge.clientNonce, msg.serverNonce, msg.serverProof);
      if (authChallenge !== challenge || ws !== challenge.socket) return;
      challenge.verified = true;
      sendWs({ type: "auth_proof", proof });
    } catch {
      if (authChallenge !== challenge || ws !== challenge.socket) return;
      connectionStatus = "auth_failed";
      lastError = trBg("本地服务验证失败；请检查桌面端并重新配对。", "Local service authentication failed. Check Desktop and pair again.", "本機服務驗證失敗，請檢查桌面端並重新配對。");
      broadcastState();
      ws?.close();
    }
    return;
  }
  if (type === "auth_ok" && connectionStatus === "authenticating" && authChallenge?.verified && authChallenge.socket === ws) {
    clearTimeout(authTimeout);
    authChallenge = null;
    reconnectAttempt = 0;
    connectionStatus = "connected";
    lastError = "";
    accounts = Array.isArray(msg.accounts) ? msg.accounts : [];
    broadcastState();
    if (msg.bundledExtensionVersion) {
      void handleBundledExtensionVersion(msg.bundledExtensionVersion);
    }
    return;
  }
  if (type === "auth_error") {
    connectionStatus = "auth_failed";
    lastError = trBg("配对失败：请确认桌面端密钥及扩展版本。", "Pairing failed; verify Desktop token and extension version.", "配對失敗：請確認桌面端金鑰及擴充功能版本。");
    broadcastState();
    ws?.close();
    return;
  }
  // No browser actions, secret reads or data sharing from an unverified server.
  if (connectionStatus !== "connected") return;
  if (type === "accounts_list") {
    accounts = Array.isArray(msg.accounts) ? msg.accounts : [];
    broadcastState();
    return;
  }
  if (type === "pong") {
    return;
  }
  if (type === "note_saved" || type === "notes_list" || type === "note_action_updated") {
    resolveNoteRpc(msg);
    return;
  }

  if (type === "gemini_open_login" || type === "gemini_poll_login") {
    void handleGeminiBridgeRpc(msg);
    return;
  }

  if (type === "request_snapshot") {
    const requestId = msg.requestId;
    const reqTaskId = msg.taskId;
    if (
      !reqTaskId || cancelledTaskIds.has(reqTaskId) ||
      !activeTask || activeTask.mode !== "agent" || activeTask.taskId !== reqTaskId ||
      activeTask.status === "cancelled" || (typeof msg.tabId === "number" && msg.tabId !== activeAgentTabId)
    ) {
      sendWs({
        type: "snapshot_result",
        requestId,
        ok: false,
        error: trBg("任务已取消", "Task cancelled", "任務已取消"),
      });
      return;
    }
    try {
      const preferCdp = Boolean(activeTask && activeTask.mode === "agent");
      const snap = await collectTabSnapshot(msg.tabId, {
        includeScreenshot: Boolean(msg.includeScreenshot),
        preferCdp,
      });
      if (reqTaskId && cancelledTaskIds.has(reqTaskId)) {
        await cleanupAutomationSession();
        sendWs({ type: "snapshot_result", requestId, ok: false, error: trBg("任务已取消", "Task cancelled", "任務已取消") });
        return;
      }
      sendWs({ type: "snapshot_result", requestId, ok: true, snapshot: snap });
    } catch (err) {
      sendWs({
        type: "snapshot_result",
        requestId,
        ok: false,
        error: String(err?.message || err),
      });
    }
    return;
  }

  if (type === "execute_action") {
    const requestId = msg.requestId;
    const reqTaskId = msg.taskId;
    if (
      !reqTaskId || cancelledTaskIds.has(reqTaskId) ||
      !activeTask ||
      activeTask.mode !== "agent" ||
      activeTask.status === "cancelled" ||
      activeTask.taskId !== reqTaskId ||
      (typeof msg.tabId === "number" && msg.tabId !== activeAgentTabId)
    ) {
      sendWs({
        type: "action_result",
        requestId,
        ok: false,
        error: trBg("任务已取消", "Task cancelled", "任務已取消"),
      });
      return;
    }
    try {
      const result = await executeBrowserAction(msg.tabId, msg.action, {
        includeScreenshot: Boolean(msg.includeScreenshot),
        preferCdp: true,
      });
      if (reqTaskId && cancelledTaskIds.has(reqTaskId)) {
        await cleanupAutomationSession();
        sendWs({ type: "action_result", requestId, ok: false, error: trBg("任务已取消", "Task cancelled", "任務已取消") });
        return;
      }
      sendWs({ type: "action_result", requestId, ...result });
    } catch (err) {
      sendWs({
        type: "action_result",
        requestId,
        ok: false,
        error: String(err?.message || err),
      });
    }
    return;
  }

  if (msg.taskId && cancelledTaskIds.has(msg.taskId)) {
    return;
  }

  if (type === "task_stream") {
    if (activeTask && activeTask.taskId === msg.taskId) {
      activeTask = { ...activeTask, streamText: msg.text || "" };
      broadcastToUi({ type: "task_event", event: msg, activeTask, activeEngine });
    }
    return;
  }

  if (type === "task_step") {
    if (activeTask && activeTask.taskId === msg.taskId) {
      const steps = Array.isArray(activeTask.steps) ? [...activeTask.steps] : [];
      steps.push(msg.step);
      activeTask = {
        ...activeTask,
        steps,
        pendingApproval: null,
        pendingUserPrompt: null,
      };
      broadcastToUi({ type: "task_event", event: msg, activeTask, activeEngine });
    }
    return;
  }

  if (type === "approval_request") {
    if (activeTask && activeTask.taskId === msg.taskId) {
      activeTask = {
        ...activeTask,
        status: "waiting_approval",
        pendingApproval: msg.approval,
      };
      if (typeof activeAgentTabId === "number") {
        void syncTabOverlay(activeAgentTabId, {
          mode: "takeover",
          label: trBg(
            `高危操作待确认：${msg.approval?.actionLabel || ""}`,
            `Approval needed: ${msg.approval?.actionLabel || ""}`,
            `高風險操作待確認：${msg.approval?.actionLabel || ""}`
          ),
        });
      }
      broadcastToUi({ type: "task_event", event: msg, activeTask, activeEngine });
    }
    return;
  }

  if (type === "user_intervention_required") {
    if (activeTask && activeTask.taskId === msg.taskId) {
      takeoverPaused = true;
      activeTask = {
        ...activeTask,
        status: "waiting_user",
        pendingUserPrompt:
          msg.message ||
          trBg(
            "请在浏览器完成当前操作后点击继续。",
            "Complete the step in the browser and click Continue.", "請在瀏覽器完成目前操作後點選繼續。"),
      };
      if (typeof activeAgentTabId === "number") {
        void syncTabOverlay(activeAgentTabId, {
          mode: "takeover",
          label: trBg(
            "已暂停 AI · 人工接管中，操作完成后点「交还 AI 继续」",
            "AI Paused · Manual takeover active — click Hand Back when done", "已暫停 AI · 人工接管中，操作完成後點選「交還 AI 繼續」"),
        });
      }
      broadcastToUi({ type: "task_event", event: msg, activeTask, activeEngine });
    }
    return;
  }

  if (type === "task_done") {
    if (activeTask && activeTask.taskId === msg.taskId) {
      activeTask = {
        ...activeTask,
        status: "done",
        finalText: msg.text || activeTask.streamText || "",
        noteActions: Array.isArray(msg.noteActions) ? msg.noteActions : [],
        pendingApproval: null,
        pendingUserPrompt: null,
      };
      await cleanupAutomationSession();
      broadcastToUi({ type: "task_event", event: msg, activeTask, activeEngine });
      maybeTriggerPendingReload();
    }
    return;
  }

  if (type === "task_error") {
    if (activeTask && activeTask.taskId === msg.taskId) {
      activeTask = {
        ...activeTask,
        status: msg.cancelled ? "cancelled" : "error",
        error: msg.error || trBg("执行失败", "Execution failed", "執行失敗"),
        pendingApproval: null,
        pendingUserPrompt: null,
      };
      await cleanupAutomationSession();
      broadcastToUi({ type: "task_event", event: msg, activeTask, activeEngine });
      maybeTriggerPendingReload();
    }
  }
}

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  const kind = message?.type;
  const isOverlayAction = kind === "overlay_takeover" || kind === "overlay_resume" || kind === "overlay_stop";
  if (!security.trustedSender(sender, chrome.runtime.id, chrome.runtime.getURL("sidepanel.html"), isOverlayAction, controlledTabIds)) {
    sendResponse({ ok: false, error: "Forbidden" });
    return false;
  }
  if (kind === "get_state") {
    void loadConfig().then(() => {
      sendResponse({
        connectionStatus,
        lastError,
        config: publicConfig(),
        accounts,
        activeTask,
        activeEngine,
        extensionUpdate,
      });
    });
    return true;
  }

  if (kind === "trigger_extension_reload") {
    const target = extensionUpdate?.targetVersion || getCurrentExtensionVersion();
    const current = getCurrentExtensionVersion();
    void performExtensionReload(target, current, true);
    sendResponse({ ok: true });
    return false;
  }

  if (kind === "dismiss_extension_update") {
    const target = extensionUpdate?.targetVersion;
    extensionUpdate = null;
    if (target) {
      void chrome.storage.local.set({ [DISMISSED_UPDATE_KEY]: target }).catch(() => {});
    }
    broadcastState();
    sendResponse({ ok: true });
    return false;
  }

  if (kind === "save_config") {
    void saveConfig(message.config).then(async (cfg) => {
      reconnectAttempt = 0;
      connectionStatus = "disconnected";
      await connectWs(true);
      sendResponse({ ok: true, config: cfg, connectionStatus });
    }).catch((err) => sendResponse({ ok: false, error: String(err?.message || err) }));
    return true;
  }

  if (kind === "refresh_accounts") {
    if (connectionStatus === "connected") {
      sendWs({ type: "list_accounts" });
    } else {
      void connectWs(true);
    }
    sendResponse({ ok: true });
    return false;
  }

  if (kind === "start_task") {
    if (connectionStatus !== "connected") {
      sendResponse({
        ok: false,
        error: trBg("尚未连接到本地叠号桌面端", "Not connected to Diehao Desktop", "尚未連線至本機 MAAM Taiwan 桌面端"),
      });
      return false;
    }
    if (
      activeTask &&
      (activeTask.status === "running" ||
        activeTask.status === "waiting_approval" ||
        activeTask.status === "waiting_user")
    ) {
      sendResponse({
        ok: false,
        error: trBg("当前已有执行中的任务，请等待完成或先停止", "Another task is running; wait or stop it first", "目前已有執行中的任務，請等待完成或先停止"),
      });
      return false;
    }
    const taskId = `task_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`;
    void (async () => {
      await cleanupAutomationSession();
      const tab = await resolveTargetTab();
      if (message.mode === "agent" || (message.mode === "chat" && message.includePageContext)) {
        try { await requireSiteGrant(tab?.url); }
        catch (err) { sendResponse({ ok: false, error: String(err?.message || err) }); return; }
      }
      let initialSnapshot = null;
      if (message.mode === "chat" && message.includePageContext) {
        try {
          initialSnapshot = await collectTabSnapshot(tab?.id, {
            includeScreenshot: Boolean(message.includeScreenshot),
            preferCdp: false,
          });
        } catch (err) {
          sendResponse({ ok: false, error: String(err?.message || err) });
          return;
        }
      }
      activeTask = {
        taskId,
        mode: message.mode,
        providerId: message.providerId,
        accountUuid: message.accountUuid,
        prompt: message.prompt,
        status: "running",
        streamText: "",
        finalText: "",
        steps: [],
        error: null,
        pendingApproval: null,
        pendingUserPrompt: null,
      };
      if (message.mode === "agent" && tab?.id) {
        activeAgentTabId = tab.id;
      }
      broadcastState();

      if (message.mode === "chat") {
        sendWs({
          type: "start_chat",
          taskId,
          providerId: message.providerId,
          accountUuid: message.accountUuid,
          prompt: message.prompt,
          history: Array.isArray(message.history) ? message.history : [],
          pageSnapshot: initialSnapshot,
        });
      } else {
        sendWs({
          type: "start_agent_task",
          taskId,
          providerId: message.providerId,
          accountUuid: message.accountUuid,
          goal: message.prompt,
          tabId: tab?.id || null,
          includeScreenshot: Boolean(message.includeScreenshot),
        });
      }
      sendResponse({ ok: true, taskId });
    })();
    return true;
  }

  if (kind === "cancel_task" || kind === "overlay_stop") {
    void cancelCurrentTask();
    sendResponse({ ok: true });
    return false;
  }

  if (kind === "user_takeover" || kind === "overlay_takeover") {
    void triggerUserTakeover();
    sendResponse({ ok: true });
    return false;
  }

  if (kind === "overlay_resume") {
    void resumeFromUserStep("");
    sendResponse({ ok: true });
    return false;
  }

  if (kind === "approval_decision") {
    if (activeTask && activeTask.taskId === message.taskId) {
      activeTask = {
        ...activeTask,
        status: message.approved ? "running" : activeTask.status,
        pendingApproval: null,
      };
      if (message.approved && typeof activeAgentTabId === "number") {
        void syncTabOverlay(activeAgentTabId, {
          mode: "running",
          label: currentOverlayLabel(trBg("已允许，继续执行…", "Approved, continuing…", "已允許，繼續執行…")),
        });
      }
      broadcastState();
      sendWs({
        type: "approval_decision",
        taskId: message.taskId,
        approvalId: message.approvalId,
        approved: Boolean(message.approved),
      });
    }
    sendResponse({ ok: true });
    return false;
  }

  if (kind === "resume_user_step") {
    if (activeTask && activeTask.taskId === message.taskId) {
      void resumeFromUserStep(message.note || "");
    }
    sendResponse({ ok: true });
    return false;
  }

  if (kind === "list_notes") {
    void (async () => {
      try {
        const res = await callNoteRpc({ type: "list_notes" });
        const tabs = await chrome.tabs.query({ active: true, currentWindow: true });
        const tab = tabs[0] || (await resolveTargetTab());
        sendResponse({
          ok: true,
          notes: Array.isArray(res.notes) ? res.notes : [],
          currentTabTitle: tab?.title || "",
          currentTabUrl: tab?.url || "",
        });
      } catch (err) {
        sendResponse({ ok: false, error: String(err?.message || err) });
      }
    })();
    return true;
  }

  if (kind === "clip_page_to_note") {
    void (async () => {
      try {
        const tabs = await chrome.tabs.query({ active: true, currentWindow: true });
        const tab = tabs[0] || (await resolveTargetTab());
        const snap = await collectTabSnapshot(tab?.id, {
          maxTextChars: 12000,
          maxElements: 10,
          preferCdp: false,
          updateGlobalEngine: false,
        });
        const sel = String(snap.selection || "").trim();
        const scope = String(message.scope || "auto");
        const bodyText =
          scope === "selection"
            ? sel || String(snap.text || "").trim()
            : scope === "page"
            ? String(snap.text || "").trim()
            : sel || String(snap.text || "").trim();
        if (!bodyText) {
          sendResponse({
            ok: false,
            error: trBg("当前网页未能提取到有效正文", "Could not extract readable text from this page", "目前網頁無法擷取有效正文"),
          });
          return;
        }
        const customTitle = String(message.title || "").trim();
        const noteTitle = customTitle || snap.title || snap.url || trBg("网页剪藏", "Web Clip", "網頁剪藏");
        const contentMd = `${bodyText}\n\n---\n${trBg("来源", "Source", "來源")}: [${snap.title || snap.url}](${snap.url})`;
        const isAppend = message.mode === "append" && Boolean(message.noteId);
        const res = await callNoteRpc({
          type: "save_note",
          noteId: isAppend ? message.noteId : null,
          title: noteTitle,
          content: contentMd,
          tags: [trBg("网页剪藏", "Web Clip", "網頁剪藏")],
          append: isAppend,
          sourceLabel: trBg(
            `浏览器 · ${String(snap.title || "").slice(0, 28) || "剪藏"}`,
            `Browser · ${String(snap.title || "").slice(0, 28) || "Clip"}`,
            `瀏覽器 · ${String(snap.title || "").slice(0, 28) || "剪藏"}`
          ),
        });
        sendResponse(res);
      } catch (err) {
        sendResponse({ ok: false, error: String(err?.message || err) });
      }
    })();
    return true;
  }

  if (kind === "save_reply_to_note") {
    void (async () => {
      try {
        const tab = await resolveTargetTab();
        const text = String(message.text || "").trim();
        if (!text) {
          sendResponse({ ok: false, error: trBg("回复内容为空", "Reply is empty", "回覆內容為空白") });
          return;
        }
        const authorized = await security.granted(security.sitePattern(tab?.url));
        const pageTitle = authorized ? String(tab?.title || "").trim() : "";
        const pageUrl = authorized ? String(tab?.url || "").trim() : "";
        const firstLine =
          text.split("\n").map((l) => l.trim()).find(Boolean) ||
          pageTitle ||
          trBg("网页问答摘录", "Page Q&A Note", "網頁問答摘錄");
        const title =
          firstLine.replace(/^[#*\-\s]+/, "").slice(0, 40) ||
          trBg("网页问答摘录", "Page Q&A Note", "網頁問答摘錄");
        const content = isScriptableUrl(pageUrl)
          ? `${text}\n\n---\n${trBg("来源", "Source", "來源")}: [${pageTitle || pageUrl}](${pageUrl})`
          : text;
        const res = await callNoteRpc({
          type: "save_note",
          noteId: null,
          title,
          content,
          tags: [trBg("网页问答", "Web Q&A", "網頁問答")],
          append: false,
          sourceLabel: message.label || trBg("浏览器伴侣", "Browser Companion", "瀏覽器伴侶"),
        });
        sendResponse(res);
      } catch (err) {
        sendResponse({ ok: false, error: String(err?.message || err) });
      }
    })();
    return true;
  }

  if (kind === "resolve_note_action" || kind === "undo_note_action") {
    void (async () => {
      try {
        const res = await callNoteRpc({
          type: kind,
          actionId: message.actionId,
          approve: Boolean(message.approve),
        });
        if (res?.ok && res?.action && activeTask && Array.isArray(activeTask.noteActions)) {
          activeTask = {
            ...activeTask,
            noteActions: activeTask.noteActions.map((a) =>
              a.id === res.action.id ? res.action : a
            ),
          };
        }
        sendResponse(res);
      } catch (err) {
        sendResponse({ ok: false, error: String(err?.message || err) });
      }
    })();
    return true;
  }

  return false;
});

function isGeminiPageUrl(raw) {
  try {
    const u = new URL(String(raw || ""));
    return u.protocol === "https:" && !u.port && u.hostname.toLowerCase() === "gemini.google.com" && !u.username && !u.password;
  } catch {
    return false;
  }
}

function normalizeExportedCookie(c) {
  const domain = String(c?.domain || "");
  const out = {
    name: String(c?.name || ""),
    value: String(c?.value || ""),
    domain,
    path: String(c?.path || "/") || "/",
    httpOnly: Boolean(c?.httpOnly),
    secure: Boolean(c?.secure),
    hostOnly: typeof c?.hostOnly === "boolean" ? c.hostOnly : !domain.startsWith("."),
  };
  const exp = Number(c?.expirationDate ?? c?.expires ?? 0);
  if (Number.isFinite(exp) && exp > 0) {
    out.expirationDate = exp;
  }
  if (c?.sameSite) {
    out.sameSite = String(c.sameSite);
  }
  return out;
}

async function readGoogleCookiesForTab(tab) {
  const nowSec = Math.floor(Date.now() / 1000);
  let rawList = [];

  await requireSiteGrant("https://gemini.google.com/");
  if (!await chrome.permissions.contains({ permissions: ["cookies"] }) ||
      !chrome.cookies?.getAll || !isGeminiPageUrl(tab?.url)) throw new Error(trBg("Gemini 网站未授权", "Gemini permission unavailable", "Gemini 網站尚未授權"));
  const stores = await chrome.cookies.getAllCookieStores();
  const matching = stores.filter((store) => store.tabIds.includes(tab.id));
  if (matching.length !== 1) {
    throw new Error(trBg("无法确定 Gemini 标签页的 Cookie 存储", "Could not identify this Gemini tab's cookie store", "無法識別 Gemini 分頁的 Cookie 儲存區"));
  }
  rawList = await chrome.cookies.getAll({ url: "https://gemini.google.com/", storeId: matching[0].id });
  const current = await chrome.tabs.get(tab.id);
  if (!isGeminiPageUrl(current.url)) throw new Error(trBg("Gemini 页面已切换", "Gemini page changed", "Gemini 網頁已切換"));

  const dedup = new Map();
  for (const item of rawList) {
    const norm = normalizeExportedCookie(item);
    if (!norm.name || !norm.value) continue;
    const d = norm.domain.replace(/^\./, "").toLowerCase();
    if (d !== "google.com" && !d.endsWith(".google.com")) continue;
    if (norm.expirationDate && norm.expirationDate <= nowSec) continue;
    dedup.set(`${norm.domain}|${norm.path}|${norm.name}`, norm);
  }
  return Array.from(dedup.values());
}

async function handleGeminiBridgeRpc(msg) {
  const requestId = String(msg?.requestId || "");
  if (!requestId || connectionStatus !== "connected") return;

  if (msg.type === "gemini_open_login") {
    try {
      const targetUrl = String(
        msg.url || "https://accounts.google.com/AccountChooser?continue=https%3A%2F%2Fgemini.google.com%2Fapp"
      );
      await requireSiteGrant("https://gemini.google.com/");
      if (!await chrome.permissions.contains({ permissions: ["cookies"] })) {
        throw new Error(trBg("请在侧栏授予 Gemini 登录 Cookie 权限", "Grant Gemini sign-in cookie access in the side panel", "請在側欄授予 Gemini 登入 Cookie 權限"));
      }
      const login = new URL(targetUrl);
      if (login.protocol !== "https:" || login.port || !["accounts.google.com", "gemini.google.com"].includes(login.hostname) || login.username || login.password) {
        throw new Error(trBg("Gemini 登录网址无效", "Invalid Gemini login URL", "Gemini 登入網址無效"));
      }
      let winId;
      try {
        const lastWin = await chrome.windows.getLastFocused({ windowTypes: ["normal"] });
        if (lastWin?.id != null) winId = lastWin.id;
      } catch {}
      const createOpts = { url: targetUrl, active: true };
      if (winId != null) createOpts.windowId = winId;
      const tab = await chrome.tabs.create(createOpts);
      if (typeof tab?.id === "number") geminiLoginTabs.add(tab.id);
      if (tab?.windowId != null) {
        chrome.windows.update(tab.windowId, { focused: true }).catch(() => {});
      }
      sendWs({
        type: "gemini_rpc_result",
        requestId,
        ok: true,
        tabId: tab?.id ?? null,
      });
    } catch (err) {
      sendWs({
        type: "gemini_rpc_result",
        requestId,
        ok: false,
        error: String(err?.message || err),
      });
    }
    return;
  }

  if (msg.type === "gemini_poll_login") {
    try {
      let tab = null;
      const tabId = typeof msg.tabId === "number" ? msg.tabId : null;
      if (tabId === null || !geminiLoginTabs.has(tabId)) {
        sendWs({ type: "gemini_rpc_result", requestId, ok: false, error: trBg("Gemini 登录标签页未授权，请重新登录。", "Gemini login tab not authorized; start a new login.", "Gemini 登入分頁未授權，請重新登入。") });
        return;
      }
      try { tab = await chrome.tabs.get(tabId); } catch {
        geminiLoginTabs.delete(tabId);
        sendWs({ type: "gemini_rpc_result", requestId, ok: true, ready: false, tabClosed: true });
        return;
      }

      if (!tab || !isGeminiPageUrl(tab.url)) {
        sendWs({
          type: "gemini_rpc_result",
          requestId,
          ok: true,
          ready: false,
          tabClosed: false,
        });
        return;
      }

      const cookies = await readGoogleCookiesForTab(tab);
      const hasPsid = cookies.some((c) => c.name === "__Secure-1PSID" && c.value);
      if (!hasPsid) {
        sendWs({
          type: "gemini_rpc_result",
          requestId,
          ok: true,
          ready: false,
          tabClosed: false,
          url: tab.url,
        });
        return;
      }

      geminiLoginTabs.delete(tabId);
      sendWs({
        type: "gemini_rpc_result",
        requestId,
        ok: true,
        ready: true,
        tabClosed: false,
        url: tab.url,
        cookies,
      });
    } catch (err) {
      sendWs({
        type: "gemini_rpc_result",
        requestId,
        ok: false,
        error: String(err?.message || err),
      });
    }
  }
}

async function ensureKeepaliveAlarm() {
  try {
    const existing = await chrome.alarms.get(KEEPALIVE_ALARM);
    if (!existing) {
      chrome.alarms.create(KEEPALIVE_ALARM, { periodInMinutes: 0.5 });
    }
  } catch {
    chrome.alarms.create(KEEPALIVE_ALARM, { periodInMinutes: 0.5 });
  }
}

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm?.name !== KEEPALIVE_ALARM) return;
  if (connectionStatus === "auth_failed") return;
  if (connectionStatus === "connected") {
    sendWs({ type: "ping" });
  } else {
    void connectWs();
  }
});

chrome.permissions.onRemoved.addListener(({ origins, permissions }) => {
  if ((permissions || []).includes("cookies")) geminiLoginTabs.clear();
  for (const pattern of origins || []) {
    if (security.sitePattern(pattern) === pattern) void security.rememberGrant(pattern, false);
  }
  void cancelCurrentTask();
});
chrome.runtime.onInstalled.addListener(() => {
  // Existing broad required grants may survive an unpacked reload; remove
  // wildcard grants. The explicit-grant registry additionally denies them.
  void chrome.permissions.remove({ origins: ["http://*/*", "https://*/*"] }).catch(() => {});
  void ensureKeepaliveAlarm();
  void connectWs();
});

chrome.runtime.onStartup.addListener(() => {
  void ensureKeepaliveAlarm();
  void connectWs();
});

void ensureKeepaliveAlarm();
void connectWs();
