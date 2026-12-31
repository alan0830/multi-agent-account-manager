# 瀏覽器伴侶：最小權限與本機配對（待 Windows 及 Chrome 實機驗收）

基準：MAAM Taiwan 1.1.1 / main `46b5da2`。本次變更不調整 App ID、更新來源、App 版本、既有正式 Release；整合候選版擴大 schema 3 的 DPAPI 保護範圍，但既有憑據封套不變。不使用私有 Pro 功能。

## 變更及使用方式

- 擴充功能的必要網站權限只保留 `http://127.0.0.1/*`，用於本機橋接健康檢查。移除必要的 `debugger`、`tabs`、`webNavigation`、`cookies` 權限。保留側欄、使用者觸發的 activeTab、scripting、storage、alarms 及對受控分頁限制橋接/CDP/中繼資料服務導航的 DNR 權限。Chrome 的 `http://*/*` 及 `https://*/*` **只列 optional_host_permissions**，並非安裝即授權。
- 開啟擴充側欄 → 設定 → 網站授權。貼上完整網址，或按「目前網頁」（未授權時可能讀不到 URL，請貼網址），再按「授權網站」。Chrome 會要求單一通訊協定與主機的授權，授權涵蓋該主機的全部路徑與連接埠，並非只限輸入的 URL。可按「撤銷授權」。自動任務不會替使用者要求新權限。升級舊版本時嘗試移除舊的廣泛權限；執行階段同時檢查明確授權名單及 Chrome 實際權限，僅有舊 wildcard 授權不能讀取任何網站。
- 只對明確授權的目前網站讀取網頁、截圖、剪藏、注入及執行 DOM 操作；跨站導航／開新頁須先授權目標，站點自行重新導向後會重查授權。未授權分頁的 URL／標題不納入傳給桌面端的分頁清單。任務分頁關閉時不得回退到不相關的活動分頁；受控 RPC 必須符合目前使用者啟動的任務 ID 和分頁。
- 移除 debugger 權限後改走既有 DOM 引擎；不再將 CDP 引擎打包或載入。瀏覽器原生可信輸入事件、跨來源 iframe、受限頁面、某些截圖及複雜動態網站操作可能失敗或需要人工接管（要在 Windows Chrome/Edge 驗證）。不重新啟用 debugger 來繞過網站登入或權限限制。截圖仍受 Chrome 的 activeTab 規則與當前分頁檢查限制；不宣稱能原子驗證截圖前後瞬間切換。建議使用獨立的測試瀏覽器 profile，避免將私人頁面加入授權清單。
- Gemini 登入另點「Gemini 登入授權」，只要求 `https://gemini.google.com/*` 與 optional Cookie 權限；普通網站授權不會要求 Cookie。經相互驗證的桌面端發起登入後，才對該次建立的特定登入分頁輪詢。只透過 cookies API 讀取該分頁實際 Cookie store 的 Gemini URL 可用 Cookie，不使用 CDP dump 或任意已登入分頁，完成即消耗此輪詢授權。瀏覽器工作程序重啟、分頁關閉或配對中斷後需要重新發起。實際 Gemini 帳號登入未驗證；必要時使用既有手動匯入流程。
- 桌面端啟用前須有 192-bit 隨機 pairing token（48 位十六進位字元）；停用並儲存即清除、重新啟用會產生新 token，也可主動重置。設定欄顯示遮蔽值，剪貼簿複製仍需使用者主動點選。Windows 的 token 隨 `state/settings` 列受 DPAPI 目前使用者保護（正式 1.1.1 schema 2，整合候選版 schema 3）；本機加密失敗沿用 fail-closed，不改明文。完整跨裝置同步/匯出排除 BrowserBridge 設定與 token，舊同步資料也不得覆蓋本機設定或使已撤銷 token 復活。
- 擴充功能金鑰改存 `chrome.storage.session` 受信任的 extension contexts；本機 profile 不再寫 pairing token。舊 `chrome.storage.local` 欄位中的 token 會移除、不自動帶入；不支援安全 session storage 時配對失敗，不退回明文。使用者必須從桌面端貼入有效金鑰；重啟瀏覽器或重新載入擴充後需重新配對，本次配對可按「清除配對」撤除。先前在 Chrome profile 中的舊 token 可能留有檔案殘跡，升級時請**重置桌面端金鑰**使舊值失效。擴充的 reload 對話快照也改用 session storage 並清理舊 local 快照。
- WebSocket 僅綁 IPv4 loopback `127.0.0.1`，精確驗證 Host、`/ws` 路徑及 Chromium extension Origin（32 個小寫 a-p ID）；拒絕網頁來源、缺少來源、錯誤 Host、查詢字串、重複標頭。由於未打包擴充 ID 隨 profile／路徑變動，不硬編某個 ID；Origin 不是本機程序的安全邊界，金鑰與相互驗證才是。健康檢查不傳任何帳號資訊，不允許 wildcard CORS。
- 新配對協定使用兩個隨機 nonce，HMAC-SHA256 domain-separated client/server proof，相互驗證後才傳帳號或執行命令，不再將 bearer token 送到任意佔用本機連接埠的服務。舊版直接送 token 的擴充會被拒絕；升級後需在 Chrome/Edge 擴充管理頁手動重新載入桌面端重新準備的 bundled extension 一次（新舊配對協定不相容）。這不是加密 WebSocket transport，無法防止有目前使用者權限的程序竊取記憶體/操控瀏覽器，本機活躍代理可轉送流量；不對外綁定、不設定 port forwarding。
- 最多 16 個待驗證連線／8 個已驗證連線；握手 5 秒、challenge/proof 5 秒、30 秒內最多 8 次失敗（到期恢復；合法重新配對也可能暫時被擋）。金鑰重置/停用使舊連線 generation 失效並取消現有 Agent 連線任務；不宣稱能撤銷改設定以前已完成、或已開始執行的外部副作用。稽核分類 `browser_bridge_security` 僅記錄固定事件種類、無 token、Cookie、頁面內容、URL、帳號、任務文字或 API key。

