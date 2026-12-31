use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::AppHandle;
#[cfg(desktop)]
use tauri::Emitter;
use url::Url;

// The fork owns its release channel. Never accept an upstream or Pro manifest.
const RELEASE_REPOSITORY: &str = "alan0830/multi-agent-account-manager";
const LATEST_COMMUNITY_MANIFEST_URL: &str =
  "https://github.com/alan0830/multi-agent-account-manager/releases/latest/download/latest-community.json";
const GITHUB_RELEASES_LIST_API_URL: &str =
  "https://api.github.com/repos/alan0830/multi-agent-account-manager/releases?per_page=20";
const RELEASES_PAGE_URL: &str = "https://github.com/alan0830/multi-agent-account-manager/releases";
const WINDOWS_ASSET: &str = "maam-taiwan-community-windows-x64-setup.exe";
const RAW_SERVER_URL: &str = match option_env!("DIEHAO_SERVER_URL") {
  Some(v) => v,
  None => "",
};

pub fn current_edition() -> &'static str {
  "community"
}

fn is_allowed_http_loopback(url: &Url) -> bool {
  url.scheme() == "http"
    && url
      .host_str()
      .is_some_and(|h| h.eq_ignore_ascii_case("127.0.0.1") || h.eq_ignore_ascii_case("localhost"))
}

fn server_thanks_url() -> Option<String> {
  let clean = RAW_SERVER_URL.trim().trim_end_matches('/');
  let parsed = Url::parse(clean).ok()?;
  if parsed.scheme() == "https" || is_allowed_http_loopback(&parsed) {
    Some(format!("{clean}/v1/thanks/latest"))
  } else {
    None
  }
}

static UPDATE_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

struct UpdateLockGuard;

impl UpdateLockGuard {
  fn try_acquire() -> Result<Self, String> {
    if UPDATE_IN_FLIGHT
      .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
      .is_err()
    {
      return Err("已有更新任务正在进行中".to_string());
    }
    Ok(Self)
  }
}

impl Drop for UpdateLockGuard {
  fn drop(&mut self) {
    UPDATE_IN_FLIGHT.store(false, Ordering::SeqCst);
  }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
  pub edition: String,
  pub current_version: String,
  pub latest_version: String,
  pub has_update: bool,
  pub release_notes: String,
  pub pub_date: Option<String>,
  pub download_url: Option<String>,
  pub sha256: Option<String>,
  pub filename: Option<String>,
  pub size: Option<u64>,
  pub release_page_url: String,
  pub min_supported_version: Option<String>,
  pub min_version_enforce_at_ms: Option<i64>,
  pub min_version_notice: Option<String>,
  pub force_update_required: bool,
  pub grace_update_required: bool,
  pub hot_update_available: bool,
  pub hot_update_version: Option<String>,
  pub hot_update_notes: Option<String>,
  pub hot_update_changed_files: usize,
  pub hot_update_total_files: usize,
  pub hot_update_changed_bytes: u64,
  pub active_hot_version: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallUpdateRequest {
  pub version: String,
  pub download_url: String,
  pub sha256: Option<String>,
  pub filename: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallUpdateOutcome {
  pub status: String,
  pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
  pub stage: String,
  pub downloaded: u64,
  pub total: Option<u64>,
  pub percent: Option<u8>,
  pub message: String,
}

#[derive(Debug, Deserialize)]
struct LatestManifest {
  version: String,
  #[serde(default)]
  edition: Option<String>,
  #[serde(default)]
  notes: String,
  #[serde(default)]
  pub_date: Option<String>,
  #[serde(default)]
  platforms: HashMap<String, LatestPlatformAsset>,
}

#[derive(Debug, Deserialize)]
struct LatestPlatformAsset {
  url: String,
  #[serde(default)]
  sha256: Option<String>,
  #[serde(default)]
  filename: Option<String>,
  #[serde(default)]
  size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
  tag_name: String,
  #[serde(default)]
  draft: bool,
  #[serde(default)]
  prerelease: bool,
  #[serde(default)]
  body: Option<String>,
  #[serde(default)]
  published_at: Option<String>,
  #[serde(default)]
  assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
  name: String,
  browser_download_url: String,
  size: u64,
  #[serde(default)]
  digest: Option<String>,
}

fn version_numbers(version: &str) -> Option<[u64; 3]> {
  let parts: Vec<_> = version.split('.').collect();
  if parts.len() != 3 {
    return None;
  }
  let mut numbers = [0; 3];
  for (index, part) in parts.into_iter().enumerate() {
    if part.is_empty()
      || (part.len() > 1 && part.starts_with('0'))
      || !part.bytes().all(|byte| byte.is_ascii_digit())
    {
      return None;
    }
    numbers[index] = part.parse().ok()?;
    if numbers[index] > 65535 {
      return None;
    }
  }
  Some(numbers)
}

fn is_newer_version(current: &str, latest: &str) -> bool {
  match (version_numbers(current), version_numbers(latest)) {
    (Some(current), Some(latest)) => latest > current,
    _ => false,
  }
}

fn release_tag_version(tag: &str) -> Option<&str> {
  let version = tag.strip_prefix('v')?.strip_suffix("-community")?;
  version_numbers(version)?;
  Some(version)
}

fn release_tag(version: &str) -> String {
  format!("v{version}-community")
}

fn release_page(version: &str) -> String {
  format!("{RELEASES_PAGE_URL}/tag/{}", release_tag(version))
}

fn asset_filename(platform: &str) -> Option<&'static str> {
  // This fork publishes only Windows x64 for now.
  (platform == "windows").then_some(WINDOWS_ASSET)
}

fn current_update_platform() -> &'static str {
  if cfg!(all(windows, target_arch = "x86_64")) {
    "windows"
  } else {
    "unsupported"
  }
}

fn validate_download_url(raw: &str, version: &str, platform: &str) -> Result<Url, String> {
  version_numbers(version).ok_or_else(|| "更新版本格式無效".to_string())?;
  let filename =
    asset_filename(platform).ok_or_else(|| "目前沒有此平台的獨立社群版更新".to_string())?;
  let expected = format!(
    "https://github.com/{RELEASE_REPOSITORY}/releases/download/{}/{filename}",
    release_tag(version)
  );
  let parsed = Url::parse(raw.trim()).map_err(|_| "更新套件下載網址無效".to_string())?;
  if parsed.as_str() != expected || raw.trim() != expected {
    return Err("已拒絕非本專案、版本或社群版檔名的更新網址".to_string());
  }
  Ok(parsed)
}

fn is_github_update_response_url(url: &Url) -> bool {
  if url.scheme() != "https"
    || !url.username().is_empty()
    || url.password().is_some()
    || url.port_or_known_default() != Some(443)
  {
    return false;
  }
  match url.host_str() {
    Some("github.com") => url
      .path()
      .starts_with("/alan0830/multi-agent-account-manager/releases/"),
    Some("api.github.com") => url.path() == "/repos/alan0830/multi-agent-account-manager/releases",
    // GitHub redirects release downloads to signed, opaque CDN object URLs.
    Some(
      "release-assets.githubusercontent.com"
      | "objects.githubusercontent.com"
      | "github-releases.githubusercontent.com",
    ) => true,
    _ => false,
  }
}

fn select_github_asset<'a>(
  assets: &'a [GithubAsset],
  platform: &str,
  version: &str,
) -> Option<&'a GithubAsset> {
  let expected = asset_filename(platform)?;
  assets.iter().find(|asset| {
    asset.name == expected
      && validate_download_url(&asset.browser_download_url, version, platform).is_ok()
      && extract_sha256_digest(asset.digest.as_deref()).is_some()
  })
}

fn extract_sha256_digest(raw: Option<&str>) -> Option<String> {
  let clean = raw?.trim();
  if clean.is_empty() {
    return None;
  }
  let hex = clean
    .strip_prefix("sha256:")
    .or_else(|| clean.strip_prefix("SHA256:"))
    .unwrap_or(clean)
    .trim();
  if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
    Some(hex.to_ascii_lowercase())
  } else {
    None
  }
}

fn build_http_client(user_agent: &str, timeout_secs: u64) -> Result<reqwest::Client, String> {
  crate::platform::new_reqwest_client_builder()
    .user_agent(user_agent)
    .connect_timeout(std::time::Duration::from_secs(15))
    .timeout(std::time::Duration::from_secs(timeout_secs))
    .redirect(reqwest::redirect::Policy::limited(10))
    .build()
    .map_err(|e| format!("创建网络客户端失败: {e}"))
}

