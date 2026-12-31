//! Windows current-user DPAPI protection for local credential records.
//! Only the persistence boundary uses this format; in-memory and explicitly
//! encrypted sync/export payloads retain their existing portable representation.

use serde::{de::DeserializeOwned, Serialize};
use std::{
  fs::{self, OpenOptions},
  io::{self, Write},
  path::Path,
  sync::Mutex,
};
use uuid::Uuid;

const PREFIX: &[u8] = b"MAAM-DPAPI-V1:";
static FILE_LOCK: Mutex<()> = Mutex::new(());

pub(crate) fn is_protected(bytes: &[u8]) -> bool {
  bytes.starts_with(PREFIX)
}

pub(crate) fn needs_migration(bytes: &[u8]) -> bool {
  cfg!(windows) && !is_protected(bytes)
}

/// Never returns plaintext on a Windows protection failure.
pub(crate) fn protect_for_disk(plaintext: &[u8]) -> Result<Vec<u8>, String> {
  #[cfg(windows)]
  {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let ciphertext = dpapi::transform(plaintext, true, dpapi::CRYPTPROTECT_UI_FORBIDDEN)?;
    let mut out = PREFIX.to_vec();
    out.extend_from_slice(STANDARD.encode(ciphertext).as_bytes());
    Ok(out)
  }
  #[cfg(not(windows))]
  {
    Ok(plaintext.to_vec())
  }
}

/// Old versions stored valid JSON directly. Recognize that format explicitly;
/// a marked but invalid ciphertext must not be treated as legacy plaintext.
pub(crate) fn unprotect_from_disk(stored: &[u8]) -> Result<Vec<u8>, String> {
  let Some(ciphertext) = stored.strip_prefix(PREFIX) else {
    return Ok(stored.to_vec());
  };
  #[cfg(windows)]
  {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let bytes = STANDARD
      .decode(ciphertext)
      .map_err(|_| "本機憑據加密格式無效".to_string())?;
    dpapi::transform(&bytes, false, dpapi::CRYPTPROTECT_UI_FORBIDDEN)
  }
  #[cfg(not(windows))]
  {
    let _ = ciphertext;
    Err("本機憑據受 Windows DPAPI 保護，請在原 Windows 使用者下解鎖或使用加密同步".to_string())
  }
}

/// Decrypt an existing browser-provided raw DPAPI blob without interpreting
/// the MAAM persistence envelope. Preserve the browser caller's flags.
#[cfg(windows)]
pub(crate) fn unprotect_raw_dpapi(bytes: &[u8]) -> Result<Vec<u8>, String> {
  dpapi::transform(bytes, false, 0)
}

fn replace_file(path: &Path, plaintext: &[u8]) -> Result<(), String> {
  // Encrypt before opening any file; nothing plaintext is written on Windows
  // even if encryption, writing, fsync, or replacing the previous file fails.
  let bytes = protect_for_disk(plaintext)?;
  let tmp = path.with_file_name(format!(".credential.{}.tmp", Uuid::new_v4().simple()));
  let result = (|| -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
      use std::os::unix::fs::OpenOptionsExt;
      options.mode(0o600);
    }
    let mut file = options.open(&tmp)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, path)
  })();
  if let Err(error) = result {
    let _ = fs::remove_file(&tmp);
    return Err(format!("無法原子儲存本機憑據：{error}"));
  }
  Ok(())
}

pub(crate) fn write_json(path: &Path, record: &impl Serialize) -> Result<(), String> {
  let _guard = FILE_LOCK
    .lock()
    .map_err(|_| "本機憑據鎖定失敗".to_string())?;
  let bytes = serde_json::to_vec(record).map_err(|_| "無法序列化本機憑據".to_string())?;
  replace_file(path, &bytes)
}

/// Validate a legacy file before replacing it. Missing is distinct from an
/// invalid or unreadable file. The serialization format itself does not change
/// (so encrypted sync and API consumers never receive local DPAPI ciphertext).
pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
  let _guard = FILE_LOCK
    .lock()
    .map_err(|_| "本機憑據鎖定失敗".to_string())?;
  let stored = match fs::read(path) {
    Ok(bytes) => bytes,
    Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
    Err(error) => return Err(format!("無法讀取本機憑據：{error}")),
  };
  let bytes = unprotect_from_disk(&stored)?;
  let parsed = serde_json::from_slice(&bytes).map_err(|_| "本機憑據資料格式無效".to_string())?;
  if needs_migration(&stored) {
    replace_file(path, &bytes)?;
  }
  Ok(Some(parsed))
}

/// Preserve the legacy backup's exact bytes, while removing its unprotected
/// live representation. Never delete an original backup on migration error.
#[cfg(windows)]
pub(crate) fn protect_existing_file(path: &Path) -> Result<(), String> {
  let _guard = FILE_LOCK
    .lock()
    .map_err(|_| "本機憑據鎖定失敗".to_string())?;
  match fs::read(path) {
    Ok(bytes) if needs_migration(&bytes) => replace_file(path, &bytes),
    Ok(_) => Ok(()),
    Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
    Err(error) => Err(format!("無法讀取舊憑據備份：{error}")),
  }
}

