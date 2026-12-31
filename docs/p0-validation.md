# MAAM Taiwan P0 驗收紀錄與 Windows 實測手冊

基準：2026-12-31 的 `v1.1.1-community`（Release 原始碼 `b1f5ba9`；main `46b5da2`，整合上游 v0.10.0）。
這輪在獨立測試分支開發，**版本尚未由 Alan 決定；不發布 Release、不覆寫既有 tag、不動原作者資料**。

## 目前實證與未通過發布閘門

| 項目 | 已有證據（截至 2026-12-31） | 真實環境仍需完成 |
| --- | --- | --- |
| P0 #1 安裝、解除安裝 | 1.1.1 的公開 EXE 在 Linux x86_64 下載並核對 SHA-256 與 manifest，皆符合。基準 Windows [CI #4](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52896142225) 完成 NSIS 打包；[正式發布流程](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52900809765) 驗證同一 artifact。 | 未取得乾淨 Windows 11 x64 VM、SmartScreen 截圖、GUI、兩個安裝模式、WebView2 缺失/舊版、原作者共存、解除安裝選項及註冊表實測。基準 NSIS 未明確設定 both（Tauri 預設 currentUser），不能把 perMachine 功能當作已驗證。 |
| P0 #2 遷移、升級 | CI #4 通過 `windows_dpapi_migrates_legacy_sqlite_credentials_and_backup`、`windows_dpapi_invalid_legacy_row_rolls_back_migration`、`windows_dpapi_roundtrip_and_lazy_file_migration` 等 Windows 目前使用者 DPAPI 測試。基準測試含 v1→2、VACUUM/WAL、虛構憑據掃描及錯誤回滾。 | 1.0.0→1.1.0→1.1.1 實機資料逐項比對、殺程式中斷及跨 Windows 使用者/機器解密失敗仍未驗證；候選版加密範圍擴大至 schema 3；新增 schema 1/2→3 遷移、清理 retry/rollback、損壞資料及歷史 payload 測試，須另測 Windows，不能引用基準成功代替。 |
| P0 #3 真實平台登入 | CI #4 通過 `protocol_cue::tests` 等本地解析/帳號角色相容性測試。 | **Cue 伺服器會否接受 `maam-taiwan-cue://`：未知。手動匯入真實測試憑據是否可用：未知。** Muse、Dot、Gemini、豆包、Hark、Cue 真實登入登出、重啟、帳號隔離、額度/重置時間與地區限制全部未做；不可宣稱成功。 |
| P0 #4 改名 | Alan 已確認 1.1.1 基本改名功能正常並核准發布；未提供代理等逐欄證據。Linux 實跑 `npm run build`、`node --test scripts/test-i18n.mjs scripts/test-fork-release.mjs`：10/10 通過，包含改名 HTML、跳脫、驗證與最小 IPC 參數。候選版新增 `session_manager::p0_alias_tests`，同一生產用後端 alias-only 儲存路徑測試代理/relay/池、時區、分組、auth、配額與重載；另驗證 metadata 不覆寫手動名稱、UTF-16 60 字元、空白/不變不寫入，含預設風險功能關閉測試。 | 新 Rust 測試待完整 Windows CI；實機多欄位、所有顯示位置、重啟與不重新登入仍需記錄。 |
| P0 #5 自主更新 | CI #4 已通過 `updater::tests`。候選版修正中途失敗後暫存檔清理、完成後重新讀取 SHA-256 再升格、目的檔無法置換時保留舊快取。Linux 將原樣生產 helper、實際 SHA 函式與三個新 Rust 測試取出獨立執行，`p0_update_bad_digest_and_cancelled_part_never_promote`、`p0_update_destination_failure_cleans_partial_for_retry`、`p0_update_manifest_tampering_is_visible_and_rejected` 3/3 通過。非完整應用程式、非 Windows。 | 實機 1.1.0 自主更新至 1.1.1、重啟資料保留、錯誤畫面、真實斷線/安裝包被占用的重試仍未驗證。 |
| P0 #6 同步、匯出與代理 | Linux 執行 `cargo test --locked --manifest-path sync-server/Cargo.toml --test integration_test`：`first_only_lock_login_devices_snapshot_events_ws_and_blobs`、`login_dedups_same_device_id_and_stale_offline_same_platform` 2/2 通過（7.12 s，真實 loopback HTTP/WS 伺服器，但非 Docker、非 Windows 裝置）。既有程式有 `sync_bundle::tests::encrypt_decrypt_roundtrip_and_wrong_passphrase`、`self_hosted_sync::tests::sync_event_payload_encrypt_decrypt_roundtrip_and_wrong_passphrase`、`proxy_bridge::tests::pool_router_does_not_failover_non_dynamic_and_blocks_direct` 等相關測試；需候選 CI 證據。 | 真實兩個 Windows 使用者互匯、Docker 兩裝置、伺服器僅 ciphertext、逐帳號出口 IP、TUN 需提升權限、代理失效不得直連、繁中警告與預設值實機仍未驗證。 |
| P0 #7 繁中視覺 | Linux 前端正式建置，10 項 Node 回歸測試通過：語系判斷、切換持久、翻譯 key/placeholder/動態模式、瀏覽器伴侶 key、逃逸相關基本測試。 | 逐頁繁中 Windows 螢幕截圖、DPI/版面溢出、動態錯誤及範本 UI 實測仍未完成。 |

