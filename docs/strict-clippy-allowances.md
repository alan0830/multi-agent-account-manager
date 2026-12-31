# Clippy localized allowances review

CI verified the integrated C4 source on Windows Server 2025 in [run #21](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52992612507), 2026-12-31 (Taiwan time); the docs-only [run #22](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52994875359) confirmed six residual Hark sites. Alan approved the Hark overflow behavior fix on 2027-01-01. The two subsequent Hark batches are documented below; refer to [draft PR #4](https://github.com/alan0830/multi-agent-account-manager/pull/4) for their actual CI outcomes. No global allow, gate flag or lint level changed. Total newly added localized allowances: 57 (18 conditional dead-code and 39 item-local Clippy). Six test/mobile-only items were cfg-gated; 21 complex sites refactored with aliases and 16 private argument sites grouped (nine C2, three C2b, two C4, two Hark).

## B — dead-code allowances

| Location | Item | Attribute | Exact source reason |
|---|---|---|---|
| `src-tauri/src/agent_backend.rs` | `pub struct BackendAuthContext<'a> {` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | The optional extension backend consumes all four context fields; public built-ins do not. |
| `src-tauri/src/hot_update.rs` | `pub struct FrontendHotUpdateCheck {` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | Frontend hot-update checks are intentionally inactive in Community; retain the upstream helper. |
| `src-tauri/src/hot_update.rs` | `pub fn active_hot_bundle_version(app: &AppHandle) -> Option<String> {` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | Frontend hot-update checks are intentionally inactive in Community; retain the upstream helper. |
| `src-tauri/src/hot_update.rs` | `pub async fn check_frontend_hot_update(app: &AppHandle) -> Option<FrontendHotUpdateCheck> {` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | Frontend hot-update checks are intentionally inactive in Community; retain the upstream helper. |
| `src-tauri/src/im_channel.rs` | `pub async fn push_to_bound_group_channels(` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | No public caller; preserve the channel integration surface for extension/upstream compatibility. |
| `src-tauri/src/protocol_dot.rs` | `pub async fn send_and_stream_reply_for_studio(` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | Studio is extension-facing; standalone Community has no public caller for this wrapper. |
| `src-tauri/src/providers.rs` | `pub fn plugin_id(&self) -> Option<&str> {` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | Retain the plugin identifier accessor for extension compatibility; no public default caller. |
| `src-tauri/src/session_manager/accounts_proxy.rs` | `pub(crate) async fn add_account_inner_with_relay(` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | No public default caller; preserve existing relay-account construction for extension/upstream compatibility. |
| `src-tauri/src/session_manager/accounts_proxy.rs` | `pub async fn persist_account_cookies_quiet(` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | No public default caller; retain the existing integration API without changing cookie storage. |
| `src-tauri/src/session_manager/accounts_proxy.rs` | `pub async fn mark_muse_video_quota_cooldown(&self, app: &AppHandle, uuid: &str) -> u64 {` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | The public runtime uses the reason-aware variant; retain this extension-facing wrapper. |
| `src-tauri/src/session_manager/accounts_proxy.rs` | `pub observed_cap: Option<u16>,` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | Public callers use the computed availability; retain this detail for optional quota integration. |
| `src-tauri/src/session_manager/accounts_proxy.rs` | `pub remaining_est: Option<usize>,` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | Public callers use the computed availability; retain this detail for optional quota integration. |
| `src-tauri/src/session_manager/mod.rs` | `pub async fn get_account_record(` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | Public default has no caller; preserve the account-record accessor for extension/upstream compatibility. |
| `src-tauri/src/storage.rs` | `pub struct LocalGatewayStatus {` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | No public default constructor; retain the DTO for local gateway extension/upstream compatibility. |
| `src-tauri/src/storage.rs` | `pub struct LocalGatewayPoolTestResult {` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | No public default constructor; retain the DTO for local gateway extension/upstream compatibility. |
| `src-tauri/src/storage.rs` | `pub struct BatchAccountCookieItem {` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | No public default caller; retain the import request shape for extension/upstream compatibility. |
| `src-tauri/src/storage.rs` | `pub struct BatchImportAccountItemResult {` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | No public default constructor; retain the existing import result shape for optional integrations. |
| `src-tauri/src/storage.rs` | `pub struct BatchImportAccountsResult {` | `#[cfg_attr(not(has_local_extensions), allow(dead_code))]` | No public default constructor; retain the aggregate import result shape for optional integrations. |

## C3 — Clippy-specific item allowances

| Location | Item | Attribute | Exact source reason |
|---|---|---|---|
| `src-tauri/src/group_transport.rs` | `pub async fn execute_openai_computer_use_loop<FP, FA>(` | `#[allow(clippy::too_many_arguments)]` | Preserve the shared computer-use backend API, including independent progress and approval callbacks. |
| `src-tauri/src/lib.rs` | `async fn set_desktop_left_pane_width(` | `#[allow(clippy::too_many_arguments)]` | Keep the Tauri pane geometry command’s existing named viewport and inset arguments. |
| `src-tauri/src/lib.rs` | `async fn update_relay_proxy_settings(` | `#[allow(clippy::too_many_arguments)]` | Keep existing Tauri relay settings fields and the manager-webview authorization boundary. |
| `src-tauri/src/lib.rs` | `async fn test_proxy_pool(` | `#[allow(clippy::too_many_arguments)]` | Keep existing named proxy-pool probe inputs and the manager-webview authorization boundary. |
| `src-tauri/src/lib.rs` | `async fn update_app_settings(` | `#[allow(clippy::too_many_arguments)]` | Keep existing Tauri settings fields; an object wrapper would change the frontend invoke contract. |
| `src-tauri/src/lib.rs` | `async fn update_local_mcp_server(` | `#[allow(clippy::too_many_arguments)]` | Keep individual MCP authorization/read/write/rotation fields in the existing Tauri invoke contract. |
| `src-tauri/src/lib.rs` | `async fn update_browser_bridge_config(` | `#[allow(clippy::too_many_arguments)]` | Keep individual bridge settings and token-rotation fields in the existing Tauri invoke contract. |
| `src-tauri/src/lib.rs` | `async fn push_cloud_sync(` | `#[allow(clippy::too_many_arguments)]` | Keep the existing cloud-sync invoke contract, including explicit backup/filter choices and passphrase. |
| `src-tauri/src/lib.rs` | `async fn push_webdav_sync(` | `#[allow(clippy::too_many_arguments)]` | Keep named WebDAV credential, encryption and export-selection fields in the existing command contract. |
| `src-tauri/src/lib.rs` | `async fn pull_webdav_sync(` | `#[allow(clippy::too_many_arguments)]` | Keep named WebDAV credential, encryption and restore-selection fields in the existing command contract. |
| `src-tauri/src/lib.rs` | `async fn save_media_url_to_downloads(` | `#[allow(clippy::too_many_arguments)]` | Keep the existing named attachment/media/account arguments of this Tauri command. |
| `src-tauri/src/lib.rs` | `async fn stage_dropped_attachment_chunk(` | `#[allow(clippy::too_many_arguments)]` | Keep the existing named upload ID, chunk and completion fields for staged attachment IPC. |
| `src-tauri/src/lib.rs` | `async fn update_group_knowledge(` | `#[allow(clippy::too_many_arguments)]` | Keep existing named group knowledge/member-role fields in the frontend invoke contract. |
| `src-tauri/src/platform.rs` | `mod tests {` | `#[allow(clippy::items_after_test_module)]` | Keep this established large platform-test module in place; moving it would create a large upstream merge-only diff. |
| `src-tauri/src/protocol_client.rs` | `pub enum ProtocolOutcome<T> {` | `#[allow(clippy::large_enum_variant)]` | Preserve the shared outcome variant payload types used by protocol adapters and extension matches; boxing changes that Rust API. |
| `src-tauri/src/protocol_dot.rs` | `pub async fn send_and_stream_reply_with_meta(` | `#[allow(clippy::too_many_arguments)]` | Keep the upstream-facing Dot protocol wrapper signature and checkpoint callback contract; internals are grouped. |
| `src-tauri/src/protocol_gemini.rs` | `pub async fn send_and_stream_reply(` | `#[allow(clippy::too_many_arguments)]` | Keep the upstream-facing Gemini protocol adapter signature shared by direct/group execution paths. |
| `src-tauri/src/protocol_muse.rs` | `async fn try_handle_muse_approval(` | `#[allow(clippy::too_many_arguments)]` | Keep approval state, ignored IDs, counters and timeout borrows explicit across await; bundling would expand approval-path lifetime changes. |
| `src-tauri/src/protocol_muse.rs` | `async fn process_muse_event_line(` | `#[allow(clippy::too_many_arguments)]` | Keep independent stream/approval/progress/deadline borrows explicit across await; this is the shared security-sensitive event processor. |
| `src-tauri/src/protocol_muse.rs` | `async fn drain_muse_queued_sub_lines(` | `#[allow(clippy::too_many_arguments)]` | Keep independent stream and approval-state borrows explicit for queued-event replay across await. |
| `src-tauri/src/protocol_muse.rs` | `pub(crate) enum MuseFollowupEvent {` | `#[allow(clippy::large_enum_variant)]` | Preserve the follow-up outcome variant contract consumed by other modules; no measured benefit justifies changing approval payload ownership. |
| `src-tauri/src/protocol_muse.rs` | `pub(crate) enum MuseStudioOutcome {` | `#[allow(clippy::large_enum_variant)]` | Preserve the optional studio extension outcome layout and variant payload API; do not assume private overlay call sites. |
| `src-tauri/src/protocol_xiaodou.rs` | `async fn fetch_xiaodou_upload_auth(` | `#[allow(clippy::result_large_err)]` | Keep the existing ProtocolOutcome error contract and exact authorization propagation; boxing this boundary would require caller API changes. |
| `src-tauri/src/protocol_xiaodou.rs` | `async fn upload_xiaodou_attachments(` | `#[allow(clippy::result_large_err)]` | Keep ProtocolOutcome errors by value to preserve the existing protocol adapter propagation contract; changing shared enum payloads is separate API work. |
| `src-tauri/src/self_hosted_sync.rs` | `pub async fn auth_register_or_login(` | `#[allow(clippy::too_many_arguments)]` | Preserve the existing registration/login API and explicit credential, device and CAPTCHA inputs. |
| `src-tauri/src/self_hosted_sync.rs` | `pub async fn push_single_event(` | `#[allow(clippy::too_many_arguments)]` | Preserve the shared sync event API and explicit encryption, authorization and event identity fields. |
| `src-tauri/src/session_manager/accounts_proxy.rs` | `pub async fn update_relay_proxy_settings(` | `#[allow(clippy::too_many_arguments)]` | Preserve the existing manager API matching named relay configuration fields and upstream integrations. |
| `src-tauri/src/session_manager/accounts_proxy.rs` | `pub(super) async fn write_imported_cookies_to_store(` | `#[allow(clippy::too_many_arguments)]` | Preserve the cross-platform cookie-storage boundary signature and explicit profile/clear-host scope. |
| `src-tauri/src/session_manager/cloud_sync.rs` | `pub async fn account_auth(` | `#[allow(clippy::too_many_arguments)]` | Preserve the manager authorization API corresponding to the named login/registration command inputs. |
| `src-tauri/src/session_manager/direct_chat.rs` | `pub(crate) enum ResolvedBrainTarget {` | `#[allow(clippy::large_enum_variant)]` | Retain the existing owned account/external target variant types shared across direct and desktop execution. |
| `src-tauri/src/session_manager/group_chat.rs` | `pub async fn update_group_workflow(` | `#[allow(clippy::too_many_arguments)]` | Preserve the existing workflow configuration API and caller-selected relay/commander settings. |
| `src-tauri/src/session_manager/group_chat.rs` | `pub(super) async fn update_group_message_approval_state(` | `#[allow(clippy::too_many_arguments)]` | Keep explicit independent status/content/error/approval/persist inputs across numerous group security and execution callers. |
| `src-tauri/src/session_manager/group_chat.rs` | `pub(super) async fn update_group_message_state(` | `#[allow(clippy::too_many_arguments)]` | Keep the existing state-update API used throughout group execution and preserve caller-selected persistence/error semantics. |
| `src-tauri/src/session_manager/group_chat.rs` | `pub(super) async fn build_turn_prompt_for_member(` | `#[allow(clippy::too_many_arguments)]` | Keep the existing cross-module prompt builder API and explicit message/view/turn identifiers for upstream compatibility. |
| `src-tauri/src/session_manager/notes_desktop_tools.rs` | `pub async fn upsert_note(` | `#[allow(clippy::too_many_arguments)]` | Keep the existing note-write manager API corresponding to named application and MCP caller inputs. |
| `src-tauri/src/session_manager/webview_lifecycle.rs` | `pub async fn set_desktop_left_pane_width(` | `#[allow(clippy::too_many_arguments)]` | Preserve manager layout API corresponding to the existing frontend named viewport and inset fields. |
| `src-tauri/src/session_manager/webview_lifecycle.rs` | `enum DesktopSwitchPlan {` | `#[allow(clippy::large_enum_variant)]` | This short-lived local switch plan moves existing snapshots; avoid adding heap allocation and platform-specific ownership changes solely for variant size. |
| `src-tauri/src/singbox_sidecar.rs` | `pub async fn test_chained_proxies_temp_with_diag(` | `#[allow(clippy::too_many_arguments)]` | Preserve existing cross-platform probe API and explicit bypass/IPv6/target/progress inputs; private routines now group network options. |


## Hark — final scoped allowance and safety repair

| Location | Item | Attribute | Exact source reason |
|---|---|---|---|
| `src-tauri/src/protocol_hark.rs` | `pub async fn send_and_poll_reply(` | `#[allow(clippy::too_many_arguments)]` | Preserve the existing public protocol API used by three direct-chat paths; private polling inputs are grouped below without changing caller semantics. |

After Alan's explicit approval, the Hark arithmetic fix uses `s.div_ceil(60)` in the actual HTTP 429 retry hint for remote `Retry-After` parsed as u64. The synthetic `hark_retry_after_hint_rounds_up_without_overflow` checks absent header, 0/1/59 seconds, exact and rounded minutes, the overflow boundary and `u64::MAX`. Ordinary hints remain identical; overflow/panic/wrap is eliminated. [Safety commit 5639860](https://github.com/alan0830/multi-agent-account-manager/commit/5639860f7a381ac5f086a900e23947cbddb27452), [CI #23](https://github.com/alan0830/multi-agent-account-manager/actions/runs/53008887273). Windows validation now also runs the existing and new `protocol_hark::tests` module; all original 18 filters are retained.

The remaining five sites: group two private polling parameter groups in `HarkPollContext` and `HarkPollSelection` with unchanged field values; keep the public entry signature with the single reasoned allowance above; box only the private large approval variant and move the unchanged request back out into `ProtocolOutcome`, covered by `hark_poll_preserves_structured_approval_payload`; use slice `contains` for identical string deduplication. No public protocol API, timeout, filtering or retry behavior changed in this batch. No other Hark allowance added. The final strict gate result is recorded on PR #4 after CI, not inferred from the patch.

## CI evidence through C4

All listed runs verified Node 31/31, Rust 18 filters / 123 executions and fmt. After #12, desktop/server RustSec advisory instances and npm vulnerabilities were all zero, SBOMs generated, and sync-server integration tests 3/3. Candidate packaging/publishing skipped. Released clean/upgrade smoke passed, with initial retry cases in #16 (clean registry read race) and #17 (upgrade cancelled; unavailable initial log) preserved in [draft PR #4](https://github.com/alan0830/multi-agent-account-manager/pull/4), then passed unchanged on retry.

| Batch | Commit | CI run | Unique Clippy sites | Raw compiler messages |
|---|---|---|---:|---:|
| Baseline | [7631fd9](https://github.com/alan0830/multi-agent-account-manager/commit/7631fd9c3f75a2317ffb6210f107c8dd9cc6019c) | [52964277502](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52964277502) | 201 | 394 |
| Dependency A | [254f532](https://github.com/alan0830/multi-agent-account-manager/commit/254f5328f34f672ffe3c258c1e31af1455216d72) | [52965148992](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52965148992) | 201 | 394 |
| Sync SQLite | [3deeb3b](https://github.com/alan0830/multi-agent-account-manager/commit/3deeb3b86ee1e7d6cdae0fe2ee24de8604656923) | [52966551294](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52966551294) | 201 | 394 |
| A1 | [13da935](https://github.com/alan0830/multi-agent-account-manager/commit/13da93539d8612faaf6a2a7ed6c29a60109fca28) | [52968508100](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52968508100) | 166 | 324 |
| A2 | [9303bf6](https://github.com/alan0830/multi-agent-account-manager/commit/9303bf6fb602bc3a5c64d7b2d3932c43f15a91ea) | [52970694252](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52970694252) | 126 | 246 |
| A3 | [cf7a717](https://github.com/alan0830/multi-agent-account-manager/commit/cf7a717f99569bd8ef2046b9763807db6f37e6d3) | [52972835508](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52972835508) | 99 | 192 |
| B | [12a1d4b](https://github.com/alan0830/multi-agent-account-manager/commit/12a1d4bd62fca9652c3b09a9d95e510ba01bbed6) | [52974972986](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52974972986) | 79 | 157 |
| C1 | [de103de](https://github.com/alan0830/multi-agent-account-manager/commit/de103de3df4885b0f6d27a898aa57e207d7f8b07) | [52977340464](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52977340464) | 58 | 115 |
| C2 | [dafa73d](https://github.com/alan0830/multi-agent-account-manager/commit/dafa73d3bf8e4835174661446bbfd8f390cbf33b) | [52985842052](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52985842052) | 49 | 97 |
| C2b | [5710a24](https://github.com/alan0830/multi-agent-account-manager/commit/5710a2414ac78fdf6c4af473f29efc404ad75987) | [52988126936](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52988126936) | 46 | 91 |
| C3 | [bb8eb17](https://github.com/alan0830/multi-agent-account-manager/commit/bb8eb17fad4eb7e4ec6f304d0434e66de46029bf) | [52990371233](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52990371233) | 6 | 12 |
| C4 | [e0e91ce](https://github.com/alan0830/multi-agent-account-manager/commit/e0e91ce46196377a8a7217c6ba6def17648afac4) | [52992612507](https://github.com/alan0830/multi-agent-account-manager/actions/runs/52992612507) | 6 | 12 |

Actual compiler in #21: rustc 1.101.0 (4fe83d837 2026-12-22). Proposal only: pin to that exact tested toolchain and deliberately update it with full CI at regular intervals after Clippy is green. New stable Clippy lints can otherwise unpredictably turn this gate red. No toolchain change applied. Windows 11 VM and real OAuth/Cue callback remain unverified. No release/tag/PR merge or version bump.
