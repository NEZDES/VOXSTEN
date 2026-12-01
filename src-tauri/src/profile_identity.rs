use std::{
    io,
    path::{Path, PathBuf},
};

pub const CURRENT_ID: &str = "software.nzds.voxsten";
pub(crate) const PREVIOUS_ID: &str = "com.voxtrace.desktop";

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ResolvedProfile {
    pub profile_id: String,
    pub data_dir: PathBuf,
    pub local_data_dir: PathBuf,
    pub models_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub is_previous_profile: bool,
    pub isolated: bool,
}

// The current install and the predecessor never merge two initialized profiles.
fn uses_previous_profile(data: &Path, local: &Path, current_id: &str) -> io::Result<bool> {
    if data.join(current_id).try_exists()? || local.join(current_id).try_exists()? {
        return Ok(false);
    }
    Ok(data.join(PREVIOUS_ID).try_exists()? || local.join(PREVIOUS_ID).try_exists()?)
}

fn env_truthy(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|raw| {
        let s = raw.to_string_lossy();
        let trimmed = s.trim();
        !trimmed.is_empty() && trimmed != "0" && !trimmed.eq_ignore_ascii_case("false")
    })
}

fn normalize_for_overlap(path: &Path) -> PathBuf {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    #[cfg(windows)]
    {
        let raw = resolved.to_string_lossy();
        let trimmed = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
        PathBuf::from(trimmed.to_ascii_lowercase())
    }
    #[cfg(not(windows))]
    {
        resolved
    }
}

fn paths_overlap(a: &Path, b: &Path) -> bool {
    let na = normalize_for_overlap(a);
    let nb = normalize_for_overlap(b);
    na == nb || na.starts_with(&nb) || nb.starts_with(&na)
}

fn ensure_isolated_safe(
    base: &Path,
    system_data: Option<&Path>,
    system_local: Option<&Path>,
) -> io::Result<()> {
    const LIVE_IDS: [&str; 3] = [CURRENT_ID, PREVIOUS_ID, "ru.gigaam.desktop"];
    let base_norm = normalize_for_overlap(base);
    for sys_root in [system_data, system_local].into_iter().flatten() {
        if base_norm == normalize_for_overlap(sys_root) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "VOXSTEN_PROFILE_BASE must not equal live system AppData directory",
            ));
        }
        for id in LIVE_IDS {
            let live_dir = sys_root.join(id);
            if paths_overlap(base, &live_dir) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "VOXSTEN_PROFILE_BASE ({}) overlaps live profile path {}",
                        base.display(),
                        live_dir.display()
                    ),
                ));
            }
        }
    }
    Ok(())
}

pub fn resolve_profile_with(
    isolated_base: Option<PathBuf>,
    require_isolated: bool,
    system_data: Option<PathBuf>,
    system_local: Option<PathBuf>,
) -> io::Result<ResolvedProfile> {
    if require_isolated && isolated_base.is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "VOXSTEN_REQUIRE_ISOLATED_PROFILE=1 requires VOXSTEN_PROFILE_BASE",
        ));
    }

    let (data_root, local_root, isolated) = if let Some(base) = isolated_base {
        if !base.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "VOXSTEN_PROFILE_BASE must be absolute",
            ));
        }
        ensure_isolated_safe(&base, system_data.as_deref(), system_local.as_deref())?;
        (base.join("data"), base.join("local"), true)
    } else {
        let (Some(data), Some(local)) = (system_data, system_local) else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "System application data directories are unavailable",
            ));
        };
        (data, local, false)
    };

    let is_previous_profile = uses_previous_profile(&data_root, &local_root, CURRENT_ID)?;
    let profile_id = if is_previous_profile {
        PREVIOUS_ID.to_owned()
    } else {
        CURRENT_ID.to_owned()
    };

    let data_dir = data_root.join(&profile_id);
    let local_data_dir = local_root.join(&profile_id);
    let models_dir = data_dir.join("models");
    let logs_dir = local_data_dir.join("logs");
    let cache_dir = local_data_dir.join("caches");

    Ok(ResolvedProfile {
        profile_id,
        data_dir,
        local_data_dir,
        models_dir,
        logs_dir,
        cache_dir,
        is_previous_profile,
        isolated,
    })
}

/// Pure profile path and identity resolver used by both Tauri and Flutter shells.
/// Respects `VOXSTEN_PROFILE_BASE` and `VOXSTEN_REQUIRE_ISOLATED_PROFILE`,
/// preserves `software.nzds.voxsten` > `com.voxtrace.desktop` continuity,
/// and never falls back to `ru.gigaam.desktop`.
pub fn resolve_profile() -> io::Result<ResolvedProfile> {
    let isolated_base = std::env::var_os("VOXSTEN_PROFILE_BASE").map(PathBuf::from);
    let require_isolated = env_truthy("VOXSTEN_REQUIRE_ISOLATED_PROFILE");
    resolve_profile_with(
        isolated_base,
        require_isolated,
        dirs::data_dir(),
        dirs::data_local_dir(),
    )
}

