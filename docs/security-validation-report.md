# MAAM Taiwan 1.1.1 後：安全收斂及 P0 驗收證據（未發布）

基準：正式 `v1.1.1-community` 原始碼 `b1f5ba95247236b293eec34fa77b79fba5878596`，main `46b5da20f4a4a2564d772e87fffac289892769bc`，上游 v0.10.0。本輪僅在 `alan/security-validation` 候選分支工作，六個 App 版本欄位仍為 1.1.1；不可在平常使用的資料目錄測試此候選包。

**發布狀態：禁止發布。** 未取得乾淨 Windows 11 x64 互動 VM、真實測試帳號證據；Alan 已確認暫無 Windows 11 VM，先完成 CI 與安全修正；實機與真實帳號驗證暫緩、尚未通過。RustSec 基準 23 個弱點實例，依序修補 curve25519-dalek、相容 D-Bus、XML、ZIP/Calamine 與 SQLite，使用同一 advisory DB 重掃剩 3 個（均不在 Windows/Linux x64 預設 normal/build graph；完整 lockfile audit 仍失敗），仍為發布阻擋。品質 gate 仍須實際 Windows CI 驗證。此報告把已執行的測試與待驗證分開；候選 branch 的 GitHub PR 提供完整提交、CI 與 artifact 證據。無新 Release、無版本 bump、無 tag 覆寫。

## P0 實際驗收狀態

| 項目 | 已完成或有證據的工作 | 門檻／待驗證 |
| --- | --- | --- |
| 1 安裝卸載 | Linux 下載公開正式 EXE，SHA-256 `d64176c430f58c0748c165c67e6ae28dcb1df43055f5ccc96b3c1b5fcf4b8de6` 完全相符；PE certificate directory 為零，沒有嵌入簽章。候選明確提供兩安裝模式、保留 per-user 路徑、卸載保留資料提示；新增 Windows Server 2025 smoke 腳本。 | 真實 Windows 11 GUI、SmartScreen/UAC 截圖、原作者共存、缺/舊 WebView2、兩模式與 data/callback 清理仍未驗證。 |
| 2 升級與資料 | 1.1.1 既有 CI #4 通過 schema 1→2 DPAPI 測試；候選擴至 schema 3，獨立實際 storage harness 測試、Windows MSVC 型別檢查。 | 1.0.0→1.1.0→1.1.1 全資料實機、跨使用者/機器、強制終止、舊版拒絕讀取、候選 Windows DPAPI runtime 與大型歷史效能。 |
| 3 登入 | 1.1.1 已通過 Cue parser、平台相容性自動測試。 | Muse/Hark/Cue/Dot/Gemini/豆包實際登入、登出、切換、重啟、額度未驗證。**Cue 服務是否接受新 scheme：未知；手動匯入真實登入：未知。** 不以 parser 測試取代實際 callback。 |
| 4 改名 | Alan 已驗證正式 1.1.1 基本改名。候選隔離 alias-only 後端持久化，加入 `session_manager::p0_alias_tests`（proxy/relay/pool/timezone/group、空白、長度、autoAlias、提示詞及預設風險功能）；前端測試及模擬畫面通過。 | 後端 Windows 全 crate 實際執行、各畫面真實更新及逐欄重啟保持；若 proxy template 使用 `{alias}` 則重新連線可能變更展開值。 |
| 5 自動更新 | 候選拒絕被竄改的 2xx manifest、下載完成後再校驗雜湊、失敗清理 partial 不破壞舊快取。擷取真正生產 helper 隔離 Rust 3/3 通過。 | 真實 1.1.0→1.1.1 自動更新 UI、網路斷線、占用安裝包重試與安裝後資料。 |
| 6 同步、匯出與代理 | 本地 Linux sync-server 真實 loopback HTTP/WS 2/2，獨立 proxy failure regression 1/1；取消同步失敗改走直連，並修正已識別的帳號代理解析失敗／中繼降級／背景 Gemini、OAuth、Cookie、群組媒體及 IP 偵測路徑；新增無網路 Rust fixture `p0_configured_proxy_failure_is_not_direct_route`。本機自動核准/切號預設關閉、不從同步啟用，16 隨機字元／長片語提示。 | `.maam` 跨 Windows 使用者、錯誤密碼、雙裝置 Docker 同步、不同出口 IP/TUN/代理故障真實網路、其他路徑完整證據。 |
| 7 zh-TW 視覺 | 1.1.1 與局部修正 Linux Chromium mock 各 17 張圖，修正一般帳號名、額度、重置時間被截斷，正常名字超出 ≤3px，刻意過長保留 tooltip。整合快照另 20 張圖，零 JS page error、外部網路封鎖、假資料。另修正「原樣直髮」用詞。 | 完整 Windows DPI、WebView2、逐頁／動態狀態、實際繁中錯誤訊息截圖。模擬結果不等同 Windows 真實驗收。 |

