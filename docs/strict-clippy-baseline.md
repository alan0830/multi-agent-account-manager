# Strict Clippy 基準分類（Windows CI #10）

來源：PR #4 [基準 a4fcf0c](https://github.com/alan0830/multi-agent-account-manager/commit/a4fcf0cb68e65090e3f13f0c92bcf45b0fef4a55)，[CI #9](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52940316338/job/163904613735) 的 204 個 heading 包含摘要且只列出前 120 個具有位置的診斷。原始 #9 log 只有部分診斷；因此改採同一批 Rust 源碼、只增加診斷證據的 [commit 7631fd9](https://github.com/alan0830/multi-agent-account-manager/commit/7631fd9c3f75a2317ffb6210f107c8dd9cc6019c) [Windows CI #10 rust-quality](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52964277502/job/163984413521)。

實測固定基準：Rust 1.101.0（4fe83d837，2026-12-22）；strict clippy `-D warnings` 仍 FAIL。JSON 共 394 筆 compiler-message，394 筆有 primary span；0 無 primary span、0 JSON malformed。依 (lint, file, line, column) 去重得到 **201 個位置**（lib 與 lib-test 診斷重複；不能把 394、204 或 201 任意混稱獨立錯誤）。下表逐項用 201 作分母；Raw 仍保留供追溯。所有位置都在公開 repo 的原始碼，但公開 source 不代表一定在 community 預設 runtime 可達。私有 overlay 未取得且不得模擬其使用。

## Lint 分類