/// Validates the app-private directory that the Android native host hands over
/// (`Context.getFilesDir()`). The Android sandbox is what makes it private to
/// the package, so only an absolute, existing, non-symlinked directory is
/// accepted instead of guessing at one.
fn android_private_base(files_dir: &Path) -> io::Result<PathBuf> {
    if !files_dir.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Android files dir must be absolute",
        ));
    }
    let meta = std::fs::symlink_metadata(files_dir).map_err(|_| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "Android files dir must already exist",
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Android files dir must be a real directory",
        ));
    }
    std::fs::canonicalize(files_dir)
}

/// Android profile: an isolated, branded profile that lives entirely inside the
/// host-provided private directory (`<files_dir>/data`, `<files_dir>/local`).
/// No desktop `dirs` lookup and no environment variable participates.
pub fn resolve_android_profile(files_dir: &Path) -> io::Result<ResolvedProfile> {
    let base = android_private_base(files_dir)?;
    let profile = resolve_profile_with(Some(base), true, None, None)?;
    if !profile.isolated {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Android profile must be isolated",
        ));
    }
    // Android installs fresh: a restored predecessor tree would silently
    // re-enter a legacy identity and credential namespace, so refuse instead.
    if profile.is_previous_profile || profile.profile_id != CURRENT_ID {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Android profile must use the branded profile id",
        ));
    }
    Ok(profile)
}