候選整合 UI 測試：主清單、代理、通訊錄、改名、更新、群聊與安全設定合成 20 張截圖；模擬環境確認三個 MCP 開關及自動核准／切號均預設關閉，風險文字顯示繁中。含前後對照的 34 張合成截圖與獨立整合快照均已私下交付 Alan（非 VM）。

Windows 操作細節、唯讀觀察腳本與 Cue 個別結果欄：[docs/p0-validation.md](p0-validation.md)。本輪不建立真實帳戶，不使用真實憑據，不將帳戶資料、token、Cookie、密碼放入 Git 或報告。

實際本地 sync-server 測試：`cargo test --locked --manifest-path sync-server/Cargo.toml --test integration_test`，`first_only_lock_login_devices_snapshot_events_ws_and_blobs`、`login_dedups_same_device_id_and_stale_offline_same_platform` 2/2 通過（7.12s）。這不是 Docker 或兩台 Windows 客戶端測試。同步代理 regression 的已執行隔離 harness 不含完整 Tauri；整合版 Windows CI 仍需執行。

## P1 安全收斂實作與自動驗證

| 項目 | 原始碼及文件 | 已執行的分項測試（與完整 Windows CI 分開） |
| --- | --- | --- |
| 8 MCP 權限 | `mcp_bridge.rs`、`desktop_tools.rs`、`cloud_sync.rs`、`notes_desktop_tools.rs`；[MCP 安全](mcp-security.md) | 隔離 Rust 政策/授權/輪替 5/5，outbound 啟用限制 1/1；獨立 default-off 查詢/寫入，敏感讀取需可信任核准，HTTP 無互動核准則拒絕。未授權網頁提供的 approved 旗標不能冒充使用者。 |
| 9 Browser Companion | `browser-extension/manifest.json`、`browser_bridge/security.rs`；[瀏覽器安全](browser-security.md) | 實際安全模組隔離 Rust 5/5（真實 loopback WS origin/錯誤 proof/輪替）；4 個 Node 瀏覽器政策測試，optional 網站/Cookie、移除 debugger、session-only 金鑰，相互驗證。需實機 reload、重新配對、驗證 Gemini。 |
| 10 本機資料 | `storage/database.rs`、`observability.rs`、ACL 腳本；[DPAPI 與資料](security-storage.md)、[隱私](../PRIVACY.md) | Linux 實際 storage/providers/observability 隔離 harness 34/34；MSVC 目標 typecheck pass（無 Windows 執行，SQLite 未 bundled）；3 個 Node 診斷測試。Windows schema 2→3、pending 103/回滾、冷歷史、ACL 和 synthetic marker 測試需正式 CI。 |
| 11 公告通道 | `welfare.rs`、`welfare-safety.ts`；[同源與 XSS](external-channel-security.md) | actual module isolated harness 10/10，包含 loopback 307 POST 不送第二來源、cross-origin artwork、秘密錯誤不回顯；3 Node 測試。預設停用，自架有效網址才啟用，同源/禁止轉址、純文字輸出。 |
| 12 供應鏈 | `.github/workflows/windows-community.yml`、[供應鏈、稽核、簽章](supply-chain.md) | SHA pins、actionlint、npm audit/SBOM、sidecar 檔案 digest 已檢查；RustSec 同一 advisories DB 由 23→22→17→15→3（Windows/Linux x64 預設 graph 0）；相容 D-Bus 定向 Linux check、Office parser 實際來源隔離測試 10/10、SQLite 36/36 均通過，MSVC 目標型別檢查成功。剩餘三項 optional Pro keyring/D-Bus 無相容修補版本；完整 audit 未放行，尚不可發布。PowerShell 腳本僅 Linux parser 4/4通過，runtime 留待 Windows。 |

