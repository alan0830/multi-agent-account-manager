# 社群版 Pro 依賴隔離與完整 audit（2026-12-31）

基準：`a4fcf0cb68e65090e3f13f0c92bcf45b0fef4a55`（[CI #9](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52940316338)）。此工作不變更正式版、tag、App ID、DPAPI 格式、資料庫版本與發布 gate；不產生新安裝包。

## A（採用）：移除社群版未使用的 Pro 依賴宣告

- 在基準 `src-tauri/Cargo.toml:13,49,52,66,71–72,82,89,92`，移除直接選用的 keyring（Windows、Apple、Linux 三處）、rquickjs（桌面／行動兩處）、zeroize、jni、ndk-context 共八處；正常程式的間接相依（如 zeroize 1.9.2、Android jni/k-context 若其他必要套件需要）仍由 Cargo 解析。
- 在公開追蹤的 `src-tauri/src/**/*.rs` 與 `build.rs` 全字匹配搜尋 `keyring|rquickjs|zeroize|jni|ndk_context` 沒有呼叫端；只有 manifest 宣告。公開 `extensions.rs`、`agent_backend.rs`、`protocol_client.rs`、`providers.rs`、`site_adapters.rs`、`session_manager/mod.rs` 的 Pro branch 以 `all(has_local_extensions, feature = "pro-plugins")` 維護上游共享的 cfg 邊界，並由基準 `build.rs:291–310` 探測非公開 `src/extensions_local/mod.rs`。Git 沒有追蹤該私有 overlay 目錄。
- 保留空的 `pro-plugins` feature 名稱僅供既存 cfg 檢查使用；新 `build.rs:1–5` 明確拒絕任何啟用此 feature 的編譯，不提供假的 Pro runtime 或圖形相容聲明。不修改上游原作者 repository。
- 實際本地執行 `rustc --edition=2021 --cfg 'feature="pro-plugins"' --emit=metadata src-tauri/build.rs`，退出 1，**只有一個錯誤**：`error: MAAM Taiwan Community does not support pro-plugins; use the upstream Pro overlay build.` 出自 `src-tauri/build.rs:3:1`。不是私有 overlay 完整編譯（私有程式碼不可取得）；社群版預設 18 Rust filter/Windows runtime 回歸需 CI，不能把此診斷當作 Pro API 相容性實測。
- 上游合併衝突面集中於上述 manifest 8 行、feature 宣告、build.rs 頂端拒絕、resolver 產出的 lockfile；公開 runtime API 呼叫端不變。上游原版仍保留私有 overlay 的 manifest/feature 契約。基準 `.github/workflows/release.yml:131–134,451–454,555–556,603–604,970–973` 及 `scripts/tauri-pro.mjs:9–24` 顯示原版需要額外取得私有 overlay，再套用及啟用功能。fork 的原作者 workflow repo guard 保持不變。未取得 overlay，不可斷言現有 apply-pro.mjs 能重新注入宣告；若開發者需要 Pro，應在上游私有建置環境測試、復原/注入 feature 與完整相依、單獨 audit 其 lockfile。未經此流程的 fork 不支援 Pro。合併新版須重做三平台 graph 與完整 audit，不能直接選上游 Cargo.lock 蓋回 optional 鏈。

### Cargo 實際 normal/build graph

Rust stable 1.101.0，`cargo tree --manifest-path src-tauri/Cargo.toml --locked --target <triple> -e normal,build --prefix none --format '{p}'`；先在基準對每個 target 各執行預設及加 `--features pro-plugins`，再在移除宣告並由 Cargo offline resolver 重建 lockfile 後，以 `--locked --offline` 重跑。12 次圖解析均 exit 0；下表是去除重複樹枝「(*)」標記後的唯一 package 輸出集合數，不代表安裝時功能可用，也不是 target 實際編譯。

| target | before default | before Pro | after default | after marker only | 預設集合前後 |
|---|---:|---:|---:|---:|---|
| x86_64-pc-windows-msvc | 386 | 394 | 386 | 386 | 完全一致 |
| x86_64-unknown-linux-gnu | 510 | 526 | 510 | 510 | 完全一致 |
| x86_64-apple-darwin | 391 | 396 | 391 | 391 | 完全一致 |

基準 Pro graph 額外 Windows 8 package：allocator-api2 0.2.22、keyring 3.6.3、rquickjs/rquickjs-core/rquickjs-sys 0.15.0、windows-sys 0.60.2、windows-targets 0.53.5、windows_x86_64_msvc 0.53.1。
Linux 額外 16：allocator-api2 0.2.22、block-padding 0.3.3、cbc 0.1.2、dbus-secret-service 4.2.1、hkdf 0.12.4、keyring 3.6.3、num 0.4.3、num-bigint 0.4.8、num-complex 0.4.6、num-integer 0.1.47、num-iter 0.1.46、num-rational 0.4.2、rquickjs/rquickjs-core/rquickjs-sys 0.15.0、zeroize_derive 1.5.0。macOS 額外 5：allocator-api2、keyring、rquickjs/rquickjs-core/rquickjs-sys（同版本）。
基準 lockfile 還有 optional secret-service 4.0.0 → zbus 4.4.0 → zvariant 4.2.0，但上述三個目標的 normal/build graph（包括基準 Pro marker 試算）均未選中這些舊版本。它們不能因此自 audit 忽略。變更後各目標 marker graph 與 default 集合完全一致，但 marker 編譯刻意拒絕。

Cargo 官方 resolver 由原 lockfile 重解析，751→703 packages，48 個原本僅在被移除的 optional 路徑上的 package 被裁減；沒有新 package/version 或既有 checksum 修改。仍保留條目中有 22 組 dependency 名稱 disambiguation（移除其他同名版本後 Cargo 格式不再列版本）、或因 optional 邊消失的依賴變化。沒有人工刪除 lockfile 條目造假。

### 完整 audit JSON 摘要

同一 [RustSec advisory DB](https://github.com/RustSec/advisory-db/commit/6aaad571bbeecb7ecc298d5f60e29ee591834288)（1712 advisories）比較 `cargo audit --file <lockfile> --db <same-db> --no-fetch --json`，official cargo-audit 0.23.0 Linux release archive 核對 SHA-256 `b77993532b253fcbf550996d7716465ec3d734d4e74e7f87bfb65a19add0fb59`。前後結果依真實 JSON 的 vulnerabilities.list/ warnings 分類。

| advisory | before | after |
|---|---|---|
| RUSTSEC-2026-0740 zbus 4.4.0 | 1 | 0 |
| RUSTSEC-2026-0724 zbus 4.4.0 | 1 | 0 |
| RUSTSEC-2026-0741 zvariant 4.2.0 | 1 | 0 |
| 完整 vulnerabilities.count | 3 | 0 |
| exit code | 1 | 0 |
| warnings: unmaintained | 9 | 6 |
| warnings: unsound | 1 | 1 |
| warnings: yanked | 1 | 1 |

```json
{"before":{"vulnerabilities":{"found":true,"count":3,"list":["RUSTSEC-2026-0740/zbus@4.4.0","RUSTSEC-2026-0724/zbus@4.4.0","RUSTSEC-2026-0741/zvariant@4.2.0"]},"warning_counts":{"unmaintained":9,"unsound":1,"yanked":1},"exit":1},"after":{"vulnerabilities":{"found":false,"count":0,"list":[]},"warning_counts":{"unmaintained":6,"unsound":1,"yanked":1},"exit":0}}
```

仍有 chrono 0.4.45、proc-macro-error 1.0.4、unsafe-libyaml 0.2.11、zbus_names 4.3.5、zvariant 5.15.2、zvariant_derive 5.15.1 unmaintained warnings；glib 0.18.5 unsound；field-offset 0.3.6 yanked。保留既有 gate 的 warning 語意與完整資料庫更新，不宣稱零風險。CI 必須再用原 gate 驗證；本地 Node 31/31、版本 check 1.1.1、build.rs 新行 rustfmt pass。全套應用 Rust filters 與實際 Windows build 待整合 CI，未以 Linux metadata 代替。

## B（未採用）：keyring 4 的成本與測試計畫

[keyring 4.2.0 官方 API](https://docs.rs/keyring/4.2.0/keyring/) 分為 `v1`/ `cli`；需要控制各平台 store 者應直接依賴 [keyring-core](https://docs.rs/keyring-core/1.1.1/keyring_core/) 並選原生 store，不能照搬舊 manifest 的 `windows-native`、`apple-native`、`sync-secret-service`、`crypto-rust`、`vendored` features。公開 Rust 程式碼沒有呼叫點（搜尋結果如方案 A）；私有 overlay 是否用 Entry、service/user 傳值、target、跨執行緒鎖或平台特定條目無法查證。社群版單改版本不會改任何功能，卻會增加無使用價值的 lockfile 攻擊面；不能宣稱 Pro credential 相容。

若日後上游維護者明確需要 4.x、提供私有 overlay 並獨立測試：核對 service/account/target/collection 命名與 ID，保留 v3 原有 namespaces，不把密鑰輸出到 log，不用真實憑據。每個平台以 v3.6.3 建立虛構舊格式條目，再用 v4 讀取（文字、非 UTF-8 bytes、空/長值）、改密碼/輪替、重啟讀取、多帳號隔離、刪除、不存在、權限拒絕、鎖定／取消授權、同一 namespace 不重複建立；驗證失敗時保留 v3 舊條目、不清庫或明文 fallback；跨版本正向與回退明確測試，不支援回退就列文件。
- Windows 11 x64 Credential Manager：普通使用者隔離兩個 profile，測試讀、寫、更新、刪、Unicode／binary，重啟；在另一 Windows profile 讀取應被拒；確認 Credential Manager 的 target/service 名稱不變。
- macOS x64/arm64 Keychain：login keychain lock/unlock、拒絕授權、取消提示、binary v3 讀取、重啟及不同使用者；不授予放寬 ACL 的權限。
- Linux x64 Secret Service：獨立 D-Bus session、測試 collection lock 與 prompt、gnome-keyring/KWallet 實作各自相容；無 session、服務未啟動或 locked 時顯式失敗；不可靜默寫明文。測試新舊條目的 service/account/attributes 與 collection；空／長／畸形 payload 錯誤；audit 4.x 全 lockfile。未實做、未執行上述測試。

## C（不需）：限期例外

A 的完整 lockfile audit 已退出 0，未新增 `audit.toml` 例外。B 與 C 均不實作。如果後續 advisory database 有新漏洞，須重新分析，不得沿用本輪結論。C 如日後確無技術解法，仍要 Alan 事先書面核准，逐 advisory 限定理由、三平台證據、≤90 天失效及負責人、過期 CI fail；不能把 gate 改為 warning。
