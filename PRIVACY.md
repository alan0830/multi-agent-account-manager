# 隐私与网络请求说明（PRIVACY）

> **Alan 的臺灣獨立社群版**：目前正式發行 Windows x64，獨立 Releases
> 更新來源，不使用原作者私有前端熱更新及版本政策。下列「下一版」安全收斂
> 尚待驗收，不代表 1.1.1 正式版已具備。發行方式見
> [臺灣社群版發行指南](docs/alan-community-release.md)。

## 臺灣測試分支：本機資料與診斷收斂

- DPAPI 使用目前 Windows 使用者金鑰，SQLite schema 3 逐列保護所有 JSON
  payload（含設定、API/OAuth/同步憑據、本機 MCP/Browser pairing token、
  聊天與任務、筆記、群組）。不等同 SQLite 整檔或全磁碟加密；
  資料庫表結構、owner/id/position 與密文大小仍可觀察。
- WebView2/瀏覽器 Cookie、網站快取、Chrome 擴充端儲存、媒體附件、
  sing-box 外部程序執行設定 JSON、手動下載/匯出及第三方程序仍有未加密範圍。
  遷移、效能、ACL 與備份限制見 [安全儲存說明](docs/security-storage.md)。

### 本機服務、同步權限及對外通道（下一版）

- MCP 與 Browser Bridge 只綁定 loopback，預設關閉；查詢／寫入授權分開，敏感桌面讀取須依核准模式處理。token 支援輪替/撤銷、失敗速率限制。連線不送真實憑據給日誌，已執行中的外部操作不保證可撤回。
- Browser Bridge 以 nonce-bound HMAC 相互配對；Chrome/Edge 私人網站、Gemini Cookie 另需明確可撤銷的選擇性授權，不再使用 debugger。擴充功能 session-only 金鑰重啟後需重新配對。詳見 [MCP 安全](docs/mcp-security.md) 與 [瀏覽器伴侶](docs/browser-security.md)。
- MCP、Browser Bridge 本機 token/授權、電腦控制與自動核准/自動切號授權不跟隨完整同步。跨裝置匯入的新 MCP 伺服器或變更過的命令/網址預設停用，需重新明確啟用。
- 公告、贊助商與福利在未儲存有效的自建同步伺服器設定時不連線。啟用後僅使用該設定同源（scheme、host、port），不使用已知上游官方服務、拒絕轉址、不同來源同步 bearer 不傳送。公告內容純文字、圖片同源無 bearer 限量載入，合規外部 HTTPS 連結僅由使用者明確點擊開啟。見 [外部通道](docs/external-channel-security.md)。
- 同步 HTTP 請求若失敗，沿原網路路徑重試並提示錯誤，不另建無代理的直接連線。AI 網頁/代理/TUN 實際出口、各平台真實登入仍需乾淨 Windows 11 VM 驗證。

### 本機 Office 附件解析（下一版）

- 解析器修補及新增 ZIP 檔案成員數、單檔與合計展開大小、路徑與 CRC 檢查。驗證資料串流讀取，不將 ZIP 成員解壓成磁碟檔案；可能拒絕超出上限或不合規文件。這不是完整程序沙箱，仍應避免不可信附件。詳見 [供應鏈說明](docs/supply-chain.md)。

### 診斷記錄與匯出欄位（下一版）

- 常駐 `diagnostics-v2.log` / `diagnostics-v2.log.1`：UTC 時間、事件層級、
  固定應用程式分類、程式控制的事件文字/狀態。帳號稽核只包含平台家族、
  經驗證短 UUID 前綴、固定操作及結果；不含原始錯誤、Cookie 名值、登入
  別名/電子郵件、Token、API key、同步密碼或 URL。MCP/Browser Bridge
  稽核只記預定義操作及結果，不含請求內容。App 自己的 runtime stderr
  僅固定原始碼事件模板及模組，不格式化動態值。
- 診斷預覽/本機手動匯出：版本、平台、作業系統/架構、總帳號數及登入帳號數、
  平台家族（自訂及外掛平台只用粗分類）的帳號計數、群組/外部成員/代理池數、
  relay/protocol transport/自動核准/防睡眠等啟用狀態、官方帳戶及 Pro 狀態
  （fork 未配置官方伺服器）、同步提供者類別/自動同步/統計狀態、記錄行數/
  大小、固定事件文字。**不包含自由文字問題摘要**。只在手動匯出時寫到
  選定目錄或 app data，不自動上傳。
- 協定擷取預設關閉；啟用時只收集有限事件。新
  `protocol-capture-v2.json` / `maam-protocol-metadata-*.json` 只含
  匯出時間、視圖/事件計數、平台家族及每視圖固定事件類別（fetch/XHR/
  WebSocket/點選）、HTTP 方法、路由類別（授權/上傳/其他）、HTTP 狀態碼，
  腳本線索數為 0。**不包含** URL、原始請求/回應、標頭、正文、Cookie、表單、
  頁面內容、WS 訊框、二進位片段、腳本原始碼、帳號別名、UUID 或自由文字
  錯誤。Rust 匯出端再次白名單投影，不信任網站提供的擷取值。
- 舊本機 `diagnostics.log`、`diagnostics.log.1`、`page_error_diag.log`、
  `protocol-capture.json` 啟動時嘗試以 Windows DPAPI 保護原始位元組，不再讀入、
  附加或匯出。若無法保護則保留原檔並記固定警告；早先外部匯出、系統快照/
  備份/crash dump、其他網站/程序的原生日誌不在控制範圍。不可宣稱歷史明文已
  安全抹除，也不能保證第三方或同使用者惡意程式不留資料。