fn build_update_http_client(
  user_agent: &str,
  timeout_secs: u64,
) -> Result<reqwest::Client, String> {
  crate::platform::new_reqwest_client_builder()
    .user_agent(user_agent)
    .connect_timeout(std::time::Duration::from_secs(15))
    .timeout(std::time::Duration::from_secs(timeout_secs))
    .redirect(reqwest::redirect::Policy::custom(|attempt| {
      if attempt.previous().len() >= 10 {
        attempt.error("too many update redirects")
      } else if is_github_update_response_url(attempt.url()) {
        attempt.follow()
      } else {
        attempt.error("update redirect outside GitHub HTTPS")
      }
    }))
    .build()
    .map_err(|err| format!("建立更新網路用戶端失敗：{err}"))
}

async fn fetch_text_with_status(
  app: &AppHandle,
  url: &str,
  user_agent: &str,
  accept: Option<&str>,
) -> Result<(u16, String), String> {
  #[cfg(desktop)]
  {
    let _ = app;
    let client = build_update_http_client(user_agent, 25)?;
    let mut req = client.get(url);
    if let Some(acc) = accept {
      req = req.header("Accept", acc);
    }
    let resp = req
      .send()
      .await
      .map_err(|e| format!("检查更新网络请求失败: {e}"))?;
    if !is_github_update_response_url(resp.url()) {
      return Err("已拒絕更新資訊的非 GitHub HTTPS 回應".to_string());
    }
    let status = resp.status().as_u16();
    let body = resp
      .text()
      .await
      .map_err(|e| format!("读取更新响应内容失败: {e}"))?;
    Ok((status, body))
  }

  #[cfg(mobile)]
  {
    let res = crate::platform::mobile::fetch_text(app, url, user_agent, accept).await?;
    Ok((res.status, res.body))
  }
}

fn no_update(current_version: &str, note: &str) -> UpdateCheckResult {
  UpdateCheckResult {
    edition: current_edition().to_string(),
    current_version: current_version.to_string(),
    latest_version: current_version.to_string(),
    has_update: false,
    release_notes: note.to_string(),
    pub_date: None,
    download_url: None,
    sha256: None,
    filename: None,
    size: None,
    release_page_url: RELEASES_PAGE_URL.to_string(),
    min_supported_version: None,
    min_version_enforce_at_ms: None,
    min_version_notice: None,
    force_update_required: false,
    grace_update_required: false,
    hot_update_available: false,
    hot_update_version: None,
    hot_update_notes: None,
    hot_update_changed_files: 0,
    hot_update_total_files: 0,
    hot_update_changed_bytes: 0,
    active_hot_version: None,
  }
}

fn manifest_to_update_result(
  current_version: &str,
  platform: &str,
  manifest: LatestManifest,
) -> Option<UpdateCheckResult> {
  if manifest.edition.as_deref() != Some(current_edition()) {
    return None;
  }
  version_numbers(&manifest.version)?;
  let asset = manifest.platforms.get(platform)?;
  let filename = asset_filename(platform)?;
  if asset.filename.as_deref() != Some(filename) {
    return None;
  }
  validate_download_url(&asset.url, &manifest.version, platform).ok()?;
  let digest = extract_sha256_digest(asset.sha256.as_deref())?;
  let mut res = no_update(current_version, &manifest.notes);
  res.has_update = is_newer_version(current_version, &manifest.version);
  res.release_page_url = release_page(&manifest.version);
  res.latest_version = manifest.version;
  res.pub_date = manifest.pub_date;
  if res.has_update {
    res.download_url = Some(asset.url.clone());
    res.filename = Some(filename.to_string());
    res.sha256 = Some(digest);
    res.size = asset.size;
  }
  Some(res)
}

fn parse_manifest_update(
  current_version: &str,
  platform: &str,
  body: &str,
) -> Result<UpdateCheckResult, String> {
  let manifest = serde_json::from_str::<LatestManifest>(body)
    .map_err(|_| "更新清單格式無效，已拒絕使用此更新".to_string())?;
  manifest_to_update_result(current_version, platform, manifest)
    .ok_or_else(|| "更新清單不符合本專案的版本、來源、檔名或 SHA-256 要求，已拒絕使用".to_string())
}

fn releases_to_update_result(
  current_version: &str,
  platform: &str,
  releases: Vec<GithubRelease>,
) -> Option<UpdateCheckResult> {
  let release = releases
    .iter()
    .filter(|release| !release.draft && !release.prerelease)
    .filter_map(|release| {
      let version = release_tag_version(&release.tag_name)?;
      let numbers = version_numbers(version)?;
      let asset = select_github_asset(&release.assets, platform, version)?;
      Some((release, version, numbers, asset))
    })
    .max_by_key(|(_, _, numbers, _)| *numbers)?;
  let (release, version, _, asset) = release;
  let mut res = no_update(current_version, release.body.as_deref().unwrap_or_default());
  res.latest_version = version.to_string();
  res.release_page_url = release_page(version);
  res.pub_date = release.published_at.clone();
  res.has_update = is_newer_version(current_version, version);
  if res.has_update {
    res.download_url = Some(asset.browser_download_url.clone());
    res.filename = Some(asset.name.clone());
    res.sha256 = extract_sha256_digest(asset.digest.as_deref());
    res.size = Some(asset.size);
  }
  Some(res)
}

pub async fn check_for_updates(app: &AppHandle) -> Result<UpdateCheckResult, String> {
  let current_version = app.package_info().version.to_string();
  let platform = current_update_platform();
  if asset_filename(platform).is_none() {
    return Ok(no_update(
      &current_version,
      "此獨立社群版目前只發行 Windows x64 安裝程式。",
    ));
  }
  let user_agent = format!("maam-taiwan/{current_version}");

  if let Ok((200..=299, body)) = fetch_text_with_status(
    app,
    LATEST_COMMUNITY_MANIFEST_URL,
    &user_agent,
    Some("application/json"),
  )
  .await
  {
    // A reachable, malformed or untrusted manifest is different from a
    // missing manifest. Reject it visibly instead of silently falling back.
    return parse_manifest_update(&current_version, platform, &body);
  }

  // The manifest may not exist yet, or the latest release may not attach one.
  // Fall back only to this repository, with the same tag/filename/URL/hash checks.
  let (status, body) = fetch_text_with_status(
    app,
    GITHUB_RELEASES_LIST_API_URL,
    &user_agent,
    Some("application/vnd.github+json"),
  )
  .await?;
  if status == 404 {
    return Ok(no_update(
      &current_version,
      "此儲存庫尚未發行獨立社群版 GitHub Release。",
    ));
  }
  if !(200..=299).contains(&status) {
    return Err(format!("檢查更新失敗（GitHub API HTTP {status}）"));
  }
  let releases = serde_json::from_str::<Vec<GithubRelease>>(&body)
    .map_err(|err| format!("解析更新資訊失敗：{err}"))?;
  Ok(
    releases_to_update_result(&current_version, platform, releases).unwrap_or_else(|| {
      no_update(
        &current_version,
        "尚未發行符合版本、檔名及 SHA-256 校驗要求的 Windows 社群版。",
      )
    }),
  )
}

#[cfg(desktop)]
fn emit_progress(
  app: &AppHandle,
  stage: &str,
  downloaded: u64,
  total: Option<u64>,
  percent: Option<u8>,
  message: &str,
) {
  let _ = app.emit(
    "update-progress",
    UpdateProgressEvent {
      stage: stage.to_string(),
      downloaded,
      total,
      percent,
      message: message.to_string(),
    },
  );
}

/// A download is never installable until its SHA-256 matches the
/// expected digest and the complete file has been promoted. Drop happens
/// after the open file handle is closed, including error paths on Windows.
#[cfg(desktop)]
struct PendingUpdateFile {
  path: std::path::PathBuf,
}

#[cfg(desktop)]
impl PendingUpdateFile {
  fn new(path: std::path::PathBuf) -> Result<Self, String> {
    match std::fs::remove_file(&path) {
      Ok(()) => {}
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
      Err(error) => {
        return Err(format!(
          "清理暫存更新檔失敗，請關閉占用檔案的程式後重試：{error}"
        ))
      }
    }
    Ok(Self { path })
  }

