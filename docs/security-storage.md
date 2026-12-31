# Windows 本機資料與憑據安全儲存（下一版測試分支）

本社群版使用 Windows DPAPI **目前使用者範圍**，不自行保存固定金鑰或使用
machine-wide 保護。加密、解密或遷移失敗時不回退明文寫入。下列 schema 3
與診斷收斂為下一版候選變更，並非已發布的 1.1.1；仍須通過真實 Windows 驗證。
候選分支版本號在 Alan 選定前仍為 1.1.1，**不得安裝到真實帳號／現有 1.1.1
資料目錄**（schema 3 遷移後舊正式版無法讀取）；只用乾淨 VM 與虛構資料。

候選桌面程式升級 bundled SQLite 至 3.54.1（rusqlite 0.41.1），修補 WAL/page-cache 相關已知漏洞；SQLite schema 3、DPAPI 封套及遷移交易邏輯不變。隔離 bundled SQLite 測試 36/36 通過，Windows 實際 DPAPI 執行仍待 CI。自建 sync-server 的相依性獨立管理，尚有 SQLite 修補待完成。

## 保護範圍

- 保留原 `MAAM-DPAPI-V1:` 封套及 ChatGPT Dot OAuth token、Gemini 更新
  Cookie 快取、延遲同步 Cookie 快取等程式自行管理的憑據檔。
- SQLite `accounts.db` 全部 JSON **payload 欄位**逐筆 DPAPI：
  `state`（設定、同步/WebDAV 憑據、本機 MCP/Browser Bridge token、API
  Gateway、雲端帳戶）、`accounts`、`external_agents`、`proxy_pools`、
  `proxy_nodes`、`custom_providers`、`groups`、`group_members`、
  `conversations`、`topics`、`prompt_templates`、`notes`、`messages`、
  `tasks`。包含串流訊息單筆更新 fast path、歷史分頁、搜尋及同步匯出。
- 舊 `accounts.json`、`accounts.json.bak` 保留原始內容並以 DPAPI 封套保護。
- 舊程式產生的 `diagnostics.log`、`diagnostics.log.1`、`page_error_diag.log`、
  `protocol-capture.json` 於新版本啟動時嘗試原地原子封裝為 DPAPI 密文，
  不刪除、不再讀入診斷、不再追加原始內容。若無法保護，保留原檔並記固定
  警告；未保護的歷史檔仍須由使用者處理。

這是資料流的逐筆加密，**不是 SQLCipher 或全磁碟加密**。SQLite 表名、
主鍵 owner/id（含帳號、群組及訊息 ID）、位置及 threads.first_live、
頁面結構、列數、密文大小仍可觀察。記憶體資料由程式正常使用；同一
Windows 使用者下的惡意程式、較高權限管理者或程序注入仍可能取得資料。

## 明確未加密及未驗證的範圍

- WebView2 管理的 Cookie、Local Storage、IndexedDB、網頁快取與其他
  browser profile 檔案不在逐列 DPAPI 範圍。
- `media_cache`（附件、圖片、影片、產物）、手動下載/另存、暫存工具
  參數/檔案、外部 CLI 或系統/第三方程序自行產生的檔案及 crash dump
  不由本機資料庫加密。
- sing-box 需直接讀取執行設定 JSON（如節點密碼/代理金鑰）；runtime/check
  設定檔不是 DPAPI 格式，正常生命週期會嘗試清除，非正常退出殘留與 ACL
  待 Windows 實測。勿分享 app 資料目錄。
- Chrome 擴充端候選版 pairing token 僅放受信任 extension context 的 session
  storage，重啟需重新配對；舊 profile 可能有明文殘跡，需重置 App 金鑰。
  本機 App 端 pairing token 在 DPAPI 設定列中，但擴充端不受本程式 DPAPI 封裝。
- 新診斷記錄只含固定事件分類及環境摘要，而非將整個日誌檔加密。
  舊外部診斷匯出、外部備份與其他網站/程序的原生日誌不在程式控制範圍。
  詳見 [PRIVACY.md](../PRIVACY.md)。
- Windows 以外平台仍用 schema 1 原本本機格式，不宣稱使用 macOS Keychain、
  Linux Secret Service 或手機安全硬體。程式直接建立的 Unix 憑據檔及新診斷
  記錄採 0600 新檔權限。

## 遷移、版本與失敗處理

| SQLite `PRAGMA user_version` | 格式／行為 |
| --- | --- |
| 1 | 原本 SQLite JSON（可能包含 1.0/1.1 遷移中斷的混合狀態），新版 Windows 遷移來源；非 Windows 沿用。 |
| 2 | 1.0.0–1.1.1 Windows DPAPI 憑據列格式，聊天、筆記等 payload 由新版遷移。已標記加密的憑據列缺少 DPAPI 封套會拒絕遷移，不當作舊明文。 |
| 103 | 下一版 Windows 遷移交易已提交、清理尚未完成；啟動重新檢查並重試清理，舊版不可開啟。 |
| 3 | 下一版 Windows 所有 JSON payload 受 DPAPI 保護；明文或損壞封套拒絕讀取。 |