| lint | 位置 | Raw | 主要檔案（位置數） | 建議 |
|---|---:|---:|---|---|
| `too_many_arguments` | 47 | 94 | `src/lib.rs` 12；`src/protocol_muse.rs` 5；`src/protocol_dot.rs` 4；`src/session_manager/group_chat.rs` 4；`src/singbox_sidecar.rs` 4；`src/protocol_hark.rs` 3；`src/session_manager/notes_desktop_tools.rs` 3；`src/self_hosted_sync.rs` 2；`src/session_manager/accounts_proxy.rs` 2；`src/session_manager/mod.rs` 2；`src/group_transport.rs` 1；`src/im_channel.rs` 1；`src/protocol_gemini.rs` 1；`src/session_manager/auth_providers.rs` 1；`src/session_manager/cloud_sync.rs` 1；`src/session_manager/webview_lifecycle.rs` 1 | C：私有函式依呼叫邊界抽參數 struct；公開 protocol/Tauri command 保留簽名，確有理由才局部 allow。 |
| `type_complexity` | 21 | 42 | `src/singbox_sidecar.rs` 8；`src/session_manager/mod.rs` 4；`src/session_manager/group_chat.rs` 2；`src/session_manager/group_execution.rs` 2；`src/browser_bridge.rs` 1；`src/proxy_bridge.rs` 1；`src/session_manager/direct_chat.rs` 1；`src/session_manager/webview_lifecycle.rs` 1；`src/sync_bundle.rs` 1 | C：型別別名（不變更公開 API）。 |
| `dead_code` | 20 | 35 | `src/storage.rs` 5；`src/hot_update.rs` 3；`src/singbox_sidecar.rs` 3；`src/providers.rs` 2；`src/session_manager/accounts_proxy.rs` 2；`src/agent_backend.rs` 1；`src/im_channel.rs` 1；`src/platform.rs` 1；`src/protocol_dot.rs` 1；`src/session_manager/mod.rs` 1 | B：逐項確認 cfg／測試／可能 overlay；保留介面或精確 cfg 局部 allow 理由。 |
| `question_mark` | 15 | 30 | `src/singbox_sidecar.rs` 6；`src/session_manager/group_execution.rs` 4；`src/session_manager/group_chat.rs` 2；`src/hot_update.rs` 1；`src/protocol_dot.rs` 1；`src/protocol_muse.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `needless_return` | 11 | 22 | `src/session_manager/direct_chat.rs` 3；`src/protocol_dot.rs` 2；`src/session_manager/auth_providers.rs` 2；`src/lib.rs` 1；`src/protocol_xiaodou.rs` 1；`src/self_hosted_sync.rs` 1；`src/singbox_sidecar.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `collapsible_if` | 8 | 16 | `src/session_manager/group_chat.rs` 2；`src/session_manager/media_cache.rs` 2；`src/session_manager/webview_lifecycle.rs` 2；`src/protocol_cue.rs` 1；`src/protocol_muse.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `needless_borrow` | 7 | 14 | `src/session_manager/notes_desktop_tools.rs` 5；`src/protocol_dot.rs` 1；`src/session_manager/mod.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `chunks_exact_to_as_chunks` | 6 | 12 | `src/doc_extract.rs` 5；`src/protocol_xiaodou.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `if_same_then_else` | 6 | 12 | `src/protocol_xiaodou.rs` 2；`src/group_transport.rs` 1；`src/session_manager/cloud_sync.rs` 1；`src/session_manager/group_execution.rs` 1；`src/singbox_sidecar.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `large_enum_variant` | 6 | 12 | `src/protocol_muse.rs` 2；`src/protocol_client.rs` 1；`src/protocol_hark.rs` 1；`src/session_manager/direct_chat.rs` 1；`src/session_manager/webview_lifecycle.rs` 1 | C：先評估 boxing 的介面／配置與跨平台影響；不可盲改公開 ProtocolOutcome。 |
| `unnecessary_sort_by` | 4 | 8 | `src/session_manager/group_chat.rs` 2；`src/group_orchestrator.rs` 1；`src/session_manager/mod.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `double_ended_iterator_last` | 3 | 6 | `src/platform.rs` 1；`src/protocol_muse.rs` 1；`src/sync_bundle.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `manual_strip` | 3 | 6 | `src/group_orchestrator.rs` 3 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `useless_conversion` | 3 | 6 | `src/session_manager/accounts_proxy.rs` 1；`src/session_manager/cloud_sync.rs` 1；`src/session_manager/webview_lifecycle.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `let_underscore_future` | 2 | 4 | `src/session_manager/mod.rs` 1；`src/session_manager/notes_desktop_tools.rs` 1 | A2：確認現有 spawn 的 JoinHandle 分離語意，顯式 drop；不得 await 或 abort。 |
| `manual_checked_ops` | 2 | 4 | `src/hot_update.rs` 1；`src/protocol_xiaodou.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `manual_div_ceil` | 2 | 4 | `src/protocol_hark.rs` 1；`src/protocol_muse.rs` 1 | A：Muse 受 Vec 長度上限保護；Hark 解析 u64 Retry-After 極端值會改 overflow 行為，暫停保留並回報 Alan。 |
| `needless_lifetimes` | 2 | 4 | `src/protocol_muse.rs` 2 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `result_large_err` | 2 | 4 | `src/protocol_xiaodou.rs` 2 | C：先評估 boxing 的介面／配置與跨平台影響；不可盲改公開 ProtocolOutcome。 |
| `useless_borrows_in_formatting` | 2 | 4 | `src/protocol_muse.rs` 2 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `cloned_ref_to_slice_refs` | 1 | 1 | `src/session_manager/tests.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `collapsible_match` | 1 | 2 | `src/platform.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `comparison_to_empty` | 1 | 2 | `src/protocol_cue.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `derivable_impls` | 1 | 2 | `src/storage.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `explicit_counter_loop` | 1 | 2 | `src/session_manager/webview_lifecycle.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `field_reassign_with_default` | 1 | 2 | `src/singbox_sidecar.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `filter_next` | 1 | 2 | `src/mcp_bridge.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `for_kv_map` | 1 | 2 | `src/proxy_bridge.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `items_after_test_module` | 1 | 1 | `src/platform.rs` 1 | C：可移測試模組到檔末，禁止改 API；若跨平台條件複雜先評估。 |
| `iter_kv_map` | 1 | 2 | `src/session_manager/media_cache.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `iter_overeager_cloned` | 1 | 2 | `src/session_manager/cloud_sync.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `let_and_return` | 1 | 2 | `src/session_manager/mod.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `manual_clamp` | 1 | 2 | `src/session_manager/webview_lifecycle.rs` 1 | A2：確認上下界常數，不可引進 panic。 |
| `manual_contains` | 1 | 2 | `src/protocol_hark.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `manual_map` | 1 | 2 | `src/session_manager/group_chat.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `manual_pattern_char_comparison` | 1 | 2 | `src/protocol_gemini.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `match_like_matches_macro` | 1 | 2 | `src/desktop_tools.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `needless_as_bytes` | 1 | 2 | `src/observability.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `needless_bool` | 1 | 2 | `src/session_manager/webview_lifecycle.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `needless_borrows_for_generic_args` | 1 | 2 | `src/session_manager/webview_lifecycle.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `needless_option_as_deref` | 1 | 2 | `src/session_manager/direct_chat.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `op_ref` | 1 | 2 | `src/session_manager/mod.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `ptr_arg` | 1 | 2 | `src/singbox_sidecar.rs` 1 | C：評估私有參數型別與呼叫端，若跨公開界面則先回報。 |
| `redundant_pattern_matching` | 1 | 2 | `src/session_manager/auth_providers.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `single_match` | 1 | 2 | `src/singbox_sidecar.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `to_string_in_format_args` | 1 | 1 | `src/protocol_gemini.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `trim_split_whitespace` | 1 | 2 | `src/protocol_muse.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `unnecessary_cast` | 1 | 2 | `src/platform.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |
| `unnecessary_lazy_evaluations` | 1 | 2 | `src/singbox_sidecar.rs` 1 | A/A2：機械等價改寫、逐檔審查與測試；安全／行為差異不得硬套。 |

## 各檔案統計

| File | 唯一位置 | Raw |
|---|---:|---:|
| `src/singbox_sidecar.rs` | 27 | 51 |
| `src/protocol_muse.rs` | 16 | 32 |
| `src/lib.rs` | 13 | 26 |
| `src/session_manager/group_chat.rs` | 13 | 26 |
| `src/session_manager/mod.rs` | 12 | 24 |
| `src/session_manager/webview_lifecycle.rs` | 10 | 20 |
| `src/protocol_dot.rs` | 9 | 18 |
| `src/session_manager/notes_desktop_tools.rs` | 9 | 18 |
| `src/protocol_xiaodou.rs` | 7 | 14 |
| `src/session_manager/group_execution.rs` | 7 | 14 |
| `src/protocol_hark.rs` | 6 | 12 |
| `src/session_manager/direct_chat.rs` | 6 | 12 |
| `src/storage.rs` | 6 | 12 |
| `src/doc_extract.rs` | 5 | 10 |
| `src/hot_update.rs` | 5 | 10 |
| `src/platform.rs` | 5 | 9 |
| `src/session_manager/accounts_proxy.rs` | 5 | 10 |
| `src/group_orchestrator.rs` | 4 | 8 |
| `src/session_manager/auth_providers.rs` | 4 | 8 |
| `src/session_manager/cloud_sync.rs` | 4 | 8 |
| `src/protocol_gemini.rs` | 3 | 5 |
| `src/self_hosted_sync.rs` | 3 | 6 |
| `src/session_manager/media_cache.rs` | 3 | 6 |
| `src/group_transport.rs` | 2 | 4 |
| `src/im_channel.rs` | 2 | 4 |
| `src/protocol_cue.rs` | 2 | 4 |
| `src/providers.rs` | 2 | 2 |
| `src/proxy_bridge.rs` | 2 | 4 |
| `src/sync_bundle.rs` | 2 | 4 |
| `src/agent_backend.rs` | 1 | 2 |
| `src/browser_bridge.rs` | 1 | 2 |
| `src/desktop_tools.rs` | 1 | 2 |
| `src/mcp_bridge.rs` | 1 | 2 |
| `src/observability.rs` | 1 | 2 |
| `src/protocol_client.rs` | 1 | 2 |
| `src/session_manager/tests.rs` | 1 | 1 |

## 20 個 dead_code 位置的 source review
- 已確定 overlay 專屬用途：`agent_backend.rs:41` BackendAuthContext 欄位；實際消費者位於同檔 443–466，`cfg(all(has_local_extensions, feature = "pro-plugins"))`。
- 已確定社群停用功能：`hot_update.rs:62,260,472` FrontendHotUpdateCheck／active_hot_bundle_version／check_frontend_hot_update，僅此檢查鏈在公開版無外部呼叫。不能為了消 lint 啟用 frontend 熱更新。
- 已確定其他平台 cfg 用途：`platform.rs:7132` test_proxy_node_for_target 由 `singbox_mobile.rs:1349` 呼叫；`singbox_sidecar.rs:6113` 明確 mobile cfg。
- 已確認部分測試用：`singbox_sidecar.rs:1827,2136,3200` helper／parser／test config；parser 在 6368,6378,6383、test config 在 6437,6467,6500,6526 有測試用法。保留原 helper 及跨平台用途，評估 `cfg(test)` 是否需兼容 overlay。 `providers.rs:30,98` 聚合診斷：gemini 和 from_plugin_id 在 agent_backend.rs:594、584 有測試呼叫；plugin_id 公開 helper 沒有非測試 caller，不可聲稱私有 overlay 已驗證。
- 無公開非測試 caller，可能是 overlay／上游合併介面，不能確認私有程式碼實際引用：`im_channel.rs:1092`、`protocol_dot.rs:4613`、`session_manager/accounts_proxy.rs:143,5018`（多個 methods；observed_cap/remaining_est 欄位仍有內部計算，但沒有讀回結構欄位）、`session_manager/mod.rs:5254`、`storage.rs:611,637,745,753,765`。 `extensions.rs:149,168` 有 `has_local_extensions` 下 local gateway、studio wrappers；`build.rs:291–300` 僅在私有 local module 存在時設 cfg。存取不到 overlay，因此只能列「可能／保留 API」，不是已驗證 overlay-only。
- 其餘 181 個唯一位置是非 dead_code 公開 repo 的程式碼診斷（含測試專屬位置，例如 session_manager/tests.rs:732、protocol_gemini.rs:1357、platform.rs:7747 的測試模組順序）；公開來源的 lint 多數可正常重現於預設 Windows community lib/test，不能把所有診斷歸為 overlay。

## 工具鏈提案（未改動）
CI #9 log 顯示同一 runner 由 1.100.1 升級浮動 stable 至 Rust 1.101.0。建議全綠後經 Alan 核准固定 `1.101.0`（或當時實測全綠的精確版本）於 `rust-toolchain.toml` 和 action toolchain 參數，同時固定 rustfmt/clippy components。定期以獨立升級 PR 追蹤 RustSec 與 lint；不降低 -D warnings，也不永久凍結安全更新。


## 不直接套用的行為差異
- `protocol_hark.rs` 的 `(s + 59) / 60` 改為 `s.div_ceil(60)`，對極端 `u64` Retry-After 值可能改變溢位／錯誤行為。本輪不動該檔案，將安全修正與行為取捨另列給 Alan 核准，而不是混入機械式批次。