  fn promote(&self, destination: &std::path::Path, expected_sha256: &str) -> Result<(), String> {
    // Re-read the completed on-disk file after flushing and closing it.
    // This catches partial/truncated bytes and does not trust download length.
    let actual = compute_file_sha256_hex(&self.path)
      .map_err(|error| format!("讀取更新檔校驗失敗：{error}"))?;
    if actual != expected_sha256 {
      return Err("更新包 SHA-256 校验失败，请重试".to_string());
    }
    // Replace only after validation. In particular, do not delete a cached
    // installer outright if the destination is occupied and rename fails.
    std::fs::rename(&self.path, destination)
      .map_err(|error| format!("儲存更新檔失敗，請關閉占用檔案的程式後重試：{error}"))
  }
}

#[cfg(desktop)]
impl Drop for PendingUpdateFile {
  fn drop(&mut self) {
    // If the process is killed, the next attempt's new() clears stale files.
    let _ = std::fs::remove_file(&self.path);
  }
}

#[cfg(desktop)]
async fn download_to_updates_cache(
  app: &AppHandle,
  url: &str,
  expected_sha256: &str,
  filename: &str,
  user_agent: &str,
) -> Result<(std::path::PathBuf, u64), String> {
  use std::io::Write;
  use tauri::Manager;

  let cache_root = app
    .path()
    .app_cache_dir()
    .map_err(|e| format!("获取缓存目录失败: {e}"))?;
  let updates_dir = cache_root.join("updates");
  std::fs::create_dir_all(&updates_dir).map_err(|e| format!("创建更新目录失败: {e}"))?;

  let dest_path = updates_dir.join(filename);
  let expected_hex = extract_sha256_digest(Some(expected_sha256))
    .ok_or_else(|| "缺少有效的 SHA-256，已拒絕安裝更新".to_string())?;
  let pending = PendingUpdateFile::new(updates_dir.join(format!("{filename}.part")))?;

  if dest_path.is_file() {
    if let Ok(actual) = compute_file_sha256_hex(&dest_path) {
      if actual == expected_hex {
        let len = std::fs::metadata(&dest_path).map(|m| m.len()).unwrap_or(0);
        return Ok((dest_path, len));
      }
    }
  }

  emit_progress(
    app,
    "downloading",
    0,
    None,
    Some(0),
    "正在连接下载服务器...",
  );

  let client = build_update_http_client(user_agent, 600)?;
  let mut resp = client
    .get(url)
    .send()
    .await
    .map_err(|e| format!("下载更新包失败: {e}"))?;

  if !is_github_update_response_url(resp.url()) {
    return Err("已拒絕更新套件的非 GitHub HTTPS 回應".to_string());
  }
  if !resp.status().is_success() {
    return Err(format!("下载更新包失败（HTTP {}）", resp.status().as_u16()));
  }

  let total = resp.content_length().filter(|&n| n > 0);
  let mut file = std::fs::OpenOptions::new()
    .write(true)
    .create_new(true)
    .open(&pending.path)
    .map_err(|e| format!("创建临时更新文件失败: {e}"))?;
  let mut downloaded: u64 = 0;
  let mut last_emit = std::time::Instant::now();
  let mut last_percent: Option<u8> = None;

  while let Some(chunk) = resp
    .chunk()
    .await
    .map_err(|e| format!("读取下载数据失败: {e}"))?
  {
    file
      .write_all(&chunk)
      .map_err(|e| format!("写入临时更新文件失败: {e}"))?;
    downloaded = downloaded.saturating_add(chunk.len() as u64);

    let pct = total.map(|t| ((downloaded.saturating_mul(100)) / t).min(100) as u8);
    if last_emit.elapsed() >= std::time::Duration::from_millis(150)
      || (pct.is_some() && pct != last_percent)
    {
      last_emit = std::time::Instant::now();
      last_percent = pct;
      emit_progress(
        app,
        "downloading",
        downloaded,
        total,
        pct,
        "正在下载更新包...",
      );
    }
  }

  file.flush().map_err(|e| format!("刷新缓存失败: {e}"))?;
  drop(file);

  emit_progress(
    app,
    "verifying",
    downloaded,
    total.or(Some(downloaded)),
    Some(100),
    "正在校验更新包完整性...",
  );

  pending.promote(&dest_path, &expected_hex)?;

  if let Ok(entries) = std::fs::read_dir(&updates_dir) {
    for entry in entries.flatten() {
      let p = entry.path();
      if p != dest_path {
        if p.is_dir() {
          let _ = std::fs::remove_dir_all(&p);
        } else {
          let _ = std::fs::remove_file(&p);
        }
      }
    }
  }

  Ok((dest_path, downloaded))
}

#[cfg(desktop)]
fn compute_file_sha256_hex(path: &std::path::Path) -> Result<String, std::io::Error> {
  use sha2::{Digest, Sha256};
  use std::io::Read;

  let mut file = std::fs::File::open(path)?;
  let mut hasher = Sha256::new();
  let mut buf = [0u8; 16 * 1024];
  loop {
    let n = file.read(&mut buf)?;
    if n == 0 {
      break;
    }
    hasher.update(&buf[..n]);
  }
  Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(target_os = "macos")]
fn find_current_app_bundle() -> Option<std::path::PathBuf> {
  let exe = std::env::current_exe().ok()?;
  let mut cur = exe.as_path();
  while let Some(parent) = cur.parent() {
    if parent
      .extension()
      .and_then(|s| s.to_str())
      .map(|ext| ext.eq_ignore_ascii_case("app"))
      .unwrap_or(false)
    {
      return Some(parent.to_path_buf());
    }
    cur = parent;
  }
  None
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn has_write_permission(dir: &std::path::Path) -> bool {
  let probe = dir.join(format!(".maam-write-probe-{}", std::process::id()));
  match std::fs::OpenOptions::new()
    .write(true)
    .create_new(true)
    .open(&probe)
  {
    Ok(_) => {
      let _ = std::fs::remove_file(&probe);
      true
    }
    Err(_) => false,
  }
}

#[cfg(target_os = "macos")]
async fn install_macos_update(
  app: &AppHandle,
  dest_path: &std::path::Path,
  downloaded: u64,
) -> Result<InstallUpdateOutcome, String> {
  let lower_name = dest_path
    .file_name()
    .and_then(|n| n.to_str())
    .unwrap_or("")
    .to_ascii_lowercase();

  if lower_name.ends_with(".dmg") {
    open::that_detached(dest_path).map_err(|e| format!("打开 DMG 安装包失败: {e}"))?;
    let msg = "已打开 DMG 镜像，请将应用拖入 Applications 完成覆盖安装";
    emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
    return Ok(InstallUpdateOutcome {
      status: "installer_launched".to_string(),
      message: msg.to_string(),
    });
  }

  emit_progress(
    app,
    "installing",
    downloaded,
    Some(downloaded),
    Some(100),
    "正在解压新版本应用...",
  );

  let parent_dir = dest_path
    .parent()
    .ok_or_else(|| "更新包路径异常".to_string())?
    .to_path_buf();
  let extract_dir = parent_dir.join(format!(
    "extract-{}",
    std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .map(|d| d.as_secs())
      .unwrap_or(0)
  ));
  let archive_path = dest_path.to_path_buf();
  let extract_dir_for_task = extract_dir.clone();

  let extracted_app = tokio::task::spawn_blocking(move || -> Result<std::path::PathBuf, String> {
    if extract_dir_for_task.exists() {
      let _ = std::fs::remove_dir_all(&extract_dir_for_task);
    }
    std::fs::create_dir_all(&extract_dir_for_task).map_err(|e| format!("创建解压目录失败: {e}"))?;

    let status = std::process::Command::new("/usr/bin/tar")
      .arg("-xzf")
      .arg(&archive_path)
      .arg("-C")
      .arg(&extract_dir_for_task)
      .status()
      .map_err(|e| format!("调用 tar 解压失败: {e}"))?;

    if !status.success() {
      return Err("解压更新压缩包失败".to_string());
    }

    let mut found_app = None;
    for entry in std::fs::read_dir(&extract_dir_for_task)
      .map_err(|e| format!("扫描解压目录失败: {e}"))?
      .flatten()
    {
      let p = entry.path();
      if p.is_dir()
        && p
          .extension()
          .and_then(|s| s.to_str())
          .map(|ext| ext.eq_ignore_ascii_case("app"))
          .unwrap_or(false)
      {
        found_app = Some(p);
        break;
      }
    }

    let app_bundle = found_app.ok_or_else(|| "更新包中未找到 .app 应用目录".to_string())?;
    let _ = std::process::Command::new("/usr/bin/xattr")
      .args(["-dr", "com.apple.quarantine"])
      .arg(&app_bundle)
      .status();
    Ok(app_bundle)
  })
  .await
  .map_err(|e| format!("解压任务中断: {e}"))??;

  let Some(current_app) = find_current_app_bundle() else {
    open::that_detached(&extract_dir).map_err(|e| format!("打开新版本目录失败: {e}"))?;
    let msg = "当前处于开发运行模式，已解压新版本到目录，请手动替换";
    emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
    return Ok(InstallUpdateOutcome {
      status: "installer_launched".to_string(),
      message: msg.to_string(),
    });
  };

  let app_parent = current_app
    .parent()
    .ok_or_else(|| "无法定位当前应用所在目录".to_string())?;
  if !has_write_permission(app_parent) {
    open::that_detached(&extract_dir).map_err(|e| format!("打开新版本目录失败: {e}"))?;
    let msg = "当前应用目录无写入权限，已打开新版本所在目录，请手动拖入替换";
    emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
    return Ok(InstallUpdateOutcome {
      status: "installer_launched".to_string(),
      message: msg.to_string(),
    });
  }

  let swap_script = r#"pid="$1"
src_app="$2"
dst_app="$3"
extract_dir="$4"
i=0
while kill -0 "$pid" 2>/dev/null && [ "$i" -lt 100 ]; do
  sleep 0.1
  i=$((i + 1))
done
backup="${dst_app}.maam-backup.$$"
rm -rf "$backup" 2>/dev/null || true
if [ -e "$dst_app" ]; then
  mv "$dst_app" "$backup" || exit 1
fi
if mv "$src_app" "$dst_app"; then
  rm -rf "$backup" "$extract_dir" 2>/dev/null || true
  /usr/bin/xattr -dr com.apple.quarantine "$dst_app" 2>/dev/null || true
  /usr/bin/open -n "$dst_app"
else
  if [ -e "$backup" ] && [ ! -e "$dst_app" ]; then
    mv "$backup" "$dst_app" 2>/dev/null || true
  fi
  exit 1
fi"#;

  std::process::Command::new("/bin/sh")
    .arg("-c")
    .arg(swap_script)
    .arg("_")
    .arg(std::process::id().to_string())
    .arg(&extracted_app)
    .arg(&current_app)
    .arg(&extract_dir)
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null())
    .spawn()
    .map_err(|e| format!("启动覆盖更新进程失败: {e}"))?;

  let msg = "更新已就绪，正在重启应用...";
  emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);

  let app_clone = app.clone();
  tauri::async_runtime::spawn(async move {
    tokio::time::sleep(std::time::Duration::from_millis(350)).await;
    app_clone.exit(0);
  });

  Ok(InstallUpdateOutcome {
    status: "restarting".to_string(),
    message: msg.to_string(),
  })
}