這是 SQLite schema 版本，與 portable store `STORE_VERSION=2` 或 `.maam`
同步封裝版本不同。新版**可以遷移 schema 1/2**，不表示舊程式能讀 schema
3。已檢查 1.0.0（`7a22089`）及 `v1.1.1-community` 的
`Database::open`：只接受 SQLite 1/2，對 3 或 103 直接拒絕，未載入資料列。
非 Windows 也拒絕 2/3/103。

首次遷移在 IMMEDIATE 交易內逐頁驗證舊資料、加密、反向驗證及保留 ID/
順序；含冷歷史訊息與任務。檢查歷史順序與外鍵後，將 user_version=103
及密文列一同提交（Windows 遷移使用 synchronous=FULL），保護舊檔，
再 VACUUM 及 wal_checkpoint(TRUNCATE)，最後才改成 3。交易前中斷由
SQLite 回滾；交易後清理中斷保留 103，不允許正常寫入，重啟重試。
磁碟空間不足、其他程序持有資料庫、舊資料無效、外部 Windows 使用者
無法解密等皆可能阻止啟動或寫入。保留原檔及錯誤提示，不用空資料庫覆蓋。

這不是安全刪除保證：SSD wear leveling、NTFS 歷史、快照、先前備份、
中斷時的舊檔/WAL、已匯出的資料及暫存檔可能仍有歷史明文。必須實測中止
及磁碟清理；疑似洩漏的憑據應向平台撤銷/輪替。

### 效能取捨

選擇逐列 DPAPI 而非新增 SQLCipher，相容原 SQLite、跨裝置資料及 DPAPI
封套，不需新增依賴或管理資料庫金鑰。原 plaintext fingerprint 僅在記憶體
用於避免重複寫入，僅變更列重新加密。首次遷移、清理需要相應 CPU/磁碟
空間；歷史分頁只解密需要資料；群組搜尋逐列解密；冷歷史的媒體雜湊查找
（磁碟與記憶體未命中才執行）逐列解密，可能較 1.1.1 慢。尚未實測大型
Windows 歷史，140 筆的虛構 migration fixture 僅可證明行為，不是效能代表。發布前用虛構 1 萬及 10 萬筆歷史（含附件訊息）量測遷移
時間、RAM、搜尋、串流與冷媒體查找；若無法接受不得發布。

## 備份與移轉

1. 升級前在原 Windows 使用者能正常解密的環境使用既有加密匯出/同步
   （長且獨立的密碼），關閉 App 並備份各自 app 資料目錄。DPAPI 檔僅為
   原使用者的本機備份，不是跨使用者 portable 匯出。
2. 先用測試副本驗證重啟與跨使用者加密匯入。不要直接覆蓋或搬移原作者版
   App 的資料目錄或 profile。
3. 遷移到 3（包括清理中的 103）後，不支援直接降至 1.1.1 或之前；
   回退應關閉 App，還原該舊版本遷移前的完整備份。
4. 跨 Windows 使用者/機器無法解密時應明確報錯，不清空或接受明文。
   回到能解鎖的原環境做加密匯出。

## Windows WebView2 Cookie 目錄 ACL 查核

程式使用 `%APPDATA%\io.github.alan0830.maam\profiles\<account UUID>`，
已有 WebView2 profile 路徑綁定檢查，但不是 DACL 稽核。
在乾淨 Windows VM 以虛構測試帳號產生 Cookie DB、關閉 App 後執行：

```powershell
.\scripts\audit-webview-acl.ps1
```

腳本只讀指定 profile 目錄、各子目錄和 Cookie 檔 ACL；不讀 Cookie 內容、
不輸出檔案路徑、使用者名稱、SID 或 UUID、不更動權限。JSON 結果含數量及
PASS/FAIL/INCONCLUSIVE/NOT_TESTED。保守規則：目前使用者及必要的
SYSTEM/Administrators 為例外，其他擁有資料讀寫、刪除、變更 ACL/所有權
的 Allow ACE 標記為失敗。Deny ACE、群組成員、AppContainer 與有效權限
仍需 Windows 管理者確認。沒有 Cookie 檔不可回報 PASS；重解析點略過且
標記不確定。不要直接套用 icacls /reset 或刪除系統必要 ACL，可能破壞
WebView2 沙箱。另有 `scripts/test-webview-acl.ps1` 僅在臨時目錄建立
虛構 ACL fixture；需 Windows CI 執行。實際 Cookie 權限未測。

## 回歸證據與發布門檻

Windows CI 執行現有 `windows_dpapi` 及 `storage::database::tests`；
新增 schema 2→3、全表封套、歷史/備註/任務、fast path、不留虛構明文、
交易回滾、103 pending 重試、損壞歷史及受保護憑據明文竄改測試，另含
MCP/Browser Bridge 虛構 token 的遷移標記。診斷執行
`observability::tests`、`node --test scripts/test-diagnostic-privacy.mjs`。
測試僅用虛構資料，CI 不等同乾淨 Windows 真實登入、異帳戶 DPAPI 回復、
強制結束 App、WebView ACL 或升級後資料還原證據。