/// Serialize deletion against a possible lazy migration of the same file.
pub(crate) fn remove_file(path: &Path) -> Result<(), String> {
  let _guard = FILE_LOCK
    .lock()
    .map_err(|_| "本機憑據鎖定失敗".to_string())?;
  match fs::remove_file(path) {
    Ok(()) => Ok(()),
    Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
    Err(error) => Err(format!("無法刪除本機憑據：{error}")),
  }
}

// Bind only the small, stable Win32 DPAPI ABI. No extra runtime/dependency,
// encryption key in source or app-specific file, or machine-wide protection.
#[cfg(windows)]
mod dpapi {
  use std::{ffi::c_void, io, ptr, slice};

  #[repr(C)]
  struct DataBlob {
    size: u32,
    data: *mut u8,
  }

  pub(super) const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;
  #[link(name = "crypt32")]
  extern "system" {
    fn CryptProtectData(
      input: *const DataBlob,
      description: *const u16,
      entropy: *const DataBlob,
      reserved: *mut c_void,
      prompt: *const c_void,
      flags: u32,
      output: *mut DataBlob,
    ) -> i32;
    fn CryptUnprotectData(
      input: *const DataBlob,
      description: *mut *mut u16,
      entropy: *const DataBlob,
      reserved: *mut c_void,
      prompt: *const c_void,
      flags: u32,
      output: *mut DataBlob,
    ) -> i32;
  }
  #[link(name = "kernel32")]
  extern "system" {
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
  }

  pub(super) fn transform(bytes: &[u8], protect: bool, flags: u32) -> Result<Vec<u8>, String> {
    let size = u32::try_from(bytes.len()).map_err(|_| "本機憑據資料過大".to_string())?;
    let input = DataBlob {
      size,
      data: bytes.as_ptr() as *mut u8,
    };
    let mut output = DataBlob {
      size: 0,
      data: ptr::null_mut(),
    };
    // Win32 owns output on success. CRYPTPROTECT_LOCAL_MACHINE is deliberately
    // not set: another Windows user must not be able to decrypt the record.
    let ok = unsafe {
      if protect {
        CryptProtectData(
          &input,
          ptr::null(),
          ptr::null(),
          ptr::null_mut(),
          ptr::null(),
          flags,
          &mut output,
        )
      } else {
        CryptUnprotectData(
          &input,
          ptr::null_mut(),
          ptr::null(),
          ptr::null_mut(),
          ptr::null(),
          flags,
          &mut output,
        )
      }
    };
    if ok == 0 {
      let error = io::Error::last_os_error();
      if !output.data.is_null() {
        unsafe { LocalFree(output.data.cast()) };
      }
      let action = if protect { "加密" } else { "解密" };
      return Err(format!(
        "Windows DPAPI 無法{action}本機憑據（請使用原 Windows 帳戶）：{error}"
      ));
    }
    if output.data.is_null() {
      return Err("Windows DPAPI 傳回空白資料".to_string());
    }
    let result = unsafe {
      let bytes = slice::from_raw_parts(output.data, output.size as usize).to_vec();
      if !protect {
        ptr::write_bytes(output.data, 0, output.size as usize);
      }
      LocalFree(output.data.cast());
      bytes
    };
    Ok(result)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn rejects_corrupt_envelope_instead_of_falling_back_to_plaintext() {
    assert!(unprotect_from_disk(b"MAAM-DPAPI-V1:!invalid").is_err());
  }

  #[cfg(windows)]
  #[test]
  fn windows_dpapi_raw_blob_roundtrip_rejects_invalid_input() {
    use base64::{engine::general_purpose::STANDARD, Engine as _};

    let plaintext = b"fictional-dpapi-key";
    let disk = protect_for_disk(plaintext).unwrap();
    let ciphertext = STANDARD.decode(disk.strip_prefix(PREFIX).unwrap()).unwrap();
    assert_eq!(unprotect_raw_dpapi(&ciphertext).unwrap(), plaintext);
    assert!(unprotect_raw_dpapi(b"invalid-test").is_err());
  }

  #[cfg(windows)]
  #[test]
  fn windows_dpapi_roundtrip_and_lazy_file_migration() {
    let dir = std::env::temp_dir().join(format!("maam-dpapi-test-{}", Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("test.json");
    let value = serde_json::json!({"token": "fictional-secret-31"});
    let raw = serde_json::to_vec(&value).unwrap();
    fs::write(&path, &raw).unwrap();
    assert_eq!(
      read_json::<serde_json::Value>(&path).unwrap(),
      Some(value.clone())
    );
    let disk = fs::read(&path).unwrap();
    assert!(is_protected(&disk));
    assert!(!disk
      .windows(b"fictional-secret-31".len())
      .any(|part| part == b"fictional-secret-31"));
    assert_eq!(
      read_json::<serde_json::Value>(&path).unwrap(),
      Some(value.clone())
    );
    write_json(&path, &value).unwrap();
    assert_eq!(read_json::<serde_json::Value>(&path).unwrap(), Some(value));
    let corrupt = b"MAAM-DPAPI-V1:!invalid";
    fs::write(&path, corrupt).unwrap();
    assert!(read_json::<serde_json::Value>(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), corrupt);
    fs::remove_dir_all(dir).unwrap();
  }
}