#[cfg(feature = "tauri-shell")]
pub(crate) fn configure<R: tauri::Runtime>(context: &mut tauri::Context<R>) -> io::Result<()> {
    use tauri::utils::config::{AppDirectoriesOverride, AppDirectoryOverrides};

    let isolated = std::env::var_os("VOXSTEN_PROFILE_BASE").map(PathBuf::from);
    let (data, local) = if let Some(base) = &isolated {
        if !base.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "VOXSTEN_PROFILE_BASE must be absolute",
            ));
        }
        (base.join("data"), base.join("local"))
    } else {
        let (Some(data), Some(local)) = (dirs::data_dir(), dirs::data_local_dir()) else {
            return Ok(());
        };
        (data, local)
    };

    let config = context.config_mut();
    if config.app.app_directories_override.is_none()
        && uses_previous_profile(&data, &local, &config.identifier)?
    {
        // Keep the predecessor's instance lock as well as its paths. Otherwise
        // the two executables could concurrently operate the same outbox/library.
        config.identifier = PREVIOUS_ID.to_owned();
    }
    if isolated.is_some() {
        let id = &config.identifier;
        config.app.app_directories_override =
            Some(AppDirectoriesOverride::Directories(AppDirectoryOverrides {
                data: Some(data.join(id)),
                local_data: Some(local.join(id)),
                config: Some(data.join(id)),
                cache: Some(local.join(id).join("caches")),
                log: Some(local.join(id).join("logs")),
            }));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct ProfileRoots(PathBuf);
    impl ProfileRoots {
        fn new() -> Self {
            let name = format!(
                "voxsten-profile-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            );
            let root = std::env::temp_dir().join(name);
            fs::create_dir(&root).unwrap();
            Self(root)
        }
        fn selects_previous(&self) -> bool {
            uses_previous_profile(
                &self.0.join("roaming"),
                &self.0.join("local"),
                "software.nzds.voxsten",
            )
            .unwrap()
        }
    }
    impl Drop for ProfileRoots {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn upstream_only_is_not_a_predecessor_profile() {
        let roots = ProfileRoots::new();
        fs::create_dir_all(roots.0.join("roaming/ru.gigaam.desktop")).unwrap();
        assert!(!roots.selects_previous());
    }

    #[test]
    fn previous_sqlite_library_and_webview_only_profile_both_keep_their_identity() {
        let data_only = ProfileRoots::new();
        let library = data_only.0.join("roaming/com.voxtrace.desktop");
        fs::create_dir_all(&library).unwrap();
        fs::write(library.join("gigaam.sqlite3"), b"untouched fixture").unwrap();
        assert!(data_only.selects_previous());
        assert_eq!(
            fs::read(library.join("gigaam.sqlite3")).unwrap(),
            b"untouched fixture"
        );

        let local_only = ProfileRoots::new();
        fs::create_dir_all(local_only.0.join("local/com.voxtrace.desktop")).unwrap();
        assert!(local_only.selects_previous());
    }

    #[test]
    fn existing_current_profile_wins_without_merging() {
        let roots = ProfileRoots::new();
        fs::create_dir_all(roots.0.join("roaming/com.voxtrace.desktop")).unwrap();
        fs::create_dir_all(roots.0.join("local/software.nzds.voxsten")).unwrap();
        assert!(!roots.selects_previous());
    }

    #[test]
    fn resolve_profile_enforces_isolation_and_absolute_base() {
        let err = resolve_profile_with(None, true, Some(PathBuf::from("C:/roaming")), Some(PathBuf::from("C:/local")))
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);

        let rel_err = resolve_profile_with(Some(PathBuf::from("relative/path")), true, None, None).unwrap_err();
        assert_eq!(rel_err.kind(), io::ErrorKind::InvalidInput);

        let roots = ProfileRoots::new();
        let profile = resolve_profile_with(Some(roots.0.clone()), true, None, None).unwrap();
        assert!(profile.isolated);
        assert!(!profile.is_previous_profile);
        assert_eq!(profile.profile_id, CURRENT_ID);
        assert_eq!(profile.data_dir, roots.0.join("data").join(CURRENT_ID));
        assert_eq!(profile.local_data_dir, roots.0.join("local").join(CURRENT_ID));
        assert_eq!(profile.models_dir, profile.data_dir.join("models"));
        assert_eq!(profile.logs_dir, profile.local_data_dir.join("logs"));
    }

    #[test]
    fn resolve_profile_preserves_previous_when_isolated_base_has_it() {
        let roots = ProfileRoots::new();
        fs::create_dir_all(roots.0.join("data/com.voxtrace.desktop")).unwrap();
        let profile = resolve_profile_with(Some(roots.0.clone()), true, None, None).unwrap();
        assert!(profile.isolated);
        assert!(profile.is_previous_profile);
        assert_eq!(profile.profile_id, PREVIOUS_ID);
        assert_eq!(profile.data_dir, roots.0.join("data").join(PREVIOUS_ID));
    }

    #[test]
    fn resolve_profile_rejects_overlap_with_live_system_profiles() {
        let roots = ProfileRoots::new();
        let sys_data = roots.0.join("Roaming");
        let sys_local = roots.0.join("Local");
        fs::create_dir_all(&sys_data).unwrap();
        fs::create_dir_all(&sys_local).unwrap();

        let exact_err = resolve_profile_with(
            Some(sys_data.clone()),
            true,
            Some(sys_data.clone()),
            Some(sys_local.clone()),
        )
        .unwrap_err();
        assert_eq!(exact_err.kind(), io::ErrorKind::InvalidInput);

        let nested_err = resolve_profile_with(
            Some(sys_data.join(CURRENT_ID).join("nested")),
            true,
            Some(sys_data.clone()),
            Some(sys_local.clone()),
        )
        .unwrap_err();
        assert_eq!(nested_err.kind(), io::ErrorKind::InvalidInput);

        // Temp folder inside Local (like %LOCALAPPDATA%\Temp\qa) is safe because it
        // does not overlap any live profile directory.
        let temp_ok = resolve_profile_with(
            Some(sys_local.join("Temp/voxsten-qa")),
            true,
            Some(sys_data),
            Some(sys_local),
        )
        .unwrap();
        assert!(temp_ok.isolated);
    }

    #[test]
    fn android_profile_refuses_relative_missing_or_file_base() {
        let roots = ProfileRoots::new();
        assert!(resolve_android_profile(std::path::Path::new("relative/files")).is_err());
        assert!(resolve_android_profile(&roots.0.join("absent")).is_err());

        let file = roots.0.join("plain-file");
        fs::write(&file, b"x").unwrap();
        assert!(resolve_android_profile(&file).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn android_profile_refuses_symlinked_base() {
        let roots = ProfileRoots::new();
        let real = roots.0.join("real");
        fs::create_dir(&real).unwrap();
        let link = roots.0.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(resolve_android_profile(&link).is_err());
    }

    #[test]
    fn android_profile_is_isolated_and_branded_inside_files_dir() {
        let roots = ProfileRoots::new();
        let base = fs::canonicalize(&roots.0).unwrap();
        let profile = resolve_android_profile(&roots.0).unwrap();

        assert!(profile.isolated);
        assert!(!profile.is_previous_profile);
        assert_eq!(profile.profile_id, CURRENT_ID);
        assert_eq!(profile.data_dir, base.join("data").join(CURRENT_ID));
        assert_eq!(profile.local_data_dir, base.join("local").join(CURRENT_ID));
        assert_eq!(profile.models_dir, profile.data_dir.join("models"));
        assert_eq!(profile.logs_dir, profile.local_data_dir.join("logs"));
        assert_eq!(profile.cache_dir, profile.local_data_dir.join("caches"));
    }

    #[test]
    fn android_profile_refuses_predecessor_identity() {
        let roots = ProfileRoots::new();
        fs::create_dir_all(roots.0.join("data").join(PREVIOUS_ID)).unwrap();
        assert!(resolve_android_profile(&roots.0).is_err());
    }
}
