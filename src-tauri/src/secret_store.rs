//! Credential store wrapper around `keyring::Entry` with process-local
//! in-memory isolation when `VOXSTEN_TEST_KEYRING=1` is set -- and always on
//! Android, where no desktop credential backend exists. Android selects the
//! in-memory store at compile time (`target_os`), never by an environment
//! variable.

use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

static TEST_STORE: OnceLock<Mutex<HashMap<(String, String), String>>> = OnceLock::new();

/// Android has no desktop credential backend, so credentials stay
/// process-local there by compile-time platform selection and cannot be
/// switched to a machine keyring.
const PLATFORM_FORCES_IN_MEMORY: bool = cfg!(target_os = "android");

/// One decision for "process-local or machine keyring", so the Android
/// compile-time rule and the preview environment override cannot disagree.
fn in_memory_for(platform_forces: bool, env_truthy: bool) -> bool {
    platform_forces || env_truthy
}

fn use_test_keyring() -> bool {
    let env_truthy = std::env::var_os("VOXSTEN_TEST_KEYRING").is_some_and(|raw| {
        let s = raw.to_string_lossy();
        let trimmed = s.trim();
        !trimmed.is_empty() && trimmed != "0" && !trimmed.eq_ignore_ascii_case("false")
    });
    in_memory_for(PLATFORM_FORCES_IN_MEMORY, env_truthy)
}

/// Whether the machine keyring is being bypassed for the process-local
/// in-memory store (`VOXSTEN_TEST_KEYRING=1`, or always on Android).
pub fn using_test_keyring() -> bool {
    use_test_keyring()
}

#[cfg(test)]
pub(crate) fn test_env_lock() -> std::sync::MutexGuard<'static, ()> {
    // `VOXSTEN_*` variables are process-global while cargo runs tests in
    // parallel threads, so every test that mutates them takes this lock.
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn test_store() -> &'static Mutex<HashMap<(String, String), String>> {
    TEST_STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn set(service: &str, account: &str, value: &str) -> Result<(), String> {
    set_with_mode(use_test_keyring(), service, account, value)
}

pub fn get(service: &str, account: &str) -> Result<Option<String>, String> {
    get_with_mode(use_test_keyring(), service, account)
}

pub fn delete(service: &str, account: &str) -> Result<(), String> {
    delete_with_mode(use_test_keyring(), service, account)
}

pub fn has(service: &str, account: &str) -> bool {
    get(service, account)
        .ok()
        .flatten()
        .is_some_and(|v| !v.trim().is_empty())
}

fn set_with_mode(in_memory: bool, service: &str, account: &str, value: &str) -> Result<(), String> {
    if in_memory {
        let mut guard = test_store()
            .lock()
            .map_err(|_| "Хранилище ключей недоступно".to_owned())?;
        guard.insert((service.to_owned(), account.to_owned()), value.to_owned());
        return Ok(());
    }
    #[cfg(target_os = "android")]
    {
        let _ = (service, account, value);
        Err("Учётные данные Android хранятся только в памяти процесса".to_owned())
    }
    #[cfg(not(target_os = "android"))]
    {
        let entry =
            keyring::Entry::new(service, account).map_err(|_| "Хранилище ключей недоступно")?;
        entry
            .set_password(value)
            .map_err(|_| "Не удалось сохранить ключ".to_owned())
    }
}

fn get_with_mode(in_memory: bool, service: &str, account: &str) -> Result<Option<String>, String> {
    if in_memory {
        let guard = test_store()
            .lock()
            .map_err(|_| "Хранилище ключей недоступно".to_owned())?;
        return Ok(guard
            .get(&(service.to_owned(), account.to_owned()))
            .cloned());
    }
    #[cfg(target_os = "android")]
    {
        let _ = (service, account);
        Err("Учётные данные Android хранятся только в памяти процесса".to_owned())
    }
    #[cfg(not(target_os = "android"))]
    {
        let entry =
            keyring::Entry::new(service, account).map_err(|_| "Хранилище ключей недоступно")?;
        match entry.get_password() {
            Ok(pw) => Ok(Some(pw)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!("Хранилище ключей недоступно: {e}")),
        }
    }
}

fn delete_with_mode(in_memory: bool, service: &str, account: &str) -> Result<(), String> {
    if in_memory {
        let mut guard = test_store()
            .lock()
            .map_err(|_| "Хранилище ключей недоступно".to_owned())?;
        guard.remove(&(service.to_owned(), account.to_owned()));
        return Ok(());
    }
    #[cfg(target_os = "android")]
    {
        let _ = (service, account);
        Err("Учётные данные Android хранятся только в памяти процесса".to_owned())
    }
    #[cfg(not(target_os = "android"))]
    {
        let entry =
            keyring::Entry::new(service, account).map_err(|_| "Хранилище ключей недоступно")?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err("Не удалось удалить ключ".to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_secret_roundtrip_set_get_has_delete() {
        let svc = "com.voxtrace.desktop.test_unit";
        let acct = format!("acct-{}", crate::new_id());

        assert!(get_with_mode(true, svc, &acct).unwrap().is_none());
        set_with_mode(true, svc, &acct, "secret-value").unwrap();
        assert_eq!(
            get_with_mode(true, svc, &acct).unwrap().as_deref(),
            Some("secret-value")
        );

        delete_with_mode(true, svc, &acct).unwrap();
        assert!(get_with_mode(true, svc, &acct).unwrap().is_none());
        // Deleting missing entry is idempotent.
        delete_with_mode(true, svc, &acct).unwrap();
    }

    #[test]
    fn android_forces_process_local_credentials_desktop_keeps_keyring() {
        assert!(
            in_memory_for(true, false),
            "Android must stay process-local with no environment variable"
        );
        assert!(in_memory_for(true, true));
        assert!(
            !in_memory_for(false, false),
            "desktop keeps the machine keyring by default"
        );
        assert!(
            in_memory_for(false, true),
            "the preview override must still win on desktop"
        );
    }

    #[test]
    fn process_local_roundtrip_survives_platform_forced_mode() {
        let svc = "software.nzds.voxsten.test_android";
        let acct = format!("acct-{}", crate::new_id());
        let mode = in_memory_for(true, false);
        set_with_mode(mode, svc, &acct, "secret-value").unwrap();
        assert_eq!(
            get_with_mode(mode, svc, &acct).unwrap().as_deref(),
            Some("secret-value")
        );
        delete_with_mode(mode, svc, &acct).unwrap();
        assert!(get_with_mode(mode, svc, &acct).unwrap().is_none());
    }
}
