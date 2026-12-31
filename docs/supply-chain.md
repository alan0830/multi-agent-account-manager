# MAAM Taiwan 供應鏈、安裝驗證與簽章選項

基準：已發布 1.1.1（`v1.1.1-community`，main `46b5da20f4a4a2564d772e87fffac289892769bc`）；2026-12-31。此變更是安全驗證分支，不調整產品版號、不公開發行或覆寫舊版。

**本地整合結果：** 同一 RustSec DB 23→3，剩餘三項非預設 Pro/keyring D-Bus 相依。Windows/Linux x64 預設 normal/build 依賴圖沒有這三項；完整 lockfile 稽核仍 exit 1，不能發布。下列各階段數字是當時的歷史驗證，而非目前剩餘數量。

## CI 與候選包

- 所有現有 GitHub Actions 引用改成官方儲存庫的完整 commit SHA（2026-12-31 用 `git ls-remote` 對照原 tag／branch；annotated tag 取 peeled commit）；參考版本留在註解。原作者 release、Docker、贊助 workflow 的 repository guards 不變。
- Rust 工具鍊仍使用 stable、Node 使用 22 版；依賴以 npm/Cargo lockfile 鎖定。這不是 bit-for-bit 可重現建置證明；系統映像、工具鍊 minor/patch、npm registry、RustSec advisory DB 仍會更新。
- `alan/security-validation` push 只產生 TEST-ONLY artifact（檔名包含 commit 前 12 字元及現有版號），附 `SHA256SUMS-validation.txt` 和 `TEST-ONLY.txt`，不建立更新可讀的 `latest-community.json` 或正式 EXE 檔名。**勿在真實有帳號的 1.1.1 環境安裝**；App ID 及版號刻意未變更，用於隔離的測試 VM。
- 正式發布仍限定自行儲存庫、預設分支、使用者手動明確勾選發布參數，且不能是 security-validation 分支；須建置、smoke、依賴安全檢查與 Rust 品質 gate 成功。舊 tag 不覆蓋。此輪不觸發發布。
- 依賴檢查另行收集 JSON：npm audit（high/critical 門檻，低中風險仍列在報告）、RustSec cargo-audit（已知漏洞預設失敗，警告亦列出；未自動忽略任何 advisory）、npm SBOM、Rust Windows 目標 CycloneDX SBOM。Rust 掃描工具由官方固定 commit 編譯，RustSBOM 驗證原 lockfile 無變動。不可用的掃描與 SBOM 視為失敗，不當作通過；證據 artifact 保留。SBOM 是鎖定依賴清單，非 Authenticode 簽章或簽署 provenance；不保證列出 WebView2、NSIS、外部系統 DLL 等運行環境全部元件。工具版本與 lockfile SHA-256 一併記錄。
- Windows rustfmt、clippy（`-D warnings`）、既有及新增的前端、Rust 安全性/核心測試、PowerShell 腳本解析、合成 WebView ACL fixture。格式或 lint debt 使用獨立 gate，讓測試包、其他測試及報告仍能產生，但整體 CI 不得綠燈或正式發布。實際公開原始碼的格式整理另立獨立 commit，私有 overlay 不存在且不讀取；格式 gate 不忽略公開模組。
- CI 的 npm／Rust 掃描結果只反映執行當時已知 advisory，不代表無漏洞；不能把掃描服務不可達誤寫成零漏洞。

### 動作與工具來源