#[cfg(windows)]
async fn install_windows_update(
  app: &AppHandle,
  dest_path: &std::path::Path,
  downloaded: u64,
) -> Result<InstallUpdateOutcome, String> {
  let lower_name = dest_path
    .file_name()
    .and_then(|n| n.to_str())
    .unwrap_or("")
    .to_ascii_lowercase();
  if !lower_name.ends_with(".exe") {
    return Err("不支持的 Windows 安装包格式".to_string());
  }

  emit_progress(
    app,
    "installing",
    downloaded,
    Some(downloaded),
    Some(100),
    "正在启动安装程序...",
  );

  std::process::Command::new(dest_path)
    .args(["/P", "/UPDATE", "/R"])
    .spawn()
    .map_err(|e| format!("启动安装程序失败: {e}"))?;

  let msg = "已启动安装程序，正在退出并完成替换...";
  emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);

  let app_clone = app.clone();
  tauri::async_runtime::spawn(async move {
    tokio::time::sleep(std::time::Duration::from_millis(350)).await;
    app_clone.exit(0);
  });

  Ok(InstallUpdateOutcome {
    status: "restarting".to_string(),
    message: msg.to_string(),
  })
}

#[cfg(target_os = "linux")]
async fn install_linux_update(
  app: &AppHandle,
  dest_path: &std::path::Path,
  downloaded: u64,
) -> Result<InstallUpdateOutcome, String> {
  use std::os::unix::fs::PermissionsExt;

  let lower_name = dest_path
    .file_name()
    .and_then(|n| n.to_str())
    .unwrap_or("")
    .to_ascii_lowercase();

  if lower_name.ends_with(".appimage") {
    let meta =
      std::fs::metadata(dest_path).map_err(|e| format!("读取 AppImage 元数据失败: {e}"))?;
    let mut perms = meta.permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(dest_path, perms)
      .map_err(|e| format!("设置 AppImage 可执行权限失败: {e}"))?;

    if let Some(current_appimage) = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from) {
      if let Some(parent) = current_appimage.parent() {
        if current_appimage.is_file() && has_write_permission(parent) {
          let swap_script = r#"pid="$1"
src="$2"
dst="$3"
i=0
while kill -0 "$pid" 2>/dev/null && [ "$i" -lt 100 ]; do
  sleep 0.1
  i=$((i + 1))
done
backup="${dst}.maam-backup.$$"
rm -f "$backup" 2>/dev/null || true
if [ -e "$dst" ]; then
  mv "$dst" "$backup" || exit 1
fi
if mv "$src" "$dst"; then
  chmod 755 "$dst" 2>/dev/null || true
  rm -f "$backup" 2>/dev/null || true
  nohup "$dst" >/dev/null 2>&1 &
else
  if [ -e "$backup" ] && [ ! -e "$dst" ]; then
    mv "$backup" "$dst" 2>/dev/null || true
  fi
  exit 1
fi"#;
          std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(swap_script)
            .arg("_")
            .arg(std::process::id().to_string())
            .arg(dest_path)
            .arg(&current_appimage)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("启动 AppImage 覆盖更新进程失败: {e}"))?;

          let msg = "更新已就绪，正在重启应用...";
          emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
          let app_clone = app.clone();
          tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            app_clone.exit(0);
          });
          return Ok(InstallUpdateOutcome {
            status: "restarting".to_string(),
            message: msg.to_string(),
          });
        }
      }
    }

    if let Some(dir) = dest_path.parent() {
      let _ = open::that_detached(dir);
    }
    let msg = "已下载新版 AppImage（已添加可执行权限），请手动替换或双击运行";
    emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
    return Ok(InstallUpdateOutcome {
      status: "installer_launched".to_string(),
      message: msg.to_string(),
    });
  }

  if lower_name.ends_with(".deb") {
    open::that_detached(dest_path).map_err(|e| format!("打开 DEB 安装包失败: {e}"))?;
    let msg = "已下载新版 DEB 安装包，请在系统软件安装器中完成覆盖安装";
    emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
    return Ok(InstallUpdateOutcome {
      status: "installer_launched".to_string(),
      message: msg.to_string(),
    });
  }

  open::that_detached(dest_path).map_err(|e| format!("打开更新文件失败: {e}"))?;
  let msg = "已下载更新包并打开文件";
  emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
  Ok(InstallUpdateOutcome {
    status: "installer_launched".to_string(),
    message: msg.to_string(),
  })
}