整合本地檢查：`npm run build` 成功（既有 bundle 大小警告），`node --test scripts/test-*.mjs` 28/28 通過；`npm run version:check` = 1.1.1，Cargo metadata 鎖定檢查通過，35 個變更 Rust 檔案 rustfmt 語法解析通過，actionlint 與 PowerShell parser（4/4）通過。首次完整 `cargo fmt --all --check` 不通過（含缺少私有 overlay 與既有格式差異）。後續僅針對私有模組宣告設定 rustfmt skip、公開原始碼實際執行格式化，使用 2 空格縮排；本機 `cargo fmt --all --check` 已通過，31/31 Node 測試通過（含 exact test executable 與零測試拒絕 fixture）；Windows CI 品質門檻與 Clippy 尚待重新驗證。

第一次 CI #5（52922371623）前端 26/28：Windows CRLF 造成兩個工作流程結構測試失敗；修正後 CI #6（52924065578）前端 29/29、前端建置成功，Rust 編譯 E0533 使候選製作停止。兩次已發布版本 smoke 均通過 Windows Server 2025 hosted runner 的 1.1.1 清潔安裝、1.1.0→1.1.1 升級（測試筆記與 marker），但非 Windows 11 互動 VM 全資料升級。已修正 struct variant 及 overlay-only wrapper 後啟動 CI #7（52925268810），候選 EXE 尚待驗證。CI #7 的 18 組 Rust 測試執行 116 次（108 個不同測試名稱），全數通過，包括 Windows DPAPI 2→3 遷移／pending cleanup／tampering、MCP、Browser Bridge、帳號改名與更新封套。PowerShell ACL 合成 fixture 的安全 ACL 通過、廣泛讀取 ACE 正確拒絕，但預期的子程序 exit 1 保留於 LASTEXITCODE，導致 CI wrapper 回傳非零；修正成功路徑明確 exit 0（仍保留所有斷言），候選 EXE 尚未建置。

這些分項 harness 的成功不是整份 Tauri Windows 程式成功；實際 runner job/步驟、候選 artifact 和雜湊以 GitHub Actions 對應提交為準。供應鏈失敗不可忽略，也不以整體 CI 紅燈隱藏成功的獨立測試。

## P2 先給方案（未執行）

[OCI ARM64 自建 sync-server、Tailscale/Caddy、備份還原、macOS Keychain/Linux Secret Service、上游固定 commit 合併手冊](next-platform-plans.md)。
Windows 簽章選項在[供應鏈文件](supply-chain.md)，未申請、購買或配置服務。沒有部署 OCI、建立公開服務、建置或宣告 macOS/Linux 支援。

## 正式發行草稿（尚未決定版號／未核准）

安全授權預設及資料庫 schema 已有向後相容範圍上的變化，**建議 Alan 選 1.2.0**；若只做驗證與修正才採 1.1.2。選定後才能統一 bump 版本欄位；建議 tag `v1.2.0-community`（或 Alan 決定的 `v1.1.2-community`），先確認不存在，不覆寫任何 tag/Release。

草稿內容：

- Windows DPAPI 擴大至資料庫所有 JSON payload，保留舊憑據封套。舊 schema 1/2 可遷移，新 schema 3 不可直接降回舊版；先備份和加密匯出。
- 本機 MCP／瀏覽器伴侶最小權限、敏感讀取核准、金鑰輪替、限速及稽核；瀏覽器擴充需重新載入、重設金鑰、重新配對。
- 公告與福利僅適用明確設定的同源自建同步服務，禁止跨源 token 傳遞與不安全外部內容。
- 同步和代理 fail-closed 收斂、備註名稱獨立修改、繁中排版及風險警告；維持自主更新和獨立 App ID。
- 鎖定建置、稽核/SBOM、Windows 安裝/升級 smoke 證據與已知限制。

候選 artifact digest 尚須建置後核對；**候選無有效更新 manifest，並非正式發布檔案**。完成 P0、依賴漏洞修補/可達性審查及其餘 gate 後，才建立正式候選版本及最終可發布 artifact，附 hash、CI、tag 和本草稿請 Alan 核准，不直接發布。