**實測限制**：現有工作環境為 Linux cloud computer，沒有 Windows 11 互動 VM、沒有平台測試帳號。CI Windows runner、Rust 測試、Linux loopback/fixture 測試均不可冒充 Windows 11 GUI、SmartScreen 或真實平台登入。以下是待執行程序及證據欄位，未執行的項目保持「待驗證」。

### 已核對的公開 1.1.1 Release（Linux，不執行）

- [Release](https://github.com/alan0830/multi-agent-account-manager/releases/tag/v1.1.1-community)
- `maam-taiwan-community-windows-x64-setup.exe`：25,537,575 bytes；SHA-256 `d64176c430f58c0748c165c67e6ae28dcb1df43055f5ccc96b3c1b5fcf4b8de6`。
- `latest-community.json`：SHA-256 `cc642684bf40ba396f9da537d074f9c78c01eb31410c5d492dcdb45a1a4b8c5b`，確認 `edition=community`、`version=1.1.1`、唯一 Windows 安裝檔名、檔案大小、SHA-256 與 fork Release URL 一致。
- `sha256sum -c SHA256SUMS-community.txt`：OK。下載自公開 Release，不從第三方取得，不是安裝測試。SHA-256 不是程式碼簽章。Linux 靜態 PE optional header 檢查：PE magic `0x10b`（NSIS 安裝 stub）、certificate directory offset/size 均為 0，沒有嵌入式 Authenticode 憑證；非 Windows `Get-AuthenticodeSignature` 或 SmartScreen UI 實測。
- Node 前端測試：10 passed、0 failed；TypeScript/Vite 正式建置成功（僅既存 bundle 大小提示）。
- `cargo metadata --locked --no-deps` 成功；改動 Rust 來源可經 rustfmt 語法解析。此環境缺 GTK/WebKit 系統套件，不能據此宣稱整套 Tauri Rust 已編譯及通過測試。完整 Windows CI 必須另外確認。

## 實機測試前的隔離與證據保護

1. VM 使用新的 Windows 11 x64 快照，無生產資料；建立兩個 Windows 本機測試使用者 A、B，最好另有第二台乾淨 VM。啟用虛擬化快照/還原能力。測試期間勿連正式使用者資料目錄或瀏覽器 profile。
2. 測試帳號由 Alan 在 VM 中登入，使用者自己輸入密碼/驗證碼，勿貼進對話、GitHub、log 或測試報告。所有 SQLite/代理/同步夾具僅用虛構資料；`example.invalid`、保留範例 IP、loopback 不對真實服務送請求。真實平台登入相關畫面一律遮蔽帳號資料、憑據、OAuth 回呼 query、Cookie、API key、同步密碼與 IP。
3. 建立證據資料夾（不放應用程式 DB、匯出檔、WebView profiles 或診斷原檔）；僅記錄成功/錯誤訊息去識別版、SHA、測試代號、Windows 版本、作用範圍、截圖。需要提供日誌時先審查脫敏後內容。
4. 開始每次測試之前復原合適快照。保持原作者版資料獨立，不複製原作者資料到 fork。每一次卸載/破壞性測試僅作用於測試 VM 和虛構資料。
5. 每個測試寫 `PASS / FAIL / NOT VERIFIED`、執行日期、本地測試使用者 A/B（代號，不是真名）、確切版本與安裝包 SHA、相關截圖（遮蔽後）及重現步驟。未提供 VM / 帳號 / 交互測試證據，不可改為 PASS。

## #1：乾淨 VM 安裝與解除安裝

先從上述 Release 下載固定檔名安裝檔與 `SHA256SUMS-community.txt`。**不要執行錯誤雜湊的安裝包，不要關閉 SmartScreen/Defender 或忽略來源。** 簽章狀態與 SmartScreen 提示分開記錄。

以下 PowerShell 為讀取證據，比對 ZIP 或 EXE 的 SHA 不需要先執行 EXE。將本 repo 的 `scripts/p0-observe-windows.ps1` 放入測試 VM 的工作資料夾（不需要變更執行原則）；它只收集精確 MAAM Taiwan 登錄項、安裝位置類別、檔案存在性、Windows/WebView2 版本、兩個 callback handler 的不可逆指紋及安裝檔 SHA/簽章狀態，不讀取資料內容或原作者檔案，也不修改系統。

```powershell
Get-FileHash .\maam-taiwan-community-windows-x64-setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS-community.txt
Get-AuthenticodeSignature .\maam-taiwan-community-windows-x64-setup.exe | Select-Object Status
.\scripts\p0-observe-windows.ps1 -Phase before -Installer .\maam-taiwan-community-windows-x64-setup.exe -ChecksumFile .\SHA256SUMS-community.txt
```

兩者 SHA 相等且來源正確才開始 VM 安裝。基準先測 currentUser；若安裝模式沒有所有人選項，紀錄基準不提供此模式。候選包提供 both 時，在兩份乾淨快照各跑 currentUser、allUsers，記錄 NSIS 模式畫面與 UAC 提示，覆核：

- 預設目錄類別分別為 LocalAppData/Program Files 下獨立 `MAAM Taiwan`，含 `maam-taiwan.exe` 與 `uninstall.exe`；開始功能表、工作列/系統匣、Windows 已安裝應用程式名稱一致。
- 啟動後 `%APPDATA%\io.github.alan0830.maam` 出現；若同 VM 裝原作者版，兩個程式皆可同時啟動，兩邊各用自己測試帳號登入且狀態獨立。不要同時進行同一帳號 OAuth。
- Cue callback 是 runtime 註冊（執行 Cue 系統瀏覽器登入流程時），乾淨啟動不一定出現。觸發後只比對 registry handler 是否指向該產品；記錄原版 `cuedev` handler 指紋未改變。不要為測試任意註冊真實機器的另一個 handler。

```powershell
.\scripts\p0-observe-windows.ps1 -Phase installed
```

在測試 VM 做兩次獨立解除安裝：一次不勾選刪除使用者資料，另一次在可還原快照勾選。現有 NSIS 有資料刪除選項，預期不勾選保留資料；勾選只清除 fork 的 roaming/local data。明確檢查兩者的 GUI 文案、執行後目錄與 registry：

```powershell
.\scripts\p0-observe-windows.ps1 -Phase after-uninstall
```

安裝資料與解除安裝項應消失；fork handler 指向本安裝時才刪除，原版 handler 不受影響。runtime callback 位於 HKCU；以其他 Windows 使用者曾自行啟動 Cue 登入再移除 allUsers 安裝時，需分別確認各使用者的 handler 清理；不應自動掃描/刪除其他 profile 或聲稱全機所有使用者皆已清除。以實際登入的測試使用者執行 observer。驗證 fork 專屬開始功能表與開機啟動項清理，不能僅憑 registry 路徑不存在視為已測 GUI。另一快照缺/舊 WebView2：以乾淨的測試 OS 映像或核准的 VM 快照測 runtime bootstrap/提示及 retry，**不要在生產機移除 WebView2 或關閉系統保護**。若 Windows 11 映像無法提供缺失狀態，記錄未驗證而非模擬成功。候選版也移除上游 WebView2 參數中停用 msSmartScreenProtection 與 GPU sandbox 的設定；這是 WebView 瀏覽器隔離選項，並不等同於已驗證 Windows 安裝程式的 SmartScreen 提示。

## #2：升級、資料遷移與跨使用者

- 1.0.0 沒有公開 stable Release；保留的 [1.0.0 Actions artifact](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52745989856/artifacts/18240691111) 在有效期內使用，先核對內附 SHA；必要時從固定 1.0.0 commit 重建只供測試，不發布 tag。1.1.0 [Release](https://github.com/alan0830/multi-agent-account-manager/releases/tag/v1.1.0-community) 和 1.1.1 依序升級。
- 每次安裝前先關閉 app、在 Windows 使用者 A 做虛構測試資料的 `.maam` 加密匯出及 VM 快照；用一致的虛構帳號備註、代理 URL/Relay/池（分別不同帳號）、時區、分組、聊天、筆記與設定建立清單，每一跳檢視原資料完整性。不要把真實 Cookie/API key 直接放在測試夾具。
- schema 1 遷移由 `windows_dpapi_migrates_legacy_sqlite_credentials_and_backup` 等 Windows Rust 夾具建立真實舊 schema、替換成虛構明文、使用生產 DB open 路徑遷移、核查 schema、全部憑據及備份。測試 1.1.1 得 schema 2；候選版以 schema 3 保護全部 SQLite payload，接收 schema 1/2 作遷移；schema 2 相容性只代表可升級，不代表已升級資料可被舊版讀取。新增的 Windows `windows_dpapi_schema2_history_notes_tasks_and_fast_path`、`windows_dpapi_schema2_migration_rollback_and_pending_cleanup_retry`、`windows_dpapi_schema2_rejects_bad_cold_history_without_rewriting_or_losing_rows`、`windows_dpapi_schema2_refuses_plaintext_credential_tampering` 等在候選 CI 獨立記錄。
- 額外 VM fixture 測試：在**只含虛構資料**的 app data 中以本機 SQLite 工具查 `PRAGMA user_version;`、`PRAGMA integrity_check;`，確認關閉 app 後 DB/WAL 已清理；不要匯出 table 內容。以僅含 synthetic marker 的 DB 查 binary 是否仍含已知字節，報告只寫是否找到 marker 而不貼檔案。以 VM 快照復原，於測試中途終止**測試 app**，重新啟動確認資料完整、fail closed/重試且不會重新明文落盤。候選版使用 pending-cleanup schema marker 103，未完成清理的 DB 不可被舊程式開啟；恢復會走遷移重試，不需要人工改 schema 數字。
- 使用者 A 建立虛構憑據及設定，再複製**僅 fixture 的 DPAPI 保護檔案**到 B/第二台 VM 的測試路徑。先保留 B 空白快照；候選版新增的 `scripts/audit-webview-acl.ps1` 只讀取 WebView cookie 目錄 ACL 而不讀 Cookie 內容；`scripts/test-webview-acl.ps1` 為 synthetic guard，需 Windows 實跑；真實目錄 ACL 不合預期仍需在測試 VM 解決。確認新 app 明確報錯，不能靜默清空/以空 store 覆蓋，並提示回到原 Windows 使用者匯出。不要把 A 登入權杖/DPAPI master key 搬過去。用 A 支援的加密匯出/同步格式到 B，用正確密碼匯入（錯誤密碼必須失敗）。
- **降版不支援**：舊版不能安全讀取已遷移的 schema。不要把安裝包降至早於 schema 的舊程式指向新資料；基準 1.0.0/1.1.1 已拒絕 >2 schema，候選 schema 3 不可用 1.1.1 開啟，只能回到舊程式與對應舊資料的 VM 快照/備份。Windows DPAPI 綁定原使用者，跨使用者/機器不使用資料夾複製當作可攜備份。

## #3：真實測試帳號（Cue 獨立欄）

每個內建平台至少一個測試帳號；需要驗證多帳號切換時，另外準備第二個測試槽位／帳號。測試帳號由 Alan 控制，避免任何未經核准的服務登入。不可把登入資料提供給 CI。

| 平台 | 登入/登出 | 重啟保留 | 切換不串號 | 額度/重置/限制（適用者） |
| --- | --- | --- | --- | --- |
| Muse | 待驗證 | 待驗證 | 待驗證 | 待驗證 |
| ChatGPT Dot | 待驗證 | 待驗證 | 待驗證 | 待驗證 |
| Gemini | 待驗證 | 待驗證 | 待驗證 | 待驗證 |
| 豆包 | 待驗證 | 待驗證 | 待驗證 | 待驗證 |
| Hark | 待驗證 | 待驗證 | 待驗證 | 待驗證 |
| Cue | 待驗證 | 待驗證 | 待驗證 | 待驗證 |

每平台記錄：選平台→新增測試帳號→正常登入→確認狀態與可用額度/重置時間→完全結束 app 並重開→切換不同槽位確認各自測試身份→登出只影響該帳號。Grok 若測，使用自訂網站預設；不把內建 Grok Bot 視為已支援。

**Cue callback 專項（目前結果：均未驗證）**
1. 原作者版與 fork 先分别關閉 OAuth 流程，記録兩邊 registry 指紋。
2. 從 MAAM Taiwan 啟動 Cue 系統瀏覽器登入，核對 scheme 只有 `maam-taiwan-cue://`；測試服務端是否接受並回到正確產品。截圖務必遮蔽 token/login_code/nonce/query。
3. 若服務端不接受，記錄具體錯誤（不含 OAuth URL/query），測試「僅開啟系統瀏覽器」後使用原有手動匯入流程，在 VM 本地輸入，確認能登入；勿把匯入的憑據或回呼網址貼給 Dot。
4. 逐一測試原作者版（使用不同測試帳號或非同時授權）確認 fork 不攔截 `cuedev`，原版也不攔截 `maam-taiwan-cue`；更新 `docs/alan-community-release.md` 僅在實際證據取得後。

## #4：改名功能

測試三個合法 routing 狀態（獨立 proxy URL、proxy+relay、proxy pool；池與單一 URL/relay 是互斥設定，不在同一帳號塞不合法組合），全部加時區與分組。記錄每個原設定，鉛筆只修改備註後逐欄核對，切換帳號、重開 app 及登入狀態保留。以既有 autoAlias 帳號先改名，等待一次身分 metadata 更新，確認新名稱不被覆寫；顯示名稱即使恰好等於之前的電子郵件亦不得自動被替換，實際電子郵件欄仍可更新。測試空白、未變更、61 個 ASCII 字元、30/31 個 emoji（目前 HTML/JS 上限是 60 UTF-16 code units）、混合繁中及 HTML 特殊字元。確認帳號列、會話標題、詳細資料和群聊成員同一 UUID 的顯示更新；取消與錯誤輸入不寫入。

**代理範本限制**：改名只保證儲存的代理欄位不變；若現有上游代理 URL 使用動態 `{alias}` placeholder，下一次重新連線時展開值可能因新名稱改變，實際路由/出口 IP 不能視為不變。不要靜默更改使用者代理範本；需要穩定綁定時選擇文件支援且由 UUID/帳號識別派生的 `{uuid}` 或 `{account}` placeholder 並實測。

候選版 Rust 測試命令：
```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc session_manager::p0_alias_tests
```
測試是生產 alias-only persistence helper + SessionManager/DB reload + metadata handler 整合，非 Tauri GUI 操作。使用 fixture 不開啟任何真正登入的 WebView 或真實代理。

## #5：自主更新

- 在新快照安裝 1.1.0 後建立虛構資料 → 應用程式「檢查更新」→ 從自己 fork 下載 1.1.1 → 安裝 → 重開 app；核對版本、資料保留、manifest/EXE SHA、錯誤提示。由使用者確認實際安裝過程，不把 CI build 視為演練。
- 竄改測試只用 fixture，不改寫已發布 tag/manifest，不修改 DNS/hosts 或繞過 TLS。現有 manifest 驗證測試拒絕來源/版號/檔名/hash 格式；降版不得提供安裝；合法格式但錯的 SHA 必須在下載內容校驗失敗而不安裝。基準版對無效 manifest 可能轉向同 repo GitHub Releases API。候選版對 HTTP 2xx 但資料無效的 manifest 已改為回傳明確繁中錯誤，不會悄悄 fallback；僅缺少或取不到 manifest 時仍可走同 repo 的受驗證 API fallback。直接安裝命令的拒絕亦會回傳錯誤。`p0_update_manifest_tampering_is_visible_and_rejected` 已在 Linux 生產 helper 擷取測試通過；待完整 Windows Rust CI。真實瀏覽 UI 需要受控測試 build/fixture 注入而非竄改正式服務。
- 在測試 VM 用暫停 VM 網路的方式模擬下載斷線；恢復後重試，檢查暫存更新資料夾不留下可執行的半成品。若強制終止 app 留下 `.part`，下次重試應先清理。用測試 VM 本地占用更新快取的 fictional file（非生產或已安裝程式）確認錯誤、釋放後重試。
- 檢查升級過程不會改變 App ID、資料目錄與自有來源；新候選包仍不覆寫同版 Release/tag。測試命令：

```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc updater::tests
```
候選 helper 的 SHA 檢查不替代簽章，不承諾抵禦本機同使用者惡意程式或 repository 被接管。

## #6：同步、匯出與代理

- 兩個 VM 測試使用者 A/B 匯出與匯入 `.maam`，實際檔案留在 VM 中；不同 Windows 使用者以原 portable encrypted 格式解密成功，錯誤密碼清楚拒絕、不修改資料；同步密碼使用長且隨機的獨立密碼。
- 單獨在受控 VM 或 Docker 內啟動 repo 中 `sync-server`（不是 GUI App），私有網路/HTTPS，兩台測試裝置登入自建伺服器、同步虛構聊天筆記及設定，確認服務端 DB/網路 payload 只有密文和必要中繼資料、不保存已知 synthetic marker 明文。切勿把實際伺服器 token、匯出檔或加密密碼貼進報告。
- 使用自己控制的測試 proxy/出口端點為每帳號配置不同出口，敏感畫面只記錄出口 A/B 是否不同，不揭露真實公網 IP。TUN 測試須在 VM 中由 Alan 核准管理員權限；對已配置 proxy 但停止代理端點的帳號，檢查發生明確錯誤且沒有直連請求（受控觀測，不送真實帳號流量到未知端點）。
- 新資料的預設「自動切換帳號」、「自動核准」為關閉；開啟時測繁中風險提示。勿對真實帳號執行自動核准測試。候選 Rust `local_risky_automation_defaults_off` 應為 PASS。

## #7：繁中視覺 QA

在 zh-TW、100% 與 125%/150% Windows DPI（至少兩個解析度）截圖主畫面、帳號列與改名框、設定、代理檢測、同步/匯出、群聊、更新及模擬錯誤，並檢查文字溢出、截斷、介面殘留簡體。使用虛構資料，避免截圖透露真實個人資料。

已核對 source：斜線快捷指令 `default_prompt_templates()` 是儲存的提示詞內容，不屬於介面文字（例如 `/tr` 原文要求「简体中文」）；snapshot、範本編輯/預覽及插入均使用原內容，不因 zh-TW/zh-CN/en UI 語言而改寫。保留此行為，避免改變模型收到的指令或自訂正文。候選版新增 `p0_prompt_templates_remain_content_across_ui_locales`，檢查三種 backend UI 語系及重載下預設、自訂提示詞內容完全相同；完整 Windows CI 待驗證。其他由介面生成/本地化的預設提示字串仍可能隨語系顯示，不等於改寫這些已儲存的斜線範本。靜態 i18n key/placeholder 覆蓋率不是視覺 QA；第三方服務頁面及使用者原文不做介面翻譯。

## 交付/發布閘門

每項實測填寫實際 commit、CI run、測試名與結果；CI 只收無憑據的報告。若缺 VM/帳號/不可重現樣本，明確留下 NOT VERIFIED 及具體下一步。Cue callback/手動 fallback 必須兩個獨立結果。文件 `docs/alan-community-release.md`、`docs/security-storage.md`、`PRIVACY.md` 最終內容與實際行為相符，尚未驗證不得略去。最後等 Alan 決定 1.2.0 或 1.1.2、核准 tag/Release 草稿/精確 artifact digest 後才發布，不能覆寫舊 Release。

### 候選代理 fail-closed 程式碼收斂

已將「未設定代理」與「已設定但無法解析/建立路由」分開處理：指定代理池、節點或中繼不可用時拒絕路由（不降級為單跳或直連）；背景 Gemini、brain targets、Muse 自動切號、翻譯候選跳過無法解析的帳號；Hark browser OAuth 前置、Cookie 匯入、下載帳號媒體與群聊媒體讀取中止相應失敗操作；IP 純淨度診斷不另行嘗試直連替代。故意未配置代理的帳號、無帳號上下文的公共媒體/直接 IP 查詢仍可使用其正常路由。新增 `session_manager::p0_alias_tests::p0_configured_proxy_failure_is_not_direct_route`，用 synthetic 帳號測試未配置、無效 URL、遺失代理池、中繼不可用與遺失帳號；候選完整 Windows CI 待確認。

這些是程式層錯誤傳播、防止已知錯誤路徑降級的修正，不是所有封包的實證。仍必須在受控 Windows VM 測試 proxy/relay 斷線、WebView2、外部瀏覽器 OAuth（獨立瀏覽器的系統網路設定不能由帳號代理保證）、TUN、每帳號出口 IP、代理池切換，不要以真實憑據測試。macOS/Linux/iOS 尚未完成平台專屬網路驗證，不宣稱支援或完整 fail-closed。