原 ref 全部對照：
- [actions/checkout](https://github.com/actions/checkout) v7 `3d3c42e5aac5ba805825da76410c181273ba90b1`、v4 `11d5960a326750d5838078e36cf38b85af677262`
- [actions/setup-node](https://github.com/actions/setup-node) v6 `249970729cb0ef3589644e2896645e5dc5ba9c38`
- [actions/setup-go](https://github.com/actions/setup-go) v6 `924ae3a1cded613372ab5595356fb5720e22ba16`
- [actions/setup-java](https://github.com/actions/setup-java) v5 `b6effb05e454b25005698d916606bdc6ffcbf961`
- [actions/upload-artifact](https://github.com/actions/upload-artifact) v7 `cf430e030ddbb5b0abf93d22962f4752f3646cd9`
- [actions/download-artifact](https://github.com/actions/download-artifact) v7 `37930b1c2abaa49bbe596cd826c3c89aef350131`
- [dtolnay/rust-toolchain](https://github.com/dtolnay/rust-toolchain) stable `e3de266d830a87de7ef0d2a8fd0427848d6e58f1`
- [Swatinem/rust-cache](https://github.com/Swatinem/rust-cache) v2 `d1527c8f67ef9af357290475d4af4b0fab8f12e0`
- [docker/setup-qemu-action](https://github.com/docker/setup-qemu-action) v3 `c7c53464625b32c7a7e944ae62b3e17d2b600130`
- [docker/setup-buildx-action](https://github.com/docker/setup-buildx-action) v3 `8d2750c68a42422c14e847fe6c8ac0403b4cbd6f`
- [docker/login-action](https://github.com/docker/login-action) v3 `c94ce9fb468520275223c153574b00df6fe4bcc9`
- [docker/metadata-action](https://github.com/docker/metadata-action) v5 `c299e40c65443455700f0fdfc63efafe5b349051`
- [docker/build-push-action](https://github.com/docker/build-push-action) v6 `10e90e3645eae34f1e60eeb005ba3a3d33f178e8`
- [RustSec cargo-audit 0.23.0](https://github.com/rustsec/rustsec/tree/e3cf3703ed640854af152d019c976ae78211aa22)（tag peeled）
- [CycloneDX cargo-cyclonedx 0.5.10](https://github.com/CycloneDX/cyclonedx-rust-cargo/tree/769fa7dc5d23ac39d58b3c198421f7bd48d2ef5f)

定期透過獨立 PR 更新 pins，驗證原作者 repo、完整 commit、release notes 和行為；勿直接改回 tag。

## sing-box sidecar

現有五個支援下載的目標均強制 archive 和提取後 binary SHA-256；不只檢查 version stamp。來源 [SagerNet sing-box v1.12.24 release](https://github.com/SagerNet/sing-box/releases/tag/v1.12.24) 與 [GitHub 官方 API asset digest](https://api.github.com/repos/SagerNet/sing-box/releases/tags/v1.12.24)。本次另下載 4 個非 Windows archive，先核對實際 SHA-256 與官方 asset digest，再從 archive 讀取 binary bytes 算 SHA-256；未執行任何下載的 binary。Windows pin 維持原驗證值。macOS universal 由兩個已檢查來源 slice 本機 lipo 產出；沒有有效來源 slice 時移除 stale universal 輸出。此變更未建立或驗證任何非 Windows App 安裝包，不代表 macOS/Linux 已支援。

## 安裝／卸載自動冒煙測試

- 1.1.1 RELEASE 基準預設只支援 currentUser。下一候選包設定 `installMode: both`，可選每人或全機。維持 per-user 原預設 `%LOCALAPPDATA%\MAAM Taiwan`、全機 `%ProgramFiles%\MAAM Taiwan`，既有 registry 安裝路徑優先；新兩種模式的初始值採 currentUser，並讀取各自 uninstall 記錄共用的 DisplayVersion（舊 currentUser 版沒有模式旗標），避免未指定模式的既有 1.1.1 升級誤認全機安裝而產生重複。NSIS MultiUser 原生新 per-user 預設 LocalAppData\Programs，但本 fork 只將該 mode 產生的預設路徑恢復舊預設；不改使用者選擇的自訂目的地。Both 模式有可能連每人安裝也會要求提升權限，需真實非管理員 Windows 11 VM 驗證。
- 資料仍放在執行者自己的 `%APPDATA%\io.github.alan0830.maam`，不是安裝所在目錄。全機安裝不等於全機共用資料。
- 既有 NSIS 除安裝頁有本地化資料刪除核取方塊（預設不勾）；候選版將標籤明示為「刪除本機資料（未勾選即保留）」，不改刪除行為；一般靜默除安裝沒有勾選，保留使用者資料，移除程式、卸載記錄、快捷方式、開機啟動值和匹配本 App 的 Cue handler。升級模式保留快捷方式、自動啟動及資料；不移除其他產品的註冊。未勾選資料刪除時仍可能保留安裝位置/語言登錄值，供之後重裝使用。除安裝 UI 的文字和選擇效果需真人 VM 驗證；此處沒有新增強制刪除行為。
- 採相互獨立的 GitHub-hosted Windows Server 2025 x64 runner（乾淨安裝 `currentUser` / `allUsers`）。另有 `existing-currentUser` runner，以已驗證 SHA-256 的舊 1.1.1 currentUser 安裝後，以候選包 `/S /UPDATE` 升級（不指定模式），要求原路徑、登錄 hive、虛構 data marker 保留且無新增 Program Files 安裝；不是版本變更或完整資料級驗證。只在 fork 的 disposable hosted runner 執行（PS 腳本拒絕非 CI 或已有 MAAM 資料、登錄、安裝的機器）。安裝前核對候選 SHA-256，記錄 Authenticode 狀態、OS build、安裝路徑、卸載 key 和開始功能表捷徑、程序存活／視窗 handle、資料庫路徑。最後模擬正確的 fork Cue handler 及假上游 handler、假自動啟動值和假資料 marker，再靜默卸載，檢查只移除自己註冊、保留資料、正版 handler fixture 不受影響。
- 額外獨立 baseline jobs 直接下載已發布 1.1.0/1.1.1 EXE 和各自 SHA256SUMS；兩個 hash 與原發行 job 已驗證 digest 交叉核對。1.1.1 currentUser 安裝/卸載；另一次以 1.1.0 安裝和啟動，在空白資料庫 schema 2 植入**一筆虛構 note + 假 marker**、`/S /UPDATE` 升級 1.1.1，再啟動驗證該 note 資料與 SQLite quick_check 完整。這不是所有帳號、聊天、代理及其他設定的完整升級驗證，也未驗證自動更新檢查／下載流程及 1.0.0 → 1.1.0。
- 證據：CI job smoke JSON 包含步驟 PASS/FAIL、精確 hash、OS 版本、process/window 存活和 data marker；不保存登入憑據或任何真實帳號。CI 非 Windows 11 GUI，不能宣稱 SmartScreen/UAC UI、tray icon、WebView2 缺失／舊版、真實 Cue callback、並存原作者、其他 Windows 使用者或完整資料遷移已實測。詳細清單看 P0 manual plan。

參考 [Tauri Windows install mode](https://v2.tauri.app/distribute/windows-installer/) 與 [NSIS MultiUser 命令列選擇](https://nsis.sourceforge.io/Docs/MultiUser/Readme.html)。

## Windows 簽章選項（未申請、未購買、未配置）

| 選項（2026-12-31 查詢） | 預算與限制 | 建議 |
|---|---|---|
| Azure Artifact Signing（原 Trusted Signing） | Azure 官方 Basic 約 US$9.99/月、含 5,000 次；額外 US$0.005/次。Premium US$99.99/月；這只是官方標示的 USD，實際租戶/稅額另查。Microsoft Learn 最新 Public Trust quickstart 的組織可申請地區包含部分亞太國家但**未列台灣**，個人仍只列美、加。不可使用不實身分繞過。 | 若未來台灣資格開放，再評估；不需自管硬體鑰匙。 |
| 商業 CA 組織驗證 OV／個人簽章 | Microsoft Learn 估計 OV 約 US$150–300/年，不是特定廠商報價；各廠證書/代管硬體/運費另計。CA 需驗證身分；自 2023-06 起簽章私鑰需合規硬體 token/HSM。台灣個人須向 CA 確認實際個人驗證支援，勿假定可購買組織證書。 | 目前較實際的商業方向；優先可供 CI 使用的 cloud HSM 方案，其次獨立硬體簽章機。 |
| EV | Microsoft 估計約 US$400+/年，流程更嚴。 | 為避 SmartScreen 而升 EV 不值得；2024 年起也需累積信譽。 |
| SignPath Foundation 開源專案 | 申請制、符合資格的開源專案有贊助；須政策、來源驗證與人工審核，不保證 fork 符合。簽章顯示的 publisher 也應事先確認。 | 可先研究申請條件，但不要代使用者申請或接受任何條款。 |
| 暫時維持未簽章 | 不需簽章費，但首次/每版本可能顯示 SmartScreen 警告，組織政策可能阻擋；SHA-256 驗證完整性，不認證 publisher。 | 只適合目前隔離測試；不要要求停用 SmartScreen。 |

若未來核准簽章：
1. 選定驗證合格的簽章身分、以 protected main/tag/approval gate 約束簽署許可；Azure 使用 GitHub OIDC / Managed Identity federated federation，配置最小 Artifact Signing Certificate Profile Signer role。不提交、匯出或印出秘密，不使用 fork  PR 不可信工作流程取得權限。
2. 簽署實際需發行的 PE（App、必要 sidecar 或驗證已有供應商簽章、uninstaller）及最外層 NSIS Setup，使用 SHA-256 Authenticode 和 RFC 3161 timestamp（Azure 官方 TSA `http://timestamp.acs.microsoft.com/`）。先確定 GPL sidecar 原檔和簽名適用性，內層簽署與外層打包順序需在 Tauri/NSIS 專門驗證，避免改變既有授權或驗證機制。
3. 以 `signtool verify /pa /all /v` 與 PowerShell Get-AuthenticodeSignature 驗證 publisher/chain/timestamp；**簽署後才**產生 SHA256SUMS、更新 manifest 與最終 artifact digest，重新以該同一份最終檔案測試並交 Alan 核准。不能將已簽章的內容再修改。
4. SmartScreen 是下載 hash 和發行者的持續信譽判斷，OV/EV/Azure 都不能保證首發無警告。維持同一可信發行者、穩定供應鏈與檔案驗證；避免私人/廣泛隨意簽署。出現不明封鎖時提交 Microsoft 官方檔案審核，不教使用者關閉防護。

來源：[Azure 產品／價格](https://azure.microsoft.com/en-us/products/artifact-signing/)、[Azure Public Trust 資格 quickstart](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart)、[Microsoft Windows 簽章選項及成本](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)、[SmartScreen 信譽](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)、[GitHub Actions OIDC](https://learn.microsoft.com/en-us/azure/developer/github/connect-from-azure-openid-connect)、[Artifact Signing 整合及 timestamp](https://learn.microsoft.com/en-us/azure/artifact-signing/how-to-signing-integrations)、[DigiCert Code Signing](https://docs.digicert.com/en/certcentral/get-started/certificate-types-and-benefits-in-certcentral/specialized-certificate-types/code-signing-certificates.html)、[SignPath OSS program](https://signpath.io/solutions/open-source-community)。

## 本地驗證紀錄（非最終整合 CI）

2026-12-31 Linux cloud runner（非 Windows）：
- `node --test scripts/test-fork-release.mjs scripts/test-supply-chain.mjs` 6/6 通過：版本與獨立 release manifest、action pins 和 upstream guards、測試包隔離、publish gate、5 個 sing-box pins。
- 官方 actionlint v1.7.12（下載 archive SHA-256 `8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8`）執行 `actionlint -shellcheck='' .github/workflows/*.yml` 無錯誤。
- `npm audit --package-lock-only --audit-level=high --json` 退出碼 0，該次結果 0 advisories（僅 npm）；`npm sbom --package-lock-only --sbom-format cyclonedx` 產生 CycloneDX 1.5，119 個 components。
- `cargo fmt --manifest-path src-tauri/Cargo.toml --check` 退出碼 1；基準 1.1.1 已有 4 個 diff block（build.rs/main.rs），未重排原始碼製造無關 diff。Windows Clippy、Rust SBOM 和 runtime installer smoke 尚待整合 CI。
- 官方 PowerShell 7.5.13 Linux parser 對 smoke-windows-installer.ps1 語法檢查成功（download SHA-256 `e9256bfc6ac98fcbec97270e8a986577a7346a587837cc80d30595eef3c2546b`），非 Windows 執行驗證。
- Python upgrade fixture 已通過語法編譯；其 SQLite 執行只允許 disposable Windows CI，不在 Linux 偽造通過。
- Windows 11 VM、GUI、實際簽章與發行仍未驗證。不能將 Linux 測試或 Server 2025 smoke 等同 P0 真人驗證。


### RustSec 基準掃描：發布阻擋（23 個 advisory instances）

使用官方 GitHub release `cargo-audit 0.23.0` Linux x86_64 archive；先核對 SHA-256 `b77993532b253fcbf550996d7716465ec3d734d4e74e7f87bfb65a19add0fb59`，執行 `cargo audit --file src-tauri/Cargo.lock --json`；退出碼 **1**。RustSec advisory database commit `3231c6234257742c4c9db43aa07cf9eaad7f9279`（2026-12-30T13:50:10+01:00，1712 advisories）。以下為按 package/version 組合整理的 23 個 findings，另有 9 unmaintained + 1 unsound warnings。這是完整 lockfile 檢查，包含非 Windows／optional dependency，**不表示每個漏洞皆能從 Windows 社群版觸達**；不得因而忽略告警。

| 受影響 package / version | RustSec advisory IDs | 建議處理／advisory 已修補版本 |
|---|---|---|
| calamine 0.26.1（2） | [2026-0628](https://rustsec.org/advisories/RUSTSEC-2026-0628.html)、[2026-0436](https://rustsec.org/advisories/RUSTSEC-2026-0436.html) | 直接文件解析依賴；>=0.39.0（較舊修補門檻 0.38.0）；不可信 Office 附件有解析 DoS 風險。 |
| curve25519-dalek 4.1.3（1） | [2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) | >=4.1.4,<4.2 或 >=5.1；先驗證轉移及密碼演算法相容。 |
| libsqlite3-sys 0.30.1（1） | [2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html) | >=0.39.0；目前 rusqlite bundled SQLite 路徑須獨立升級/遷移回歸。 |
| quick-xml 0.31.0、0.37.5（共4） | [2026-0194](https://rustsec.org/advisories/RUSTSEC-2026-0194.html)、[2026-0195](https://rustsec.org/advisories/RUSTSEC-2026-0195.html) | >=0.41.0；需同時處理直接與傳遞版本及 XML 解析測試。 |
| zip 2.2.3（7） | [2026-0548](https://rustsec.org/advisories/RUSTSEC-2026-0548.html)、[2026-0545](https://rustsec.org/advisories/RUSTSEC-2026-0545.html)、[2026-0429](https://rustsec.org/advisories/RUSTSEC-2026-0429.html)、[2026-0369](https://rustsec.org/advisories/RUSTSEC-2026-0369.html)、[2026-0368](https://rustsec.org/advisories/RUSTSEC-2026-0368.html)、[2026-0367](https://rustsec.org/advisories/RUSTSEC-2026-0367.html)、[2025-0168](https://rustsec.org/advisories/RUSTSEC-2025-0168.html) | 全部 patched 須 >=9.0.5（多數 >=9.0.0，2025-0168 >=2.3.0）；現有 Cargo.toml 限制 <2.3，需相容性工作。App 直接用 ZipArchive 讀取附件檔案而非一般解壓到任意路徑，須釐清實際 API 到達性；不要假定安全。 |
| zbus 4.4.0、5.19.0、6.6.0（共6） | [2026-0740](https://rustsec.org/advisories/RUSTSEC-2026-0740.html)、[2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html) | ^5.19.2 或 >=6.10.0，4.x 需調整依賴鏈；主要 D-Bus，按 Windows target feature/dependency graph 查證，不刪除 lockfile 以消除警告。 |
| zvariant 4.2.0、5.15.1（共2） | [2026-0741](https://rustsec.org/advisories/RUSTSEC-2026-0741.html) | >=5.15.2；與 zbus 鏈一起更新。 |

警告：chrono 0.4.45、proc-macro-error 1.0.4、unsafe-libyaml 0.2.11、zbus_names 3.0.0/4.3.5、zvariant 4.2.0/5.15.1、zvariant_derive 4.2.0/5.15.1 不再維護；glib 0.18.5 有 unsound warning。此輪未一併進行跨大版本升級，因涉及文件解析、SQLite/DPAPI 資料相容、傳遞依賴鏈及多平台條件編譯。**不得發布**直到升級／證明不可達的審查與 regression tests 通過；分別保留原 advisory 與相應原因、測試，不直接加 ignore。近期先避免在既有版開啟來源不明的 Office/ZIP/XML 附件。CI 階段會輸出當次完整 JSON，重新核對結果。


#### Windows 依賴到達性、CVSS 與分階段整改

使用基準 lockfile 及 Rust stable 1.101.0 在 Linux，`cargo tree --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc -e normal,build --prefix none --format '{p}'` 退出碼 0（預設社群版 feature，未啟用 Pro）；再以 `cargo tree ... -i <package>@<version>` 反向確認：

- **15 個 advisory instances 位於 Windows normal/build 依賴圖**。calamine 0.26.1 是直接依賴；quick-xml 0.31.0 經 calamine、0.37.5 直接；zip 2.2.3 同時直接及 calamine；各文件解析在 `doc_extract.rs`；curve25519-dalek 4.1.3 經 ed25519-dalek 2.2.0 及 snow 0.9.7；libsqlite3-sys 0.30.1 經 rusqlite 0.32.1。依賴圖存在不代表所有 affected subfeatures 或 vulnerable method 可被觸發，但不宜略過。
- **8 個 advisory instances（zbus / zvariant）不在上述 Windows 預設 normal/build graph**。完整 lockfile 仍保留，對 Linux/其他 feature 須另查。未按平台忽略 RustSec。
- 嚴重度依 RustSec 提供的 CVSS vector 計算（3.1 / 4.0，各用對應版本，未提供 vector 的標示「未評分」）；這不是對本 App 實際可利用性的評估。Critical: zip 2026-0369 = 9.1；High: calamine 2026-0628/0436、quick-xml 2026-0194/0195、zip 2026-0429 = 7.5，zip 2026-0367 / 2025-0168 = 7.3；Medium: libsqlite3-sys 2026-0459 = 6.8、zip 2026-0545 = 6.5、zbus 2026-0740/0724 及 zvariant 2026-0741 = 5.5；未評分：curve25519-dalek 2026-0620、zip 2026-0548/0368。
- 整改建議：先做 `curve25519-dalek@4.1.3 → 4.1.4`，本地已執行 `cargo update --manifest-path src-tauri/Cargo.toml --dry-run -p curve25519-dalek@4.1.3 --precise 4.1.4`，解析成功只列出該 patch 更新，沒有寫 lockfile。需另在新 commit 跑簽章驗證、sync_bundle 加密/互通及 Windows regression。下一步將 Office/ZIP/XML 解析合併為獨立相容性 PR（calamine/zip/quick-xml 同時消解傳遞舊版本，使用虛構 malformed fixture 並限制解析資源），然後 rusqlite/libsqlite3-sys 升級及 DPAPI/SQLite crash migration 回歸。Linux D-Bus 鏈另開 PR，避免把目前未承諾支援的平台升級混進 Windows 安全候選。等全部 audit gate 通過／審查後才進行使用者核准的發布，不以無關大改動或未經測試的 lockfile 掩蓋問題。

#### 已核准最小修補：curve25519-dalek 4.1.4（其餘仍阻擋發行）

在上述基準結果後，單獨執行 `cargo update --manifest-path src-tauri/Cargo.toml -p curve25519-dalek@4.1.3 --precise 4.1.4`。用 Python tomllib 比較更新前後所有 package 欄位：除這一個 package 的版本與 checksum 外相等，其他 dependency、source、feature、App 版號皆未變。新 crate checksum `00ec63202285a38b173f6a32e4d8accb41002d00329bffad4e59b9f2741dc8e2`。Windows target normal/build 反向 `cargo tree --locked ... -i curve25519-dalek@4.1.4` 通過，仍由 ed25519-dalek 2.2.0 和 snow 0.9.7 引入，無 API 修改。`node scripts/set-fork-version.mjs --check` 仍為 1.1.1。

使用同一個已下載的 RustSec advisory DB（`git rev-parse HEAD` = `3231c6234257742c4c9db43aa07cf9eaad7f9279`；`--no-fetch` 使 JSON 的 last-commit 顯示 null，但本機資料庫 commit 與 1712 advisory count 未變）重跑 cargo-audit。**23 → 22**，比較 advisory/package/version tuple：只移除 `RUSTSEC-2026-0620 / curve25519-dalek / 4.1.3`，無新 advisory；仍有 9 unmaintained、1 unsound warnings，且 audit 退出碼仍 **1**。現在 Windows normal/build 圖剩餘 14 個原始 advisory instances。Windows runtime 及加密同步／簽章 regression 仍待整合 CI。這只是最小修復，絕非通過完整安全驗收；其餘跨大版本更新維持獨立整改。

### 後續最小 D-Bus 依賴修補（以整合草稿 a3d1f4fe 為基準）

- 僅在本地 validation checkout，以 Cargo resolver 更新 `zbus 5.19.0 → 5.19.2`、`zbus 6.6.0 → 6.10.0`，同時更新必要的 zbus_macros（5.19.2／6.11.1）、zbus_utils 6.2.2、zvariant 5.15.2、zvariant_utils 4.2.1、zruntime 0.3.1，以及 zocket 0.2.3／0.3.0。先由 Cargo 產生合法 registry checksum／必要依賴，再保留未涉及項目的原有解析邊（避免不必要的 Windows DLL、syn、proc-macro、indexmap 變更）。兩個目標的 `cargo tree --locked --manifest-path src-tauri/Cargo.toml --target <target> -e normal,build --prefix none --format '{p}'` 均成功；Windows x64 MSVC 的完整樹輸出前後 byte-for-byte 相同。Linux x64 graph 中可見更新後 D-Bus 版本，但並非完整 Linux App 支援或 VM 實測。版本仍 1.1.1。
- 同一 RustSec database commit `3231c6234257742c4c9db43aa07cf9eaad7f9279` 比較 `cargo audit --file <lockfile> --db <same-db> --no-fetch --json`：22 → 17，移除 zbus 5.19.0、6.6.0 的 2026-0740／0724，zvariant 5.15.1 的 2026-0741；沒有新增漏洞 findings。前後均 9 unmaintained、1 unsound、1 yanked（field-offset 0.3.6，完成 Crates.io index 補齊後在原 lockfile 同樣出現，並非本更新新增）。退出碼仍 1，正式發布 gate 不放寬。
- **Windows 14 項仍未修復**：calamine 0.26.1 兩項、quick-xml 0.31.0／0.37.5 各兩項、zip 2.2.3 七項及 libsqlite3-sys 0.30.1 一項（上表完整 IDs 及影響）。其修補門檻超出目前相容的 SemVer 範圍：calamine ≥0.39、quick-xml ≥0.41、libsqlite3-sys ≥0.39（需 rusqlite 相容性及 DPAPI 遷移回歸）、zip ≥9.0.5（現有直接依賴 <2.3，亦由 calamine 引入）。另 3 項完整 lockfile 殘留於 zbus 4.4.0（兩項）及 zvariant 4.2.0（1 項），不在 Windows／Linux x64 預設 normal/build graph，須另外處理其上游或選用功能依賴，不直接移除鎖檔或忽略。Windows runtime 驗證待整合 CI。

### 直接 XML 解析套件修補（獨立於 D-Bus commit）

`quick-xml 0.37.5 → 0.42.0` 是 API 需調整的窄範圍更新：0.42.0 已在基準 lockfile 由 plist 引入。直接使用只存在於 `doc_extract.rs` 的 DOCX XML 讀取迴圈。更新 text/ref 事件 API；以 XML 1.0 正規化文字、保留 CDATA 和合法數字／五種預定義 XML entity、禁止 DTD/未知命名 entity/非法字元參照及明確解析錯誤，不遞迴展開。舊 ZIP、calamine、SQLite 套件不在此變更，其他 DOCX 解壓縮及資源上限風險不因此消失。

- Cargo resolver 的實際 `Cargo.lock` 差異只改 App 直接引用的 XML 版本、移除舊 0.37.5 區段；未新增 crate 或更新其他版本。Windows x64 MSVC 與 Linux x64 normal/build `cargo tree --locked` 均成功；差異只有 0.37.5 改為現有 0.42.0、重複樹枝折疊及 checkout 路徑。0.31.0 仍由 calamine 引入，並未遮蔽。
- 同一 RustSec DB commit `3231c6234257742c4c9db43aa07cf9eaad7f9279`：17 → **15** advisory instances；僅移除 quick-xml 0.37.5 的 2026-0194／0195，沒有新增 findings。前後 9 unmaintained、1 unsound、1 yanked；audit 仍失敗，Windows graph 剩 12（calamine 2、quick-xml 0.31.0 2、zip 7、SQLite 1），完整 lockfile 另外 3 項 D-Bus 舊版。所有高／重大剩餘漏洞仍阻擋發布。
- Linux 專用隔離 harness 使用實際修訂後的 `doc_extract.rs`，只替代 `DirectUploadAttachment` 結構、鎖定本次 parser 及其他原版本，執行 `cargo test --locked --offline`：6 passed（DOCX 段落表格、XLSX sheet/cell、長文件截斷、MIME/Markdown、XML entity/CDATA/臺灣字元與單次解碼、DTD/未知 entity/非法字元/明確 malformed XML 拒絕）。未使用真實文件、未啟動 App；Windows 整合測試新增 `cargo test --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --lib doc_extract::tests -- --test-threads=1`（既有 CI filter 先驗證測試數非零），待 CI 執行。actionlint 與版本檢查通過，仍為 1.1.1。

### 下一輪 SQLite 依賴修補（候選版，尚未發布）

- [RUSTSEC-2026-0459 / CVE-2026-119375](https://rustsec.org/advisories/RUSTSEC-2026-0459.html)：SQLite 在開啟不可信資料庫及其 WAL 時可能暴露未初始化的 page-cache 記憶體。桌面 App 將直接依賴從 `rusqlite 0.32.1` 升為 `0.41.1`，保留 `bundled` 功能；lockfile 鎖定 `libsqlite3-sys 0.39.1`（官方 crate 內含 SQLite **3.54.1**，修補版本為 ≥3.54.0）。未改用依賴環境的系統 SQLite，也未引入 SQLCipher。
- API 調整僅限本機 SQLite 位置、歷史分頁索引和數量限制：0.41 取消 `usize` 直接讀寫 SQL；改用有界檢查的 `i64`／`usize` 轉換，負數或超界直接拒絕，保留所有欄位的 SQL INTEGER 格式。**DPAPI 封套、schema 1/2→3、pending-cleanup 103、交易與 VACUUM/WAL 清理邏輯完全不變。** Gemini 瀏覽器 SQLite 查詢原先已使用 `i64`、字串與 blob，無 API 調整。rusqlite 需要 Rust ≥1.89、libsqlite3-sys 需要 ≥1.88；現有 Tauri 2.12.6 已要求 ≥1.90，因此 desktop manifest 與 README 更新至 Rust stable（≥1.90）。本機驗證使用 stable 1.101.0，不代表整個依賴圖已在 1.90 實測。
- 同一 RustSec DB commit `3231c6234257742c4c9db43aa07cf9eaad7f9279`：15 → **14** advisory instances（僅移除 SQLite 2026-0459；仍有 Windows graph 11 項及另 3 項 D-Bus，9 unmaintained、1 unsound、既有 yanked package；不得以此宣稱 audit 通過）。自建 `sync-server/` 為獨立 manifest/lockfile，仍使用 rusqlite 0.32 / libsqlite3-sys 0.30.1，需另行修補及伺服器資料庫回歸後才能部署。
- Linux 隔離 harness 以實際候選 storage/providers/observability 原始檔及 bundled SQLite 3.54.1 執行 **36/36** 測試（含冷歷史分頁、單筆 message/task 寫入、資料毀損拒絕、legacy JSON、schema 2/3/103 非 Windows 拒絕開啟）。新增 `bundled_sqlite_contains_wal_page_cache_fix` 驗證實際連結 SQLite 的版本及 SQL 回報一致；`sqlite_signed_indexes_are_checked` 驗證負值與溢位拒絕。Windows x64 MSVC 隔離 harness（不含 Windows C 連結器，故採未 bundled 的 FFI 形式）僅 typecheck 通過，**不是** Windows DPAPI/SQLite runtime 測試。Windows CI 現有 `storage::database::tests` 與 `windows_dpapi` regression filters 必須實際執行既有 schema 1/2→3 遷移、DPAPI 明文 marker、rollback/pending 清理與新版本檢查；完成前不宣稱 Windows 遷移已通過。沒有動到使用者資料或既有 Release。

### Office ZIP／試算表解析器相容性修補（隔離驗證候選）

以整合草稿 `cb7ad95` 的等同 tree（本地 `ced3f73`）為基準。官方 registry metadata： [calamine 0.39.0](https://crates.io/crates/calamine/0.39.0)（MIT，Rust ≥1.89）需要 zip ^9.1 及 quick-xml ^0.42（encoding feature）；選擇最小相容修補組合 [zip 9.1.0](https://crates.io/crates/zip/9.1.0)（MIT，Rust ≥1.88），不開啟額外 ZIP 預設壓縮／加密功能，沿用既有 deflate。以兩個精確版本約束，避免大版本更新帶入無關套件。既有 Windows 鎖定依賴（Tauri 2.12.6 等）已要求 Rust ≥1.90，本次並未提高實際最低需求；CI stable 1.101 驗證。本地候選未修改 App 版號、發布或簽章。

- 真正的 Cargo resolver：calamine 0.26.1 → 0.39.0、zip 2.2.3 → 9.1.0；去除 arbitrary／derive_arbitrary／quick-xml 0.31.0，加入 atoi_simd 0.18.1、cfb 0.16.0、debug_unsafe 0.1.4、fast-float2 0.2.4、typed-path 0.13.0（皆 MIT 或 MIT OR Apache-2.0）、非 Windows nix 0.31.4。現有 infer 的 cfb 仍為原 0.14.0，只因同名第二版需標註；現有 quick-xml 0.42.0 加上 encoding_rs feature。沒有改動其他既有 package/version/checksum。Windows／Linux 預設 normal/build `cargo tree --locked` 成功；Windows 只有同一 zip 9.1.0（直接及 calamine）、calamine 0.39.0、quick-xml 0.42.0。`cargo check --locked --manifest-path src-tauri/Cargo.toml --target x86_64-unknown-linux-gnu -p zip@9.1.0 -p calamine@0.39.0` 成功（5.10s）。
- 使用同一 RustSec advisory DB `3231c6234257742c4c9db43aa07cf9eaad7f9279`，`cargo audit --file <各 lockfile> --db <same-db> --no-fetch --json`：**15 → 4**，移除原 zip 7 個（2025-0168、2026-0367/0368/0369/0429/0545/0548，含 critical）、calamine 2 個（2026-0436/0628）及 quick-xml 0.31.0 2 個（2026-0194/0195），零新增 findings；前後皆 9 unmaintained、1 unsound、1 yanked。剩餘 libsqlite3-sys 0.30.1（2026-0459，Windows 運行依賴）及非預設圖 zbus 4.4.0（2026-0724/0740）／zvariant 4.2.0（2026-0741）。Audit 仍 exit 1，未忽略警告或解除發布 gate。
- 實際 `doc_extract.rs` 僅在既有 DOCX／試算表入口調整 API 及加上資源上限：保留 50 MiB 原始檔案限制（先檢查 base64 長度、檔案內容有限讀取）；ZIP 入口最多 4,096 個成員、單一成員 32 MiB、展開合計 128 MiB；檢查 metadata、重複名稱、目錄／絕對／上層路徑、symlink、加密 entry 等。DOCX 僅按原有文字 XML 名稱讀取、每次限制實際讀出 bytes 和驗證 CRC；ZIP 試算表（XLSX/XLSB/ODS）在 Calamine 解析前進行一次有限串流檢查實際展開量／CRC，不保留驗證內容、不寫任何 archive 成員到磁碟。MIME 檢查只讀成員 metadata。舊 CFB XLS 仍使用原有原始檔案大小限制及 Calamine 解析，不做 ZIP 檢查。可能拒絕原本可開啟但超出上限、加密、缺失必要 ODS manifest 或不合法的文件；驗證 ZIP 試算表多一次解壓縮，會增加 CPU 時間。這不是對 ZIP central-directory 解析、legacy XLS、PDF 或完整記憶體／CPU 的 process-level sandbox；仍不要開啟不可信附件。
- Linux 隔離 harness 使用實際修訂的 `doc_extract.rs`、原 lockfile 解析版本、只替代附件資料結構；`cargo test --locked --offline`：**10 passed**。包含 DOCX 段落/表格、XLSX、ODS（合成且符合規格的 manifest）、文字截斷/MIME、原 XML entity/CDATA/拒絕 DTD 等，以及小尺寸合成 ZIP fixture 的 entry count／單項及合計展開限制、宣告與實際長度不符、普通檔案 CRC 損壞、非法相對路徑及截斷檔拒絕。沒有真實文件、利用漏洞 payload 或從 ZIP 寫檔。未驗證實際 XLS／XLSB fixture 與 Windows GUI；已有 CI filter `doc_extract::tests` 可涵蓋這些測試，保留 Windows 運行回歸。版本一致性與 diff check 通過。

### 合併 Office 與 SQLite 修補（候選本地整合驗證）

- 共同基準 `ced3f73`（與 `cb7ad95` 同 tree），整合兩個已驗證的精確依賴 closure，而非更新整份 lockfile。Cargo resolver 重新合併時只恢復 ZIP 的 `getrandom 0.4.4` 既有 wasm feature 邊（`js-sys`／`wasm-bindgen`）。逐項比較 package/version/source/checksum：除兩個提案原本的新增、刪除、相容版本升級之外，沒有其他新提案或版本／checksum 更新；同版本條目僅 `infer 0.22.0` 的 cfb 0.14.0 消歧和 `quick-xml 0.42.0` 的 encoding_rs feature 修改。
- 同一 RustSec DB commit `3231c6234257742c4c9db43aa07cf9eaad7f9279`：**15 → 3**，移除 Office 11 項、SQLite 1 項，無新 finding。剩餘 `zbus 4.4.0`（2026-0740、2026-0724）、`zvariant 4.2.0`（2026-0741）。Windows x64 MSVC 與 Linux x64 的 `cargo tree --locked --offline -e normal,build`（預設社群版 features）均成功，以上三項 **均不在這兩個預設 normal/build 圖**。仍有 9 unmaintained、1 unsound、1 yanked warnings；全 lockfile 的 audit 仍 exit 1，未改 gate、未加入 ignore、不宣稱可發布。
- 兩份已實際測試的來源（`doc_extract.rs`、`storage.rs`、`storage/database.rs`、`storage/credential_protection.rs`、`providers.rs`、`observability.rs`）在依賴合併（格式化前）均 byte-for-byte 保持獨立 harness 測試版本，後續公開原始碼僅 rustfmt 格式改動；實際 Windows 完整 App/DPAPI runtime 尚待候選 CI。桌面 manifest 保持 Rust stable ≥1.90，App 版號仍 1.1.1，不用以同版號在正式資料目錄安裝。

#### 尚餘非預設 D-Bus 依賴的處理界線

完整 Cargo.lock 反向檢查：`zbus@4.4.0 ← secret-service@4.0.0 ← keyring@3.6.3 ← app`；`zvariant@4.2.0` 由 zbus 直接及經 zbus_names 3.0.0 引入。keyring 是 `pro-plugins` 選用依賴，原平台設定 Windows windows-native、macOS／iOS apple-native、Linux sync-secret-service／crypto-rust／vendored。僅作 Cargo metadata（未建置／啟用私有 overlay），`cargo tree --locked --manifest-path src-tauri/Cargo.toml --target <x86_64-unknown-linux-gnu 或 x86_64-pc-windows-msvc> --features pro-plugins -e normal,build -i zbus@4.4.0` 均成功但沒有選中該 package；預設社群版亦未選中。完整解析 lockfile 仍有 keyring 3.6.3 的 optional／weak-feature secret-service 4.0.0 鏈。

官方 registry 查詢： [keyring 3.6.3](https://crates.io/crates/keyring/3.6.3) 已是 3.x 最新，維持 secret-service ^4／zbus ^4；[secret-service 4.0.0](https://crates.io/crates/secret-service/4.0.0) 已是 4.x 最新，仍依賴 zbus ^4。這些範圍無 RustSec 修補版。 [keyring 4.2.0](https://crates.io/crates/keyring/4.2.0) 重構為 keyring-core／平台 store，feature 名稱改變（原 windows-native／apple-native／sync-secret-service 等不能照搬）。不擅自重構未提供的私有 Pro API、不刪除其宣告來消除告警、不直接修改 RustSec gate。需要上游 Pro 相容性確認、Linux／Windows／Apple 憑據讀寫、輪替與既有資料相容測試後，另案採用已維護的 keyring major 或 upstream patch。社群版目前不啟用 Pro 的事實不等同完整 lockfile 通過 audit。
