use super::*;
use crate::storage::{load_or_migrate_store, save_store_atomic};
use serde_json::json;

struct FixtureDir(PathBuf);

impl FixtureDir {
  fn new() -> Self {
    let path = std::env::temp_dir().join(format!("maam-p0-alias-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&path).unwrap();
    Self(path)
  }
}

impl Drop for FixtureDir {
  fn drop(&mut self) {
    let _ = std::fs::remove_dir_all(&self.0);
  }
}

fn account(uuid: &str, alias: &str, routing: serde_json::Value) -> AccountRecord {
  let mut fixture = json!({
    "providerId": "muse",
    "uuid": uuid,
    "alias": alias,
    "accountEmail": "fixture@example.invalid",
    "groupName": "測試分組",
    "autoAlias": true,
    "createdAtMs": 10,
    "authState": "authenticated",
    "authUpdatedAtMs": 20,
    "cookieExpiresAtMs": 1900000000000u64,
    "cookieSessionOnly": false,
    "timezone": "Asia/Taipei",
    "quotaText": "fixture",
    "quotaPercent": 42,
    "videoQuotaCooldownKind": "region",
    "videoQuotaCooldownUntilMs": 1900000000000u64,
    "videoQuotaStreak": 3,
  });
  fixture
    .as_object_mut()
    .unwrap()
    .extend(routing.as_object().unwrap().clone());
  serde_json::from_value(fixture).unwrap()
}

#[tokio::test]
async fn p0_alias_only_preserves_settings_and_group_membership_after_reload() {
  let dir = FixtureDir::new();
  let legacy_path = dir.0.join("accounts.json");
  let mut initial = AccountsStoreFile::default();
  initial.settings.telemetry_enabled = false;
  initial.accounts = vec![
    account(
      "00000000-0000-4000-8000-000000000111",
      "Direct",
      json!({
        "proxyUrl": "socks5://127.0.0.1:22001",
        "proxySkipSystemProxy": true,
        "proxySessionNonce": "fictional-direct-nonce",
      }),
    ),
    account(
      "00000000-0000-4000-8000-000000000112",
      "Relay",
      json!({
        "proxyUrl": "socks5://127.0.0.1:22002",
        "proxyViaRelay": true,
        "proxyRelayUrl": "socks5://127.0.0.1:22003",
      }),
    ),
    account(
      "00000000-0000-4000-8000-000000000113",
      "Pool",
      json!({
        "proxyPoolId": "00000000-0000-4000-8000-000000000114",
        "proxyPoolNodeId": "fixture-pool-node",
      }),
    ),
  ];
  initial.proxy_pools.push(
    serde_json::from_value(json!({
      "id": "00000000-0000-4000-8000-000000000114",
      "name": "Test pool",
      "proxies": ["socks5://127.0.0.1:22004"],
      "timezone": "Asia/Taipei",
    }))
    .unwrap(),
  );
  let members: Vec<AccountKey> = initial
    .accounts
    .iter()
    .map(|a| AccountKey {
      provider_id: a.provider_id.clone(),
      uuid: a.uuid.clone(),
    })
    .collect();
  initial.group_chats.push(
    serde_json::from_value(json!({
      "id": "00000000-0000-4000-8000-000000000115",
      "name": "測試群組",
      "members": members,
    }))
    .unwrap(),
  );
  save_store_atomic(&legacy_path, &initial).unwrap();
  let mgr = SessionManager::new(dir.0.clone());
  let mut locked = mgr.inner.lock().await;
  assert!(locked.storage.error().is_none());
  // A stored proxy URL, relay URL and pool are mutually exclusive modes.
  assert_eq!(locked.store.accounts, initial.accounts);
  let groups_before = locked.store.group_chats.clone();
  let pools_before = locked.store.proxy_pools.clone();
  let mut expected = locked.store.accounts.clone();

  for index in 0..expected.len() {
    let new_name = format!("測試 <&> ' 名稱🙂 {index}");
    assert!(SessionManager::persist_alias_only_locked(&mut locked, index, &new_name).unwrap());
    expected[index].alias = new_name;
    expected[index].auto_alias = false;
    assert_eq!(
      locked.store.accounts, expected,
      "renaming must not mutate unrelated fields or accounts"
    );
  }
  assert_eq!(locked.store.group_chats, groups_before);
  assert_eq!(locked.store.proxy_pools, pools_before);

  // Feed the actual provider metadata-handler a fictional refreshed identity;
  // the manually entered display name must not be replaced by an auto alias.
  let first = &expected[0];
  let key = AccountKey {
    provider_id: first.provider_id.clone(),
    uuid: first.uuid.clone(),
  };
  SessionManager::apply_detected_metadata_locked(
    &mut locked,
    &key,
    0,
    Some("changed@example.invalid".to_string()),
    Some("auto-display".to_string()),
    None,
    None,
    None,
    None,
  );
  expected[0].account_email = Some("changed@example.invalid".to_string());
  assert_eq!(locked.store.accounts, expected);

  // A manual alias may itself equal the old email. The display name must
  // still be preserved, while the separately tracked identity may update.
  let old_email = expected[1].account_email.clone().unwrap();
  assert!(SessionManager::persist_alias_only_locked(&mut locked, 1, &old_email).unwrap());
  expected[1].alias = old_email;
  let key = AccountKey {
    provider_id: expected[1].provider_id.clone(),
    uuid: expected[1].uuid.clone(),
  };
  SessionManager::apply_detected_metadata_locked(
    &mut locked,
    &key,
    0,
    Some("another@example.invalid".to_string()),
    None,
    None,
    None,
    None,
    None,
  );
  expected[1].account_email = Some("another@example.invalid".to_string());
  assert_eq!(locked.store.accounts, expected);
  let expected_store = locked.store.clone();
  drop(locked);
  drop(mgr);

  let reloaded = load_or_migrate_store(&legacy_path);
  assert!(
    reloaded.startup_notice.is_none(),
    "reopening test fixture must succeed"
  );
  assert!(reloaded.storage.error().is_none());
  assert_eq!(reloaded.store, expected_store);
}

#[tokio::test]
async fn p0_alias_invalid_unchanged_and_utf16_limit_do_not_mutate_store() {
  let dir = FixtureDir::new();
  let legacy_path = dir.0.join("accounts.json");
  let mut initial = AccountsStoreFile::default();
  initial.settings.telemetry_enabled = false;
  initial.accounts.push(account(
    "00000000-0000-4000-8000-000000000116",
    "Original",
    json!({
      "proxyUrl": "socks5://127.0.0.1:22005",
    }),
  ));
  save_store_atomic(&legacy_path, &initial).unwrap();
  let mgr = SessionManager::new(dir.0.clone());
  let mut locked = mgr.inner.lock().await;
  let before = locked.store.clone();
  assert!(SessionManager::persist_alias_only_locked(&mut locked, 0, " \t ").is_err());
  assert!(SessionManager::persist_alias_only_locked(&mut locked, 0, &"a".repeat(61)).is_err());
  assert!(SessionManager::persist_alias_only_locked(&mut locked, 0, &"🙂".repeat(31)).is_err());
  assert!(!SessionManager::persist_alias_only_locked(&mut locked, 0, " Original ").unwrap());
  assert_eq!(locked.store, before);
  assert!(locked.store.accounts[0].auto_alias);
  let valid = "🙂".repeat(30);
  assert!(SessionManager::persist_alias_only_locked(&mut locked, 0, &valid).unwrap());
  let mut expected = before;
  expected.accounts[0].alias = valid;
  expected.accounts[0].auto_alias = false;
  assert_eq!(locked.store, expected);
  drop(locked);
  drop(mgr);
  assert_eq!(load_or_migrate_store(&legacy_path).store, expected);
}

#[test]
fn local_risky_automation_defaults_off() {
  let settings = AppSettings::default();
  assert!(!settings.auto_approve);
  assert!(!settings.muse_video_auto_switch_enabled);
}

#[tokio::test]
async fn p0_prompt_templates_remain_content_across_ui_locales() {
  let dir = FixtureDir::new();
  let legacy_path = dir.0.join("accounts.json");
  let mut initial = AccountsStoreFile::default();
  initial.settings.telemetry_enabled = false;
  // The stock /tr template explicitly asks for Simplified Chinese; language
  // changes must not silently change this instruction to the model.
  assert!(initial
    .prompt_templates
    .iter()
    .any(|t| { t.id == "builtin-tr" && t.content.contains("简体中文") }));
  initial.prompt_templates.push(
    serde_json::from_value(json!({
      "id": "fixture-001",
      "shortcut": "fixture",
      "title": "測試標題",
      "content": "請保留原文 English 🙂"
    }))
    .unwrap(),
  );
  let templates = initial.prompt_templates.clone();
  save_store_atomic(&legacy_path, &initial).unwrap();
  let mgr = SessionManager::new(dir.0.clone());
  for (english, traditional) in [(false, true), (false, false), (true, false)] {
    mgr.set_ui_language(english, traditional);
    assert_eq!(mgr.get_snapshot().await.prompt_templates, templates);
  }
  drop(mgr);
  assert_eq!(
    load_or_migrate_store(&legacy_path).store.prompt_templates,
    templates
  );
}

#[test]
fn p0_configured_proxy_failure_is_not_direct_route() {
  let mut store = AccountsStoreFile::default();
  let direct = account("00000000-0000-4000-8000-000000000121", "Direct", json!({}));
  assert!(
    SessionManager::resolve_account_effective_proxy(&store, &direct)
      .unwrap()
      .is_none()
  );
  assert_eq!(
    SessionManager::resolve_account_webview_proxy_raw(&store, &direct).unwrap(),
    ""
  );

  let invalid = account(
    "00000000-0000-4000-8000-000000000122",
    "Invalid",
    json!({"proxyUrl": "invalid proxy value"}),
  );
  assert!(SessionManager::resolve_account_effective_proxy(&store, &invalid).is_err());
  assert!(SessionManager::resolve_account_webview_proxy_raw(&store, &invalid).is_err());

  let missing_pool = account(
    "00000000-0000-4000-8000-000000000123",
    "Pool",
    json!({"proxyPoolId": "fixture-missing-pool", "proxyUrl": "socks5://127.0.0.1:22001"}),
  );
  assert!(SessionManager::resolve_account_effective_proxy(&store, &missing_pool).is_err());

  let relay = account(
    "00000000-0000-4000-8000-000000000124",
    "Relay",
    json!({"proxyViaRelay": true, "proxyUrl": "socks5://127.0.0.1:22002"}),
  );
  store.settings.relay_proxy.enabled = false;
  assert!(SessionManager::resolve_account_effective_proxy(&store, &relay).is_err());

  let mut key = AccountKey {
    provider_id: direct.provider_id.clone(),
    uuid: direct.uuid.clone(),
  };
  store.accounts = vec![direct, invalid.clone(), missing_pool, relay];
  assert!(SessionManager::resolve_account_proxy_for_key(&store, &key)
    .unwrap()
    .is_none());
  key.uuid = invalid.uuid;
  assert!(SessionManager::resolve_account_proxy_for_key(&store, &key).is_err());
  key.uuid = "00000000-0000-4000-8000-000000000125".to_string();
  assert!(SessionManager::resolve_account_proxy_for_key(&store, &key).is_err());
}
