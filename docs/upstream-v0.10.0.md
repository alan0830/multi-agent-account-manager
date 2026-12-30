# MAAM Taiwan 1.1.0：上游 v0.10.0 開源整合

- 保留 1.0.0 分支（上游 v0.9.19），並以其已通過 Windows CI 的 commit `7a220893e3b7d8e060ef766c65645a2d6bfad396` 為起點。
- 上游開源原始碼固定至 [`1b93ba5f7ccfaf2ddbdcc0418fa55d42761774b8`](https://github.com/ldjx7/multi-agent-account-manager/commit/1b93ba5f7ccfaf2ddbdcc0418fa55d42761774b8)（v0.10.0）。
- 整合公開的 Agent backend 介面、現有原生協定平台的改進、Gemini 背景保活與系統代理處理、對話與群組執行流程、介面改善及多模態設定文字。
- 外掛架構的公開介面保留，但不引入私有 Pro 擴充、不啟用 `pro-plugins` 功能或官方服務。外掛執行環境及依賴私有 Pro 的 Agent／網關等功能不承諾可用；測試確認社群版無外掛執行環境，內建平台後端仍可解析。
- 1.0.0 的 Windows DPAPI 密文格式、本機資料庫遷移、獨立 App ID、更新來源與安裝目錄維持不變；新增上游 UI 字串的臺灣繁體中文翻譯。
- 1.1.0 與 1.0.0 使用相同 App ID，因此設計上是同一套應用程式的升級，而非與 1.0.0 並存；先備份或加密匯出，再於測試 VM 驗證升級、資料與登入。原作者版仍為獨立程式。
- Windows CI 會驗證版本、語系、更新政策、Cue 回呼、社群版後端隔離、帳號角色相容性與 DPAPI，最後產生 NSIS 安裝包。真實帳號操作及 Windows VM 安裝／升級仍須另行確認。