- 官方手動診斷上傳端點如有配置，僅傳環境摘要及安全記錄、當日匿名 ID（及
  同源官方帳號授權時的認證 HTTP 標頭，不寫入報告正文）；診斷 HTTP 客戶端
  不追蹤重新導向。臺灣社群版未配置官方服務，僅支援本機預覽及匯出。


本文档列明叠号（`multi-agent-account-manager`）官方版与社区版的构建差异、出站网络请求清单、默认状态及验证方式。

## 一、官方版与社区版的区别

| 项目 | 社区版 (`community-*`) | 官方版 (`account-manager-*`) |
| --- | --- | --- |
| 源码来源 | 仅本公开仓库（对应 Release tag 的 commit；`SHA256SUMS-community.txt` 校验 EXE，不是源码 commit 记录） | 本公开仓库 + 构建时注入的私有扩展（Pro 功能） |
| `DIEHAO_SERVER_URL` | 未注入（空） | 已注入官方服务地址 |
| `DIEHAO_PRO_PUBLIC_KEY_B64` | 未注入（空） | 已注入 Pro 验签公钥 |
| `MAAM_RELAY_URL` | 未注入（空） | 已注入中转地址（如配置） |
| 私有 sidecar (`social-bridge`) | 不包含 | 包含 |
| 可选使用统计（遥测） | 无上报地址，功能隐藏 | **默认开启**；可在设置 → 网络与诊断 →「隐私与统计选项」中关闭 |
| 校验方式 | `SHA256SUMS-community.txt` + 自行从公开源码编译 | `SHA256SUMS.txt` |

## 二、出站网络请求清单

| 类别 | 目标地址 / 域名 | 发送字段 | 默认状态 / 触发条件 | 关闭方式 | 加密 / 留存说明 |
| --- | --- | --- | --- | --- | --- |
| AI 平台连接 | 各平台官方域名（Muse / Hark / Cue / Dot / ChatGPT / Gemini / Claude 等） | 用户在相应平台内的登录 Cookie、请求正文与附件 | 仅用户添加/打开账号或发起对话时 | 不添加或移除对应账号 | 直连或经用户配置的代理，不经过叠号服务器 |
| 云同步 / WebDAV | 用户配置的自建服务 / WebDAV 地址，或官方同步服务（仅官方版） | 端到端加密密文、设备元信息 | 默认未登录 / 未启用 | 设置 → 云同步中退出或关闭 | 客户端 E2EE 加密，口令仅在本地保管，服务端不保存口令 |
| 可选使用统计（遥测） | 官方版 `${DIEHAO_SERVER_URL}/v1/telemetry/batch` | 当日轮换的临时匿名 ID（`day-<32位hex>`，不写盘）、版本号、平台、架构、语言、功能使用计数 | **默认开启**（官方版） | 设置 → 网络与诊断 → 展开「隐私与统计选项」→ 取消勾选「可选使用统计」立即停止 | **不携带云账号 Bearer Token**，不含账号、Cookie、对话正文、提示词或代理地址；社区版无此请求 |
| 手动诊断日志上报 | 官方版 `${DIEHAO_SERVER_URL}/v1/diagnostics/report` | 临时 ID、版本、平台、环境摘要、固定事件记录；下一版不包含自由文字简述 | **仅用户手动点击**「一键上报日志」时；臺灣社群版没有此端点 | 不点击即永不发送；支持先预览或仅导出本地文件 | 下一版限制原始资料进日志，详细字段见上方；旧日志、第三方日志不保证已脱敏 |
| 公告与赞助商 / 福利 | 官方版 `${DIEHAO_SERVER_URL}/v1/announcements/latest`、`/v1/sponsors/latest`；臺灣候選版只用已配置自建同源 | 公共配置；需認證的福利操作僅送同源 bearer、必要欄位 | 社群版預設無請求，只有明確設定自建同步才啟用 | 移除或停用自建配置；官方版另有介面選項 | 候選版無轉址、不附其他來源的 token，內容純文字 |
| 应用更新 / 前端热更新 / 站点适配 | GitHub Releases (`latest.json` / `latest-community.json`)；官方版另有 `${DIEHAO_SERVER_URL}/v1/releases/latest` 等 | 无账号 Cookie 或对话数据 | 检查更新时 | 社区版仅查询公开 GitHub Releases（独立发布页 `vX.Y.Z-community`） | 产物附带 SHA-256 校验，热更新与适配器经 Ed25519 签名校验 |

## 三、如何自行核验

1. **校验安装包哈希**：下载 GitHub Release 中的 `SHA256SUMS.txt`（社区版为 `SHA256SUMS-community.txt`），运行 `sha256sum -c SHA256SUMS.txt`（macOS 可用 `shasum -a 256 -c SHA256SUMS.txt`）。
2. **自行编译社区版**：克隆本公开仓库到对应 commit，不设置任何私有变量，直接执行：
   ```bash
   npm ci
   node scripts/fetch-sing-box.mjs
   npm run tauri -- build --config src-tauri/tauri.desktop.conf.json
   ```
3. **抓包确认遥测可关闭**：在设置 → 网络与诊断 → 展开「隐私与统计选项」中取消勾选「可选使用统计」后，代理工具中将不再产生任何 `/v1/telemetry/batch` 请求（社区版始终无此请求）。
4. **验证云同步加密**：开启云同步后可抓包或查看自建服务端数据库，同步正文为密文，不含明文 Cookie 或聊天内容。