pub async fn download_and_install_update(
  app: &AppHandle,
  req: InstallUpdateRequest,
) -> Result<InstallUpdateOutcome, String> {
  let platform = current_update_platform();
  let validated_url = validate_download_url(&req.download_url, &req.version, platform)?;
  let current_version = app.package_info().version.to_string();
  if !is_newer_version(&current_version, &req.version) {
    return Err("已拒絕相同或較舊版本的更新".to_string());
  }
  let expected_sha = extract_sha256_digest(req.sha256.as_deref())
    .ok_or_else(|| "缺少有效的 SHA-256，已拒絕安裝更新".to_string())?;
  let filename = asset_filename(platform)
    .ok_or_else(|| "沒有此平台的獨立社群版更新".to_string())?
    .to_string();
  if req
    .filename
    .as_ref()
    .is_some_and(|value| *value != filename)
  {
    return Err("更新套件檔名不符".to_string());
  }
  let _guard = UpdateLockGuard::try_acquire()?;
  let user_agent = format!("maam-taiwan/{current_version}");

  #[cfg(target_os = "android")]
  {
    let sha = Some(expected_sha);
    let res = crate::platform::mobile::download_and_install_apk(
      app,
      validated_url.as_str(),
      sha.as_deref(),
      &filename,
      &user_agent,
    )
    .await?;
    Ok(InstallUpdateOutcome {
      status: res.status,
      message: res.message,
    })
  }

  #[cfg(target_os = "ios")]
  {
    let _ = (filename, user_agent);
    crate::platform::mobile::open_external_url(app, validated_url.as_str()).await?;
    Ok(InstallUpdateOutcome {
      status: "installer_launched".to_string(),
      message: "已在 Safari 打开新版 IPA 下载地址，下载后请通过自签工具覆盖安装".to_string(),
    })
  }

  #[cfg(desktop)]
  {
    let (dest_path, downloaded) = match download_to_updates_cache(
      app,
      validated_url.as_str(),
      &expected_sha,
      &filename,
      &user_agent,
    )
    .await
    {
      Ok(pair) => pair,
      Err(err) => {
        emit_progress(app, "error", 0, None, None, &err);
        return Err(err);
      }
    };

    #[cfg(target_os = "macos")]
    {
      match install_macos_update(app, &dest_path, downloaded).await {
        Ok(outcome) => Ok(outcome),
        Err(err) => {
          emit_progress(app, "error", downloaded, Some(downloaded), None, &err);
          Err(err)
        }
      }
    }

    #[cfg(windows)]
    {
      match install_windows_update(app, &dest_path, downloaded).await {
        Ok(outcome) => Ok(outcome),
        Err(err) => {
          emit_progress(app, "error", downloaded, Some(downloaded), None, &err);
          Err(err)
        }
      }
    }

    #[cfg(target_os = "linux")]
    {
      match install_linux_update(app, &dest_path, downloaded).await {
        Ok(outcome) => Ok(outcome),
        Err(err) => {
          emit_progress(app, "error", downloaded, Some(downloaded), None, &err);
          Err(err)
        }
      }
    }

    #[cfg(all(not(target_os = "macos"), not(windows), not(target_os = "linux")))]
    {
      open::that_detached(&dest_path).map_err(|e| format!("打开更新文件失败: {e}"))?;
      let msg = "已下载更新包并打开文件";
      emit_progress(app, "ready", downloaded, Some(downloaded), Some(100), msg);
      Ok(InstallUpdateOutcome {
        status: "installer_launched".to_string(),
        message: msg.to_string(),
      })
    }
  }
}

pub async fn open_external_url(app: &AppHandle, raw_url: &str) -> Result<(), String> {
  let parsed = Url::parse(raw_url.trim()).map_err(|_| "无效的链接地址".to_string())?;
  if !matches!(parsed.scheme(), "https" | "http") {
    return Err("仅支持打开 HTTP/HTTPS 链接".to_string());
  }

  #[cfg(desktop)]
  {
    let _ = app;
    crate::platform::open_external_browser(parsed.as_str())
  }

  #[cfg(mobile)]
  {
    crate::platform::mobile::open_external_url(app, parsed.as_str()).await
  }
}

const COMMUNITY_QR_JSON_URL: &str =
  "https://raw.githubusercontent.com/alan0830/multi-agent-account-manager/main/community.json";
const COMMUNITY_DISCUSSIONS_URL: &str =
  "https://github.com/alan0830/multi-agent-account-manager/discussions";
const COMMUNITY_TELEGRAM_URL: &str = "https://t.me/+MvesIGdQFGxiODk9";
const MAX_QR_IMAGE_BYTES: usize = 2 * 1024 * 1024;
static COMMUNITY_QR_CACHE: tokio::sync::OnceCell<
  tokio::sync::Mutex<Option<(std::time::Instant, CommunityQrInfo)>>,
> = tokio::sync::OnceCell::const_new();

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityQrInfo {
  pub title: String,
  pub subtitle: String,
  pub qr_data_url: Option<String>,
  pub wechat_qr_data_url: Option<String>,
  pub qr2_data_url: Option<String>,
  pub wechat_qr2_data_url: Option<String>,
  pub wechat_id: String,
  pub qq_group2: String,
  pub telegram_url: String,
  pub group_tip: String,
  pub github_url: String,
  pub updated_at: Option<String>,
  pub source: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteCommunityConfig {
  title: Option<String>,
  subtitle: Option<String>,
  qr_url: Option<String>,
  wechat_qr_url: Option<String>,
  qr_url2: Option<String>,
  wechat_qr_url2: Option<String>,
  wechat_id: Option<String>,
  qq_group2: Option<String>,
  telegram_url: Option<String>,
  group_tip: Option<String>,
  github_url: Option<String>,
  updated_at: Option<String>,
}

fn fallback_community_qr() -> CommunityQrInfo {
  CommunityQrInfo {
    title: "加入「叠号」AI交流群".to_string(),
    subtitle: "问题反馈 · 许愿新 AI 平台适配 · 交流多账号玩法".to_string(),
    qr_data_url: None,
    wechat_qr_data_url: None,
    qr2_data_url: None,
    wechat_qr2_data_url: None,
    wechat_id: "550964438".to_string(),
    qq_group2: "1138663613".to_string(),
    telegram_url: COMMUNITY_TELEGRAM_URL.to_string(),
    group_tip:
      "1/2群已满：QQ 可加 3群 1138663613，微信可扫码加入 4群 / 添加作者 QQ 550964438 或个人微信。"
        .to_string(),
    github_url: COMMUNITY_DISCUSSIONS_URL.to_string(),
    updated_at: None,
    source: "fallback".to_string(),
  }
}

fn detect_qr_mime(content_type: Option<&str>, bytes: &[u8]) -> Option<&'static str> {
  if let Some(ct) = content_type {
    let lower = ct.to_ascii_lowercase();
    if lower.contains("image/png") {
      return Some("image/png");
    }
    if lower.contains("image/jpeg") || lower.contains("image/jpg") {
      return Some("image/jpeg");
    }
    if lower.contains("image/webp") {
      return Some("image/webp");
    }
    if lower.contains("image/svg+xml") {
      return Some("image/svg+xml");
    }
  }
  if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
    return Some("image/png");
  }
  if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
    return Some("image/jpeg");
  }
  if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
    return Some("image/webp");
  }
  None
}

async fn fetch_qr_image_data_url(
  client: &reqwest::Client,
  raw_url: Option<String>,
) -> Option<String> {
  let qr_url_raw = raw_url
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())?;
  let qr_url = Url::parse(&qr_url_raw).ok()?;
  if qr_url.scheme() != "https" {
    return None;
  }
  let img_resp = client.get(qr_url).send().await.ok()?;
  if !img_resp.status().is_success() {
    return None;
  }
  let ct = img_resp
    .headers()
    .get(reqwest::header::CONTENT_TYPE)
    .and_then(|v| v.to_str().ok())
    .map(|s| s.to_string());
  let bytes = img_resp.bytes().await.ok()?;
  if bytes.is_empty() || bytes.len() > MAX_QR_IMAGE_BYTES {
    return None;
  }
  let mime = detect_qr_mime(ct.as_deref(), &bytes)?;
  use base64::Engine as _;
  let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
  Some(format!("data:{mime};base64,{encoded}"))
}

async fn load_remote_community_qr() -> Result<CommunityQrInfo, String> {
  let config_url = std::env::var("MAAM_COMMUNITY_QR_URL")
    .ok()
    .map(|v| v.trim().to_string())
    .filter(|v| !v.is_empty())
    .unwrap_or_else(|| COMMUNITY_QR_JSON_URL.to_string());
  let parsed = Url::parse(&config_url).map_err(|_| "无效的交流群配置地址".to_string())?;
  if parsed.scheme() != "https" {
    return Err("仅支持 HTTPS 远程配置".to_string());
  }

  let client = build_http_client(
    &format!("multi-agent-account-manager/{}", env!("CARGO_PKG_VERSION")),
    5,
  )?;
  let resp = client
    .get(parsed)
    .send()
    .await
    .map_err(|e| format!("拉取交流群配置失败: {e}"))?;
  if !resp.status().is_success() {
    return Err(format!("拉取交流群配置返回 {}", resp.status()));
  }
  let cfg = resp
    .json::<RemoteCommunityConfig>()
    .await
    .map_err(|e| format!("解析交流群配置失败: {e}"))?;

  let mut info = fallback_community_qr();
  if let Some(v) = cfg
    .title
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
  {
    info.title = v;
  }
  if let Some(v) = cfg
    .subtitle
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
  {
    info.subtitle = v;
  }
  if let Some(v) = cfg
    .wechat_id
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
  {
    info.wechat_id = v;
  }
  if let Some(v) = cfg
    .qq_group2
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
  {
    info.qq_group2 = v;
  }
  if let Some(v) = cfg
    .telegram_url
    .map(|s| s.trim().to_string())
    .filter(|s| Url::parse(s).is_ok_and(|u| u.scheme() == "https"))
  {
    info.telegram_url = v;
  }
  if let Some(v) = cfg
    .group_tip
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
  {
    info.group_tip = v;
  }
  if let Some(v) = cfg
    .github_url
    .map(|s| s.trim().to_string())
    .filter(|s| Url::parse(s).is_ok_and(|u| u.scheme() == "https"))
  {
    info.github_url = v;
  }
  info.updated_at = cfg
    .updated_at
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty());

  let (qr_data_url, wechat_qr_data_url, qr2_data_url, wechat_qr2_data_url) = tokio::join!(
    fetch_qr_image_data_url(&client, cfg.qr_url),
    fetch_qr_image_data_url(&client, cfg.wechat_qr_url),
    fetch_qr_image_data_url(&client, cfg.qr_url2),
    fetch_qr_image_data_url(&client, cfg.wechat_qr_url2)
  );
  info.qr_data_url = qr_data_url;
  info.wechat_qr_data_url = wechat_qr_data_url;
  info.qr2_data_url = qr2_data_url;
  info.wechat_qr2_data_url = wechat_qr2_data_url;
  info.source = "remote".to_string();
  Ok(info)
}

