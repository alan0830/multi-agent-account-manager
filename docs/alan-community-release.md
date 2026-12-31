# MAAM Taiwan 個人社群版（Windows x64）

本分支從已驗證的 **MAAM Taiwan 1.0.0（上游 v0.9.19）** 整合至 **1.1.0（上游 v0.10.0）**，1.1.1 修正備註名稱入口不明顯的問題：帳號列、會話標題與詳細資料均提供獨立改名按鈕。使用相同 App ID、安裝目錄、資料目錄和自主更新來源。原始 1.0.0 分支保留不變。不是上游官方版或私有 Pro 版本；原作者、授權與參考資料保留在儲存庫內。此分支目前只建立 Windows x64 安裝程式，尚未驗證 Android、iOS 或 macOS 發行。

## GitHub Actions：一鍵建置 EXE

1. 在 [自己的 GitHub 儲存庫](https://github.com/alan0830/multi-agent-account-manager) 啟用 Actions（fork 的 Actions 可能預設停用）。
2. 新增的 **MAAM Taiwan Windows Community** 工作流程會在推送到 `alan/community-v1.1.0` 或 `alan/community-v1.1.1` 時自動執行一次建置；合併至預設分支後，可在 **Actions → MAAM Taiwan Windows Community → Run workflow** 選擇分支，手動建置。
3. 預設 `publish_release=false`，只產生 Actions artifact（不建立 Release、不推送 tag）。成功後在該執行的 Artifacts 下載 `maam-taiwan-windows-x64-1.1.1`，解壓縮可取得 `maam-taiwan-community-windows-x64-setup.exe`、SHA-256 校驗檔及元件授權。
4. 確認乾淨 Windows VM 的安裝、啟動、解除安裝、帳號及更新功能後，才在**預設分支**手動勾選 `publish_release`。此動作才會建立 `v1.1.1-community` 及公開 GitHub Release（若同版 tag 或 Release 已存在，工作流程會拒絕覆寫；若刻意發布但中途上傳失敗，需先確認已建立的 tag／Release 狀態再處理，不會自動刪除）。未合併的測試分支不能發布。
5. 升級請先設定新版本（例 `npm run version:fork -- 1.1.2`）；程式會同步更新 package.json、package-lock.json、Cargo.toml、Cargo.lock、Tauri 設定中的版本。 `npm run version:check` 會檢查全部六個版本欄位；版本採獨立三段數字，不沿用上游標籤。建立新 commit 並推送後，再執行預設分支的發布流程。

原作者的多平台／官方版發行、Docker 和贊助商 README 同步工作流程仍保留供參考，但執行工作已限制只能在原作者的儲存庫執行，避免誤觸發。本工作流程只用開源社群版、鎖定依賴及經 SHA-256 驗證的 Windows sing-box sidecar，沒有載入私有 Pro 元件或官方服務設定。未配置 Windows 簽章憑證，EXE 未簽章；不要忽略來源和 SHA-256 驗證。

如需在 Windows 本機建置，準備 Node.js 22、Rust stable、Visual Studio C++ Build Tools、WebView2：

```powershell
npm ci
npm run version:check
node scripts/fetch-sing-box.mjs --targets x86_64-pc-windows-msvc
$env:DIEHAO_EDITION = 'community'
$env:DIEHAO_SERVER_URL = ''
$env:DIEHAO_PRO_PUBLIC_KEY_B64 = ''
$env:MAAM_RELAY_URL = ''
npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis --config src-tauri/tauri.desktop.conf.json --ci
```

## 獨立安裝與更新

| 設定 | 本 fork |
| --- | --- |
| 產品名稱 | MAAM Taiwan |
| App ID | `io.github.alan0830.maam` |
| Windows EXE | `maam-taiwan.exe` |
| NSIS 預設安裝目錄 | `MAAM Taiwan`（每人安裝在 LocalAppData，所有人安裝在 Program Files） |
| 預設 Windows 應用程式資料 | `%APPDATA%\io.github.alan0830.maam`（與上游 App ID 分開）|
| 桌面 Cue 瀏覽器回呼 | `maam-taiwan-cue://` |
| GitHub Releases | `alan0830/multi-agent-account-manager` |

本 fork 不自動讀取／搬移原作者版的資料，也不註冊原版的 `cuedev://` Windows 回呼處理器。Cue 自動登入能否正常接受新回呼 scheme 取決於服務端，尚未完成真實帳號驗證；若服務端不接受新 scheme，可使用原程式已有的手動匯入授權回呼／憑據流程。不要同時進行兩個 App 的 OAuth 登入。請先使用乾淨 Windows VM 與測試帳號驗證；上游安裝目錄、移除項目、資料夾及其登入狀態均應保持不變。

本版僅從自己的 Releases 查詢 `latest-community.json` 或 GitHub Releases API，要求 `v<version>-community` 版本、正確 Windows x64 檔名及有效 SHA-256。拒絕上游儲存庫、官方安裝包、其餘平台、錯誤或較舊版本的更新；不使用上游私有前端熱更新及強制版本政策。尚未發行時會顯示目前無可用獨立版本。

下載 Actions artifact 或 Releases 後，在 PowerShell 的檔案所在目錄核對：

```powershell
Get-FileHash .\maam-taiwan-community-windows-x64-setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS-community.txt
```

兩者的 64 位十六進位雜湊應相同。SHA-256 不是提供者身分簽章，不取代取得來源的信任。

## 授權與 sidecar 原始碼

本應用程式保留原專案 Apache-2.0 授權及原作者歸屬。本 Windows 安裝程式也包含獨立的 sing-box v1.12.24 可執行檔；它具有自己的 GPL-3.0-or-later 授權：

- [原作者專案](https://github.com/ldjx7/multi-agent-account-manager)
- [本 fork 原始碼](https://github.com/alan0830/multi-agent-account-manager)
- [sing-box v1.12.24 對應原始碼及建置資料](https://github.com/SagerNet/sing-box/tree/v1.12.24)
- [sing-box v1.12.24 授權全文](https://github.com/SagerNet/sing-box/blob/v1.12.24/LICENSE)

建置產物附上兩套元件的授權文件。對外散布前，應另行確認 sing-box 對應原始碼提供及其他 GPL 散布義務（不能只以本專案 Apache-2.0 授權概括整個套件）。本文件不是法律意見。
