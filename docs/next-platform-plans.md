# MAAM Taiwan 發布前規劃（P2；尚未執行部署或跨平台建置）

**基準**：`v1.1.1-community`（`b1f5ba95247236b293eec34fa77b79fba5878596`）、`main` 清理發布流程後的 `46b5da20f4a4a2564d772e87fffac289892769bc`，整合上游 v0.10.0（`1b93ba5f7ccfaf2ddbdcc0418fa55d42761774b8`）。下列為待核准的後續架構方案，不表示服務已上線、客戶端已支援新系統或新版本已發行。

## 1. OCI 自建同步伺服器：優先私有 Tailnet

**不搬移桌面 GUI，也不在 OCI 保存本機 DPAPI 使用者金鑰。** Windows／手機執行 MAAM（手機獨立版尚未發布）；OCI 僅執行本儲存庫的 `sync-server/`。現有服務為 Rust、SQLite（`/data/sync.db`）與加密 blob（`/data/blobs/`）、預設 TCP 8787，支援 Linux amd64/arm64。本機 E2EE 密碼不應傳給服務端；服務端仍可看到同步帳號、裝置、時間、大小等中繼資料，TLS 與存取控制仍必要。

| 構件 | 建議方案 | 理由 |
|---|---|---|
| OCI Compute | ARM64 Ampere A1 Flex；先評估 1 OCPU、2–4 GB RAM，按同步量及壓測調整 | 單人同步不必使用大機型；實際配額、區域容量及費用以租戶頁面為準 |
| 容器 | 從核准的 fork tag 固定 SHA 建置 `sync-server/Dockerfile`，CI 建出 arm64 image 並記錄映像 digest；不要使用可變的上游 `:latest` | 能追溯來源、鎖定版本；目前 fork 的 upstream Docker workflow 刻意不發布映像 |
| 網路（首選） | VCN/NSG 不對公網開放 8787；服務 port 僅映射 `127.0.0.1:8787:8787`，Tailscale Serve 將 tailnet HTTPS 網址轉送至 localhost；Tailnet ACL 只允許核准的裝置 | 不需把同步 API 直接暴露到網路；不用 Funnel 公開分享 |
| 網路（替代） | 自有域名、Caddy HTTPS 反向代理至 localhost 8787；OCI NSG/防火牆只開放必要 443（及 ACME 需要的 80）；SSH 限管理來源或私網 | 不要求手機／電腦安裝 Tailscale；但公開 API 需加強限速、監控、註冊控制 |
| 儲存 | 專用 Block Volume，將主機目錄掛載到容器 `/data`；非 root UID 10001；禁止一般系統帳號讀寫 | 可獨立備份；保護密文、中繼資料與驗證資料 |
| 註冊 | 首次建立使用者時採 `ALLOW_REGISTER=first_only` 加長且獨立 `INVITE_CODE`；完成後改 `false` 並確認新註冊被拒 | 不對外提供開放註冊；必要時有維護窗口 |
| 對外設定 | App 內手動選用自建同步，固定 HTTPS 原點，不共用其他服務 token；同步密碼另設 ≥16 隨機字元或更長片語 | TLS 和 E2EE 都必要；取回密碼不是服務端能力 |

### 擬定部署及驗收流程（僅規劃，待核准）

1. 先確認 OCI 租戶/區域/可用 A1 規格及費用、建立測試環境與私網；先不用正式資料或正式服務帳號。
2. 在 ARM64 建置環境以固定 source tag 構建映像，特別檢查原 Dockerfile 建置階段的 Cargo lock 檔並評估 `--locked`，固定基底映像 digest；產出 SBOM、映像 digest。確認 `linux/arm64` 架構。
3. Compose 參照目前 `sync-server/docker-compose.yml`，將 upstream image 改為核准的映像 digest、port 綁定 localhost、資料掛載專用 volume，限制容器權限。密碼／invite 不放 Git；非 root 容器與目錄 UID 10001 相容。
4. 在主機安裝 Tailscale（首選）並開啟 Serve HTTPS，再設定 MAAM 自建 URL；若選 Caddy，配置 DNS、TLS 憑證更新、防火牆及 WebSocket 反向代理。不要同時發布兩個入口。先確認從未核准裝置連線被拒。
5. 在兩個乾淨的測試客戶端建立虛構帳號資料，核對同步、衝突、附件、離線後再同步、錯誤密碼及撤銷裝置；用安全測試程式掃描伺服器 DB/blob 不應含虛構明文。不得將測試憑據印入 log。
6. **備份**：每日停寫短暫維護窗口，停止容器後同步備份完整 `/data`（SQLite、WAL/SHM 如存在、blobs）及非敏感設定；驗證檔案雜湊、加密備份、另一處備份存放。不可單獨複製運作中的 SQLite 主檔；線上備份需採 SQLite backup API 且對應 blob 一致性。也可在停寫後做 OCI Block Volume Backup，定期驗證保留與費用。
7. **復原演練**：在隔離區域還原新 volume 或完整備份，核對映像 digest／server schema、啟動服務；用虛構資料及原 E2EE 密碼確認可解密，再測版本、撤銷及查詢。先驗證，才切換正式 DNS/URL；保留舊 volume 以避免不可逆損失。