## 自動化測試（均使用虛構資料）

- `node --test scripts/test-browser-security.mjs scripts/test-i18n.mjs scripts/test-fork-release.mjs`：驗證 manifest 最小權限、狹窄且明確的網站授權／撤銷、UI／受控分頁 sender 界線、相互驗證 HMAC 與 session-only 金鑰。既有 i18n 測試也確認側欄三語系鍵一致、每個背景 `trBg()` 有明確 zh-TW 參數。不宣稱第三方服務及動態後端錯誤內容全數翻譯。
- Cargo 測試模組 `browser_bridge::security::tests`（生產程式模組）：`browser_bridge_origin_host_and_path_are_exact`、`browser_bridge_token_rotation_disable_and_generation_revocation`、`browser_bridge_auth_throttle_is_bounded_and_recovers`、`browser_bridge_hmac_pairing_challenge_and_rotation`、`browser_bridge_live_websocket_requires_valid_origin_and_proof`。最後一項在 loopback 臨時連接埠真正建立 WebSocket，驗證錯誤來源拒絕、舊金鑰拒絕、新金鑰相互驗證成功。
- 本地 Linux 環境以獨立 Cargo harness 直接編譯生產 auth 模組，5 項通過；Node 測試合計 14 項通過。未執行完整 Windows/Tauri 程式、未操作 Chrome/Edge GUI、未進行任何測試或實際 AI 帳號登入。正式發布前須補 Windows CI、真實 VM 及擴充功能的實機 QA。

## 待補實機證據

Windows 11 VM：新裝或升級桌面端、從 1.1.1 擴充 reload→重置金鑰→重新配對；瀏覽器重啟驗證要求新配對；停用/輪替後舊 client 斷線；偽造 WebSocket 來源或錯誤 token 被拒，稽核只含固定事件；確認常駐網域權限與 optional 提示畫面；使用測試站點測讀取、剪藏、跨站拒絕、撤銷、DOM 自動任務及截圖；Gemini 使用測試帳號驗證同一分頁 Cookie 存取且不同 profile 不串號。不得在截圖、log 或回報中顯示金鑰、Cookie 或實際帳號資料。