pub async fn fetch_community_qr(force: bool) -> Result<CommunityQrInfo, String> {
  let cache_lock = COMMUNITY_QR_CACHE
    .get_or_init(|| async { tokio::sync::Mutex::new(None) })
    .await;
  if !force {
    let guard = cache_lock.lock().await;
    if let Some((fetched_at, ref cached)) = *guard {
      if fetched_at.elapsed() < std::time::Duration::from_secs(600) {
        return Ok(cached.clone());
      }
    }
  }

  let info = match load_remote_community_qr().await {
    Ok(remote) => remote,
    Err(_) => fallback_community_qr(),
  };
  let mut guard = cache_lock.lock().await;
  *guard = Some((std::time::Instant::now(), info.clone()));
  Ok(info)
}

const SPECIAL_THANKS_JSON_URL: &str =
  "https://raw.githubusercontent.com/alan0830/multi-agent-account-manager/main/thanks.json";
const MAX_THANKS_AVATAR_BYTES: usize = 512 * 1024;
static SPECIAL_THANKS_CACHE: tokio::sync::OnceCell<
  tokio::sync::Mutex<Option<(std::time::Instant, SpecialThanksInfo)>>,
> = tokio::sync::OnceCell::const_new();

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialThanksItem {
  pub name: String,
  pub avatar_data_url: Option<String>,
  pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialThanksInfo {
  pub title: String,
  pub subtitle: String,
  pub footer_tip: String,
  pub updated_at: Option<String>,
  pub qq: Vec<SpecialThanksItem>,
  pub wechat: Vec<SpecialThanksItem>,
  pub alipay: Vec<SpecialThanksItem>,
  pub binance: Vec<SpecialThanksItem>,
  pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteThanksEntry {
  #[serde(default)]
  name: String,
  #[serde(default)]
  avatar_url: Option<String>,
  #[serde(default)]
  qq: Option<String>,
  #[serde(default)]
  note: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteThanksConfig {
  #[serde(default)]
  title: Option<String>,
  #[serde(default)]
  subtitle: Option<String>,
  #[serde(default)]
  footer_tip: Option<String>,
  #[serde(default)]
  updated_at: Option<String>,
  #[serde(default)]
  qq: Vec<RemoteThanksEntry>,
  #[serde(default)]
  wechat: Vec<RemoteThanksEntry>,
  #[serde(default)]
  alipay: Vec<RemoteThanksEntry>,
  #[serde(default)]
  binance: Vec<RemoteThanksEntry>,
}

async fn fetch_avatar_image_data_url(
  client: &reqwest::Client,
  raw_url: Option<String>,
) -> Option<String> {
  let clean = raw_url
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())?;
  let lower = clean.to_ascii_lowercase();
  if lower.starts_with("data:image/") {
    if clean.len() <= MAX_THANKS_AVATAR_BYTES * 2
      && (lower.starts_with("data:image/png;")
        || lower.starts_with("data:image/jpeg;")
        || lower.starts_with("data:image/jpg;")
        || lower.starts_with("data:image/webp;")
        || lower.starts_with("data:image/gif;"))
    {
      return Some(clean);
    }
    return None;
  }
  let parsed = Url::parse(&clean).ok()?;
  if parsed.scheme() != "https" && !is_allowed_http_loopback(&parsed) {
    return None;
  }
  let resp = client.get(parsed).send().await.ok()?;
  if !resp.status().is_success() {
    return None;
  }
  let ct = resp
    .headers()
    .get(reqwest::header::CONTENT_TYPE)
    .and_then(|v| v.to_str().ok())
    .map(ToString::to_string);
  let bytes = resp.bytes().await.ok()?;
  if bytes.is_empty() || bytes.len() > MAX_THANKS_AVATAR_BYTES {
    return None;
  }
  let mime = detect_qr_mime(ct.as_deref(), &bytes)?;
  use base64::Engine as _;
  let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
  Some(format!("data:{mime};base64,{encoded}"))
}

fn resolve_thanks_avatar_url(entry: &RemoteThanksEntry, is_qq: bool) -> Option<String> {
  if let Some(u) = entry
    .avatar_url
    .as_deref()
    .map(str::trim)
    .filter(|s| !s.is_empty())
  {
    return Some(u.to_string());
  }
  if is_qq {
    if let Some(qq_num) = entry
      .qq
      .as_deref()
      .map(str::trim)
      .filter(|s| (5..=15).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()))
    {
      return Some(format!("https://q1.qlogo.cn/g?b=qq&nk={qq_num}&s=100"));
    }
  }
  None
}

async fn resolve_thanks_entries(
  client: &reqwest::Client,
  entries: Vec<RemoteThanksEntry>,
  is_qq: bool,
) -> Vec<SpecialThanksItem> {
  use futures_util::stream::{self, StreamExt};

  let filtered: Vec<(usize, RemoteThanksEntry, Option<String>)> = entries
    .into_iter()
    .filter(|e| !e.name.trim().is_empty())
    .take(120)
    .enumerate()
    .map(|(idx, e)| {
      let url = resolve_thanks_avatar_url(&e, is_qq);
      (idx, e, url)
    })
    .collect();

  let mut results = stream::iter(filtered.into_iter().map(|(idx, entry, avatar_url)| {
    let cli = client.clone();
    async move {
      let avatar_data_url = fetch_avatar_image_data_url(&cli, avatar_url).await;
      let item = SpecialThanksItem {
        name: entry.name.trim().chars().take(40).collect(),
        avatar_data_url,
        note: entry
          .note
          .map(|s| s.trim().chars().take(80).collect::<String>())
          .filter(|s| !s.is_empty()),
      };
      (idx, item)
    }
  }))
  .buffer_unordered(8)
  .collect::<Vec<_>>()
  .await;

  results.sort_by_key(|(idx, _)| *idx);
  results.into_iter().map(|(_, item)| item).collect()
}

fn build_thanks_base(cfg: &RemoteThanksConfig, source: &str) -> SpecialThanksInfo {
  SpecialThanksInfo {
    title: cfg
      .title
      .as_deref()
      .map(str::trim)
      .filter(|s| !s.is_empty())
      .unwrap_or("特别感谢")
      .to_string(),
    subtitle: cfg
      .subtitle
      .as_deref()
      .map(str::trim)
      .filter(|s| !s.is_empty())
      .unwrap_or("感谢每一位赞赏与支持「叠号」的朋友")
      .to_string(),
    footer_tip: cfg
      .footer_tip
      .as_deref()
      .map(str::trim)
      .filter(|s| !s.is_empty())
      .unwrap_or("排名不分先后，名单持续更新中；头像与昵称从远端配置实时同步。")
      .to_string(),
    updated_at: cfg
      .updated_at
      .as_deref()
      .map(str::trim)
      .filter(|s| !s.is_empty())
      .map(ToString::to_string),
    qq: Vec::new(),
    wechat: Vec::new(),
    alipay: Vec::new(),
    binance: Vec::new(),
    source: source.to_string(),
  }
}

fn fallback_special_thanks() -> SpecialThanksInfo {
  let cfg = serde_json::from_str::<RemoteThanksConfig>(include_str!("../../thanks.json"))
    .unwrap_or_default();
  let mut info = build_thanks_base(&cfg, "fallback");
  let map_plain = |entries: Vec<RemoteThanksEntry>| {
    entries
      .into_iter()
      .filter(|e| !e.name.trim().is_empty())
      .take(120)
      .map(|e| SpecialThanksItem {
        name: e.name.trim().chars().take(40).collect(),
        avatar_data_url: None,
        note: e
          .note
          .map(|s| s.trim().chars().take(80).collect::<String>())
          .filter(|s| !s.is_empty()),
      })
      .collect()
  };
  info.qq = map_plain(cfg.qq);
  info.wechat = map_plain(cfg.wechat);
  info.alipay = map_plain(cfg.alipay);
  info.binance = map_plain(cfg.binance);
  info
}

fn parse_remote_thanks_config(val: serde_json::Value) -> Result<RemoteThanksConfig, String> {
  let inner = match val.get("thanks") {
    Some(v) if v.is_object() => v.clone(),
    _ => val,
  };
  serde_json::from_value::<RemoteThanksConfig>(inner)
    .map_err(|e| format!("解析特别感谢名单失败: {e}"))
}

async fn load_remote_special_thanks() -> Result<SpecialThanksInfo, String> {
  let override_url = std::env::var("MAAM_SPECIAL_THANKS_URL")
    .ok()
    .map(|v| v.trim().to_string())
    .filter(|v| !v.is_empty());

  let mut candidates: Vec<(String, &'static str)> = Vec::new();
  if let Some(url) = override_url {
    candidates.push((url, "remote"));
  } else {
    if let Some(url) = server_thanks_url() {
      candidates.push((url, "server"));
    }
    candidates.push((SPECIAL_THANKS_JSON_URL.to_string(), "remote"));
  }

  let client = build_http_client(
    &format!("multi-agent-account-manager/{}", env!("CARGO_PKG_VERSION")),
    6,
  )?;

  let mut last_err = "未能获取特别感谢名单".to_string();
  for (config_url, source_tag) in candidates {
    let Ok(parsed) = Url::parse(&config_url) else {
      last_err = "无效的特别感谢配置地址".to_string();
      continue;
    };
    if parsed.scheme() != "https" && !is_allowed_http_loopback(&parsed) {
      last_err = "仅支持 HTTPS 远程配置".to_string();
      continue;
    }

    let resp = match client.get(parsed).send().await {
      Ok(r) => r,
      Err(e) => {
        last_err = format!("拉取特别感谢名单失败: {e}");
        continue;
      }
    };
    if !resp.status().is_success() {
      last_err = format!("拉取特别感谢名单返回 {}", resp.status());
      continue;
    }
    let val = match resp.json::<serde_json::Value>().await {
      Ok(v) => v,
      Err(e) => {
        last_err = format!("解析特别感谢名单失败: {e}");
        continue;
      }
    };
    let cfg = match parse_remote_thanks_config(val) {
      Ok(c) => c,
      Err(e) => {
        last_err = e;
        continue;
      }
    };

    let mut info = build_thanks_base(&cfg, source_tag);
    let (qq, wechat, alipay, binance) = tokio::join!(
      resolve_thanks_entries(&client, cfg.qq, true),
      resolve_thanks_entries(&client, cfg.wechat, false),
      resolve_thanks_entries(&client, cfg.alipay, false),
      resolve_thanks_entries(&client, cfg.binance, false)
    );
    info.qq = qq;
    info.wechat = wechat;
    info.alipay = alipay;
    info.binance = binance;
    return Ok(info);
  }

  Err(last_err)
}

fn special_thanks_has_entries(info: &SpecialThanksInfo) -> bool {
  !info.qq.is_empty()
    || !info.wechat.is_empty()
    || !info.alipay.is_empty()
    || !info.binance.is_empty()
}

pub async fn fetch_special_thanks(force: bool) -> Result<SpecialThanksInfo, String> {
  let cache_lock = SPECIAL_THANKS_CACHE
    .get_or_init(|| async { tokio::sync::Mutex::new(None) })
    .await;
  if !force {
    let guard = cache_lock.lock().await;
    if let Some((fetched_at, ref cached)) = *guard {
      let ttl = if cached.source != "fallback" && special_thanks_has_entries(cached) {
        std::time::Duration::from_secs(600)
      } else {
        std::time::Duration::from_secs(30)
      };
      if fetched_at.elapsed() < ttl {
        return Ok(cached.clone());
      }
    }
  }

  let info = match load_remote_special_thanks().await {
    Ok(remote) => remote,
    Err(_) => fallback_special_thanks(),
  };
  let mut guard = cache_lock.lock().await;
  *guard = Some((std::time::Instant::now(), info.clone()));
  Ok(info)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parse_special_thanks_and_qq_avatar_fallback() {
    let raw = r#"{
      "title": "特别感谢",
      "qq": [{ "name": "QQ赞赏者B", "qq": "12345678" }],
      "wechat": [{ "name": "微信赞赏者A", "avatarUrl": "https://example.com/a.png", "note": "加油" }],
      "alipay": [{ "name": "支付宝赞赏者D", "avatarUrl": "https://example.com/d.png" }],
      "binance": [{ "name": "币安赞赏者C" }]
    }"#;
    let cfg: RemoteThanksConfig = serde_json::from_str(raw).expect("parse thanks json");
    assert_eq!(cfg.qq.len(), 1);
    assert_eq!(cfg.wechat.len(), 1);
    assert_eq!(cfg.alipay.len(), 1);
    assert_eq!(
      resolve_thanks_avatar_url(&cfg.qq[0], true).as_deref(),
      Some("https://q1.qlogo.cn/g?b=qq&nk=12345678&s=100")
    );
    assert_eq!(
      resolve_thanks_avatar_url(&cfg.wechat[0], false).as_deref(),
      Some("https://example.com/a.png")
    );
    assert_eq!(
      resolve_thanks_avatar_url(&cfg.alipay[0], false).as_deref(),
      Some("https://example.com/d.png")
    );
    assert_eq!(resolve_thanks_avatar_url(&cfg.binance[0], false), None);

    let fb = fallback_special_thanks();
    assert_eq!(fb.title, "特别感谢");
    assert_eq!(fb.source, "fallback");

    let wrapped = serde_json::json!({
      "ok": true,
      "version": 2,
      "thanks": {
        "title": "特别感谢",
        "qq": [{ "name": "QQ朋友", "qq": "10001" }],
        "wechat": [],
        "alipay": [{ "name": "支付宝朋友", "avatarUrl": "data:image/png;base64,AAA" }],
        "binance": []
      }
    });
    let parsed_wrapped = parse_remote_thanks_config(wrapped).expect("parse wrapped thanks");
    assert_eq!(parsed_wrapped.qq.len(), 1);
    assert_eq!(parsed_wrapped.alipay.len(), 1);

    let flat: serde_json::Value = serde_json::from_str(raw).expect("flat json");
    let parsed_flat = parse_remote_thanks_config(flat).expect("parse flat thanks");
    assert_eq!(parsed_flat.wechat.len(), 1);
  }

  fn valid_url(version: &str) -> String {
    format!(
      "https://github.com/{RELEASE_REPOSITORY}/releases/download/{}/{WINDOWS_ASSET}",
      release_tag(version)
    )
  }

  fn fixture_manifest(version: &str) -> LatestManifest {
    LatestManifest {
      version: version.to_string(),
      edition: Some("community".to_string()),
      notes: "test".to_string(),
      pub_date: None,
      platforms: HashMap::from([(
        "windows".to_string(),
        LatestPlatformAsset {
          url: valid_url(version),
          sha256: Some("a".repeat(64)),
          filename: Some(WINDOWS_ASSET.to_string()),
          size: Some(123),
        },
      )]),
    }
  }

  #[test]
  fn fork_update_accepts_only_exact_repository_tag_and_asset() {
    let good = valid_url("1.0.1");
    assert!(validate_download_url(&good, "1.0.1", "windows").is_ok());
    for bad in [
      good.replace("alan0830", "ldjx7"),
      good.replace("https://", "http://"),
      good.replace("github.com/", "github.com.evil.test/"),
      good.replace("github.com/", "other@github.com/"),
      good.replace("-community/", "/"),
      good.replace(
        WINDOWS_ASSET,
        "account-manager-community-windows-x64-setup.exe",
      ),
      format!("{good}?download=1"),
      good.replace("1.0.1", "1.0.2"),
    ] {
      assert!(
        validate_download_url(&bad, "1.0.1", "windows").is_err(),
        "{bad}"
      );
    }
    assert!(validate_download_url(&good, "1.0.1", "linux").is_err());
  }

  #[test]
  fn fork_update_rejects_redirects_to_other_repositories_or_hosts() {
    assert!(is_github_update_response_url(
      &Url::parse(&valid_url("1.0.1")).unwrap()
    ));
    assert!(is_github_update_response_url(
      &Url::parse(GITHUB_RELEASES_LIST_API_URL).unwrap()
    ));
    assert!(is_github_update_response_url(
      &Url::parse("https://release-assets.githubusercontent.com/opaque?token=test").unwrap()
    ));
    for bad in [
      "https://github.com/ldjx7/multi-agent-account-manager/releases/download/v1.0.1-community/file.exe",
      "https://api.github.com/repos/ldjx7/multi-agent-account-manager/releases?per_page=20",
      "http://release-assets.githubusercontent.com/opaque",
      "https://release-assets.githubusercontent.com.evil.test/opaque",
      "https://evil.test/opaque",
    ] {
      assert!(!is_github_update_response_url(&Url::parse(bad).unwrap()), "{bad}");
    }
  }

  #[test]
  fn fork_manifest_requires_hash_edition_and_platform() {
    let res = manifest_to_update_result("1.0.0", "windows", fixture_manifest("1.0.1")).unwrap();
    assert!(res.has_update);
    assert_eq!(res.sha256, Some("a".repeat(64)));
    assert_eq!(res.release_page_url, release_page("1.0.1"));
    assert!(
      !manifest_to_update_result("1.0.2", "windows", fixture_manifest("1.0.1"))
        .unwrap()
        .has_update
    );
    assert!(manifest_to_update_result("1.0.0", "android", fixture_manifest("1.0.1")).is_none());
    let mut bad = fixture_manifest("1.0.1");
    bad.edition = Some("official".into());
    assert!(manifest_to_update_result("1.0.0", "windows", bad).is_none());
    let mut bad = fixture_manifest("1.0.1");
    bad.platforms.get_mut("windows").unwrap().sha256 = None;
    assert!(manifest_to_update_result("1.0.0", "windows", bad).is_none());
    let mut bad = fixture_manifest("1.0.1");
    bad.platforms.get_mut("windows").unwrap().url = valid_url("1.0.1").replace("alan0830", "ldjx7");
    assert!(manifest_to_update_result("1.0.0", "windows", bad).is_none());
  }

  #[test]
  fn fork_api_fallback_ignores_unrelated_and_chooses_highest_valid_release() {
    let fixture = |tag: &str, url: String, digest: Option<String>| GithubRelease {
      tag_name: tag.to_string(),
      draft: false,
      prerelease: false,
      body: None,
      published_at: None,
      assets: vec![GithubAsset {
        name: WINDOWS_ASSET.to_string(),
        browser_download_url: url,
        size: 5,
        digest,
      }],
    };
    let releases = vec![
      fixture("v9.0.0", valid_url("9.0.0"), Some("a".repeat(64))),
      fixture(
        "v8.0.0-community",
        valid_url("8.0.0").replace("alan0830", "ldjx7"),
        Some("a".repeat(64)),
      ),
      fixture("v7.0.0-community", valid_url("7.0.0"), None),
      fixture("v1.0.1-community", valid_url("1.0.1"), Some("b".repeat(64))),
      fixture(
        "v1.0.2-community",
        valid_url("1.0.2"),
        Some(format!("sha256:{}", "c".repeat(64))),
      ),
    ];
    let res = releases_to_update_result("1.0.0", "windows", releases).unwrap();
    assert_eq!(res.latest_version, "1.0.2");
    assert_eq!(res.sha256, Some("c".repeat(64)));
    assert!(res.has_update);
  }

  #[test]
  fn p0_update_manifest_tampering_is_visible_and_rejected() {
    let fixture = serde_json::json!({
      "version": "1.1.1",
      "edition": "community",
      "platforms": {
        "windows": {
          "url": valid_url("1.1.1"),
          "filename": WINDOWS_ASSET,
          "sha256": "a".repeat(64),
        }
      }
    });
    let check =
      |value: &serde_json::Value| parse_manifest_update("1.1.0", "windows", &value.to_string());
    assert!(check(&fixture).unwrap().has_update);
    assert!(parse_manifest_update("1.1.0", "windows", "not json").is_err());
    let mut version = fixture.clone();
    version["version"] = "9.0.0".into();
    let mut url = fixture.clone();
    url["platforms"]["windows"]["url"] = valid_url("1.1.1").replace("alan0830", "ldjx7").into();
    let mut sha = fixture.clone();
    sha["platforms"]["windows"]["sha256"] = "not-a-sha".into();
    let mut filename = fixture.clone();
    filename["platforms"]["windows"]["filename"] = "other.exe".into();
    for malformed in [version, url, sha, filename] {
      assert!(check(&malformed).unwrap_err().contains("已拒絕使用"));
    }
    // Syntactically valid but older manifest is not an offered update.
    let mut downgrade = fixture;
    downgrade["version"] = "1.0.0".into();
    downgrade["platforms"]["windows"]["url"] = valid_url("1.0.0").into();
    assert!(!check(&downgrade).unwrap().has_update);
  }

  #[cfg(desktop)]
  #[test]
  fn p0_update_bad_digest_and_cancelled_part_never_promote() {
    let dir = std::env::temp_dir().join(format!("maam-p0-update-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("test-installer.exe");
    let part = dir.join("test-installer.exe.part");
    let bytes = b"fictional installer content, not executable";
    // A cancelled/failed download closes its handle then drops the guard.
    {
      let pending = PendingUpdateFile::new(part.clone()).unwrap();
      let f = std::fs::File::create(&pending.path).unwrap();
      drop(f);
    }
    assert!(!part.exists());
    assert!(!target.exists());
    // A corrupt artifact cannot replace the previous cache.
    std::fs::write(&target, b"previous cache").unwrap();
    {
      let pending = PendingUpdateFile::new(part.clone()).unwrap();
      std::fs::write(&pending.path, bytes).unwrap();
      assert!(pending.promote(&target, &"0".repeat(64)).is_err());
    }
    assert!(!part.exists());
    assert_eq!(std::fs::read(&target).unwrap(), b"previous cache");
    // An interrupted earlier process can leave a stale .part; retry clears it.
    std::fs::write(&part, b"stale partial file").unwrap();
    {
      let pending = PendingUpdateFile::new(part.clone()).unwrap();
      assert!(!pending.path.exists());
      std::fs::write(&pending.path, bytes).unwrap();
      let digest = compute_file_sha256_hex(&pending.path).unwrap();
      pending.promote(&target, &digest).unwrap();
    }
    assert_eq!(std::fs::read(&target).unwrap(), bytes);
    assert!(!part.exists());
    std::fs::remove_dir_all(&dir).unwrap();
  }

  #[cfg(desktop)]
  #[test]
  fn p0_update_destination_failure_cleans_partial_for_retry() {
    let dir = std::env::temp_dir().join(format!("maam-p0-update-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("blocked-installer.exe");
    // A directory at the destination produces a deterministic rename error
    // without locking or deleting actual user files.
    std::fs::create_dir(&target).unwrap();
    let part = dir.join("blocked-installer.exe.part");
    {
      let pending = PendingUpdateFile::new(part.clone()).unwrap();
      std::fs::write(&pending.path, b"fictional").unwrap();
      let digest = compute_file_sha256_hex(&pending.path).unwrap();
      assert!(pending.promote(&target, &digest).is_err());
    }
    assert!(!part.exists());
    assert!(target.is_dir());
    std::fs::remove_dir_all(&dir).unwrap();
  }

  #[test]
  fn fork_version_comparison_is_strict() {
    assert_eq!(release_tag_version("v1.0.0-community"), Some("1.0.0"));
    for invalid in [
      "v1.0.0",
      "v1.0.0-beta-community",
      "v01.0.0-community",
      "v1.0-community",
    ] {
      assert_eq!(release_tag_version(invalid), None);
    }
    assert!(is_newer_version("1.0.9", "1.0.10"));
    assert!(!is_newer_version("1.0.10", "1.0.10"));
    assert!(!is_newer_version("1.0.10", "1.0.9"));
    assert!(!is_newer_version("1.0.0", "garbage"));
  }
}