官方參考：[OCI Arm Compute](https://docs.oracle.com/en-us/iaas/Content/Compute/References/arm.htm)、[OCI Block Volume Backups](https://docs.oracle.com/en-us/iaas/Content/Block/Concepts/blockvolumebackups.htm)、[Tailscale Serve](https://tailscale.com/docs/features/tailscale-serve)、[Caddy HTTPS / reverse proxy](https://caddyserver.com/docs/quick-starts/reverse-proxy)。

## 2. macOS / Linux 客戶端（未驗證，不宣布支援）

| 平台 | 本機秘密 | 建議實作與測試 |
|---|---|---|
| macOS | Keychain Services，獨立 service/account（例如 `io.github.alan0830.maam.credentials` + 本機 UUID） | 系統保存小型 DEK／憑據；採 Keychain 系統 API，限制 App 存取，禁止 fallback 明文。驗證 Keychain 鎖定、授權取消、帳號切換、移除後不可解密及遷移中斷 |
| Linux | Freedesktop Secret Service（D-Bus；GNOME Keyring／KWallet 的實際支援需驗證） | 同樣存小型 DEK／憑據，schema 與平台標記明確；若沒有已解鎖 Secret Service，明確報錯、提示使用者解鎖，不允許寫明文。支援的桌面環境逐一乾淨安裝測試 |
| Windows | 現有 DPAPI 目前使用者範圍 | 不更動既有 DPAPI envelope 或獨立 App ID，舊 schema 拒讀測試持續執行 |

大型資料不要直接塞入系統金鑰庫；可評估以系統金鑰庫保護每個安裝的隨機 DEK，再用獨立 AEAD 格式和唯一 nonce 保護本機 payload。新格式需要版本、完整性和故障復原測試，不是直接把 Windows DPAPI 密文移到異平台。每一平台的匯出仍用相同且支援跨裝置的 E2EE 封包，明確告知重新匯入而非複製本機 DB。安裝、卸載、資料目錄、獨立 scheme、平台簽章、輸入法、WebView、Cookie、供應鏈雜湊均需真實環境驗收；目前沒有發布計畫。

官方參考：[Apple Keychain Services](https://developer.apple.com/documentation/security/keychain-services)、[Freedesktop Secret Service API](https://specifications.freedesktop.org/secret-service/index.html)。

## 3. 上游同步手冊

1. 記錄目前穩定 tag 的完整 SHA、main 完整 SHA，以及上游前一次整合基準 SHA；只從明確指定且已檢查的 upstream release commit 建獨立分支，**不可直接 Sync fork / reset main**。
2. 首先列出上游新增 commit 與差異（`git log <old-upstream>..<new-upstream>`；`git diff --name-status`），核對公開源碼、授權、是否新增私有 Pro 依賴、站點/OAuth/API 變更及遠端設定。固定新 commit，不直接依賴 upstream moving tag。
3. 在獨立測試 branch 以真正合併保存歷史，利用三方合併審核熱區。不要將全部檔案覆蓋成任一方，也不要自動將分支改成上游發行版。
4. 熱區清單：

| 熱區 | 必須保留的 fork 不變量 | 迴歸證據 |
|---|---|---|
| updater / manifest / CI | fork repo、community tag、固定 EXE、版本與 SHA-256、拒絕降版及異來源；無 frontend 熱更新 | updater policy/負向測試、Release 檢查、實機更新 |
| storage / database / auth / sync | Windows 目前使用者 DPAPI、fail-closed、資料庫 schema 安全、加密匯出相容；最小 token 權限、無憑據日誌 | schema/DPAPI migration 測試、跨使用者匯入、損壞與中斷測試 |
| i18n / UI | zh-TW、EN、zh-CN 字典/後端訊息、原始使用者資料不翻譯；改名專用流程與風險提示 | Node locale/alias、安全測試 + VM 逐頁截圖 |
| identity / package | MAAM Taiwan、`io.github.alan0830.maam`、本機資料目錄、`maam-taiwan-cue`，不得註冊原版 scheme | NSIS 與實機安裝/升級/並存、Cue callback |
| extension / MCP / external | 不包含 Pro overlay 或官方 API 設定；本機守門、最小權限、origin 與 token 安全 | 未授權拒絕、輪替、敏感讀取核准、公告同源及 XSS |
| workflow / dependencies | upstream-only workflows 仍 guard 原作者 repo，third-party action 固定 SHA，audit/SBOM，禁止測試分支 publish | workflow 檢查、Windows CI、供應鏈掃描 |

5. 在候選分支先跑本地 Unit/TypeScript/Vite/Rust 測試並記錄證據，再跑 Windows CI。完成 P0 真實 VM/測試帳號和安全收斂後整理 changelog、已知限制、digest、tag、候選 commit；未核准不得發布。勿覆寫現存 tag、Release 或二進位檔。
6. 版本選擇權交給 Alan：若只有驗證／修正，候選 `1.1.2`；有設備本機授權模型／加密 schema 等安全行為調整，推薦 `1.2.0`，並提供升級／同步相容性說明。這份規劃 **不調整目前 1.1.1 版本欄位**。
