# MAAM Taiwan 公告、贊助商與福利通道安全（下一版候選）

本文件描述 1.1.1 後的測試分支安全修正。尚未發布下一版，未測試真實福利帳號或 Windows GUI。

## 彈性但預設停用

- 冷啟動、尚未設定自架同步服務、選用 WebDAV/HTTP/其他同步供應者時，公告、贊助商與抽獎不發出網路請求；前端不呼叫相關讀取 IPC，也不顯示公告中心入口。後端命令獨立檢查，不依賴前端隱藏。
- 只有已儲存而有效的自架同步設定才啟用。使用 HTTPS，開發測試可用 localhost／127.0.0.1／[::1] 的 HTTP。拒絕含 URL 使用者資訊、查詢、片段或控制字元的基底網址、不使用任何內建官方福利網址，而且明確拒絕已知上游 diehao.top（含子網域）、ldjx7.dpdns.org 及編譯期官方來源。
- 設定的自架服務為唯一請求目標；即使登入另一個同步帳號，也不會把其 token 傳往不同 scheme、host 或 port。目標服務自己的設定 token 可以使用；未登入時僅能讀伺服器允許的公開福利，不允許報名、領獎、綁定郵件等需 bearer 的操作。
- HTTP 一律不自動跟隨 3xx（含 HTTPS→HTTP、跨網域、同網域換路徑），請將設定網址填為最終 API 路徑；避免 bearer、郵件、驗證碼等重送到非預期的位置。手動填寫自架註冊驗證設定的 health 查詢仍可進行，但不傳同步 bearer，也拒絕已知官方網址。
- 伺服器設定/帳號切換後，舊前端福利資料與進行中 refresh 結果不再沿用（後端 cache 同樣按網址/憑據指紋區分）。既有已發出的請求無法取消其網路傳輸；不會改送新設定來源。

## 內容與 URL 安全

- 公告標題、內容、按鈕文字均以純文字 HTML 跳脫，不解析公告中的 HTML、Markdown 或腳本。後端過濾公告 action URL，前端在渲染與點擊時再次驗證；只允許絕對 HTTPS、無使用者資訊、無控制字元與無反斜線的網址，不開啟 javascript、data、file、HTTP、相對網址。
- 贊助商遠端圖片限選定自架服務同一來源，不附 bearer、不跟隨轉址，避免對任意第三方網路發起圖片請求；支援既有受限 raster data image，拒絕 SVG data image，遠端圖片串流限量避免先讀取任意大的回應。
- 明確點擊合規 HTTPS 外部連結仍可由系統瀏覽器開啟，不會由本應用程式附帶自架同步 token。目標網站、作業系統、瀏覽器 Cookie 及開啟後的網站轉址由其管理；不能保證外部網站安全。
- 伺服器可回傳反射秘密的錯誤字串，因此福利 POST 錯誤只顯示 HTTP 狀態，網路錯誤省略 URL，外部連結失敗不記錄 URL、折扣碼或伺服器錯誤內容。

## 自動驗證

- Windows CI 建議執行 `cargo test --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc welfare::tests`。測試涵蓋未設定時空結果、來源 scheme/host/port 不同時拒 token、實際本機 307 POST 不連第二來源、禁止贊助圖片跨來源、公告不安全 action URL、錯誤不回顯秘密。
- `node --test scripts/test-welfare-safety.mjs`：3 項測試，含 link URL 驗證、自架 opt-in、公告所有渲染處的 HTML 轉義及點擊 guard。
- 本次 Linux 獨立 harness 直接包含實際 `welfare.rs`、複用本專案同源比較及 TLS builder，使用 reqwest 0.13.5；10 項 Rust 測試全部通過，包括真實 loopback HTTP redirect、圖片跨來源拒絕及錯誤不回顯。
- 本次 `tsc --noEmit` 與 Node `test-i18n.mjs` + `test-welfare-safety.mjs` 共 11 項測試通過。完整 Tauri/Windows CI、真正自架服務 UI 與網路追蹤結果須等整合驗證。測試只使用虛構 bearer 與本機 loopback，未送往外部伺服器。

## 已知限制

此範圍只處理公告/贊助商/福利及其共用 health client，不改變一般自架同步、更新通道、瀏覽器伴侶、DPAPI 或正式版識別。自架管理員仍控制 API 內容、自架服務仍須可信。URL 同源比較並非對所有 DNS 重新綁定、系統信任的 TLS 攔截或伺服器端轉送的防護，不應將任意第三方服務填作自架服務。HTTP loopback 僅供本機測試。
