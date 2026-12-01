//! Opt-in global "record" shortcut for the Windows workstation.
//!
//! Contract (owned by this module):
//! * disabled by default; nothing is registered until `record_shortcut_set` is
//!   called with `enabled = true`;
//! * an enabled accelerator must be non-empty, carry at least one modifier and
//!   exactly one non-modifier key (`Ctrl+Shift+R`);
//! * only the release edge emits the `workstation-record-shortcut` event, so
//!   key auto-repeat cannot trigger twice;
//! * invalid or already-taken accelerators are reported as runtime errors and
//!   the previously working shortcut keeps working;
//! * the module never starts a recording and performs no network I/O.
//!
//! Integration (see the parent task for the exact patch): register
//! [`RecordShortcutState`] with `app.manage(...)`, add [`plugin`] to the Tauri
//! builder, and expose [`record_shortcut_set`] / [`record_shortcut_status`] to
//! the frontend. The implementation uses the official
//! `tauri-plugin-global-shortcut` crate from Rust only, so no JavaScript
//! dependency or capability entry is required.

use std::fmt;

/// Event emitted (with a `null` payload) when the user releases the shortcut.
pub const EVENT_NAME: &str = "workstation-record-shortcut";

/// Which edge of a key chord an event represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Pressed,
    Released,
}

/// Emits at most once per physical press.
///
/// Windows' `RegisterHotKey` already suppresses auto-repeat, but the latch keeps
/// the behavior explicit and correct on every platform/plugin version.
#[derive(Debug, Default)]
pub struct ReleaseGate {
    armed: bool,
}

impl ReleaseGate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` exactly once for a press followed by a release.
    pub fn observe(&mut self, edge: Edge) -> bool {
        match edge {
            Edge::Pressed => {
                self.armed = true;
                false
            }
            Edge::Released => {
                let fire = self.armed;
                self.armed = false;
                fire
            }
        }
    }
}

/// Why an accelerator string was rejected before it reached the OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcceleratorError {
    Empty,
    EmptyToken,
    MissingModifier,
    DuplicateModifier,
    MissingKey,
    MultipleKeys,
    ModifierAfterKey,
}

impl fmt::Display for AcceleratorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Empty => "shortcut is empty",
            Self::EmptyToken => "shortcut contains an empty key token",
            Self::MissingModifier => "shortcut needs at least one modifier",
            Self::DuplicateModifier => "shortcut repeats a modifier",
            Self::MissingKey => "shortcut needs one non-modifier key",
            Self::MultipleKeys => "shortcut has more than one non-modifier key",
            Self::ModifierAfterKey => "shortcut modifiers must come before the key",
        };
        f.write_str(message)
    }
}

/// A validated, canonical accelerator (`Ctrl+Shift+R`, `Ctrl+Alt+SPACE`, ...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accelerator {
    canonical: String,
}

impl Accelerator {
    pub fn as_str(&self) -> &str {
        &self.canonical
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Super,
}

impl Modifier {
    const ORDER: [Self; 4] = [Self::Ctrl, Self::Alt, Self::Shift, Self::Super];

    fn label(self) -> &'static str {
        match self {
            Self::Ctrl => "Ctrl",
            Self::Alt => "Alt",
            Self::Shift => "Shift",
            Self::Super => "Super",
        }
    }
}

fn canonical_key(token: &str) -> String {
    let upper = token.to_ascii_uppercase();
    if upper.chars().count() == 1 {
        return upper;
    }
    let mut chars = upper.chars();
    match chars.next() {
        Some(first) => format!("{first}{}", chars.as_str().to_ascii_lowercase()),
        None => upper,
    }
}

fn parse_modifier(token: &str) -> Option<Modifier> {
    match token.to_ascii_lowercase().as_str() {
        "ctrl" | "control" | "cmdorctrl" | "cmdorcontrol" | "commandorcontrol"
        | "commandorctrl" => Some(Modifier::Ctrl),
        "alt" | "option" => Some(Modifier::Alt),
        "shift" => Some(Modifier::Shift),
        "super" | "meta" | "cmd" | "command" | "win" | "windows" => Some(Modifier::Super),
        _ => None,
    }
}

/// Validates and canonicalizes a user-supplied accelerator.
///
/// The grammar matches `tauri-plugin-global-shortcut`: modifiers first, then a
/// single key, `+` separated, case-insensitive. Aliases are normalized so that
/// `"shift+ctrl+r"` and `"Ctrl+Shift+R"` are the same shortcut. Key names that
/// are not real keys are rejected later by the plugin at registration time (and
/// surface as a runtime error without dropping the previous shortcut).
pub fn parse_accelerator(input: &str) -> Result<Accelerator, AcceleratorError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AcceleratorError::Empty);
    }

    let mut modifiers: Vec<Modifier> = Vec::new();
    let mut key: Option<String> = None;

    for raw in trimmed.split('+') {
        let token = raw.trim();
        if token.is_empty() {
            return Err(AcceleratorError::EmptyToken);
        }

        if let Some(modifier) = parse_modifier(token) {
            if key.is_some() {
                return Err(AcceleratorError::ModifierAfterKey);
            }
            if modifiers.contains(&modifier) {
                return Err(AcceleratorError::DuplicateModifier);
            }
            modifiers.push(modifier);
        } else {
            if key.is_some() {
                return Err(AcceleratorError::MultipleKeys);
            }
            key = Some(canonical_key(token));
        }
    }

    let key = key.ok_or(AcceleratorError::MissingKey)?;
    if modifiers.is_empty() {
        return Err(AcceleratorError::MissingModifier);
    }

    let mut parts: Vec<&str> = Modifier::ORDER
        .iter()
        .filter(|modifier| modifiers.contains(modifier))
        .map(|modifier| modifier.label())
        .collect();
    parts.push(&key);

    Ok(Accelerator {
        canonical: parts.join("+"),
    })
}

/// Persisted (in-memory) shortcut configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registry {
    enabled: bool,
    configured: Option<String>,
    active: Option<String>,
}

impl Registry {
    pub fn status(&self) -> Status {
        Status {
            enabled: self.enabled,
            accelerator: self.active.clone().or_else(|| self.configured.clone()),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn active(&self) -> Option<&str> {
        self.active.as_deref()
    }

    pub fn configured(&self) -> Option<&str> {
        self.configured.as_deref()
    }
}

/// Public view of the module state.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "record-shortcut", derive(serde::Serialize))]
pub struct Status {
    pub enabled: bool,
    pub accelerator: Option<String>,
}

/// OS registration primitive; implemented by the Tauri adapter and by fakes in
/// tests so the transactional logic can be verified without an event loop.
pub trait ShortcutBackend {
    fn register(&mut self, accelerator: &str) -> Result<(), String>;
    fn unregister(&mut self, accelerator: &str) -> Result<(), String>;
    fn is_registered(&self, accelerator: &str) -> bool;
}

/// Result of a successful state transition. `warning` reports a degraded but
/// usable state (for example an old shortcut the OS refused to release).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub registry: Registry,
    pub warning: Option<String>,
}

/// A rejected configuration change. `registry` and the OS registration are left
/// untouched for every variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyError {
    InvalidAccelerator(AcceleratorError),
    MissingAccelerator,
    Register(String),
    UnregisterActive(String),
    UnregisterPrevious { message: String, rolled_back: bool },
}

impl fmt::Display for ApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAccelerator(err) => write!(f, "invalid shortcut: {err}"),
            Self::MissingAccelerator => f.write_str("enable requires a shortcut"),
            Self::Register(message) => write!(f, "shortcut is unavailable: {message}"),
            Self::UnregisterActive(message) => {
                write!(f, "could not disable the shortcut: {message}")
            }
            Self::UnregisterPrevious { message, .. } => {
                write!(f, "could not release the previous shortcut: {message}")
            }
        }
    }
}

/// Applies a configuration change transactionally.
///
/// The new accelerator is registered before the previous one is released, so a
/// failed registration (invalid key, OS conflict) leaves the previous shortcut
/// registered and working. Returns the next registry state plus an optional
/// warning on success.
pub fn apply<B: ShortcutBackend>(
    current: &Registry,
    backend: &mut B,
    enabled: bool,
    requested: Option<&str>,
) -> Result<Outcome, ApplyError> {
    if !enabled {
        if let Some(active) = current.active.as_deref() {
            backend
                .unregister(active)
                .map_err(ApplyError::UnregisterActive)?;
        }
        let mut registry = current.clone();
        registry.enabled = false;
        registry.active = None;
        return Ok(Outcome {
            registry,
            warning: None,
        });
    }

    let accelerator = match requested {
        Some(raw) => {
            parse_accelerator(raw)
                .map_err(ApplyError::InvalidAccelerator)?
                .canonical
        }
        None => current
            .configured
            .clone()
            .ok_or(ApplyError::MissingAccelerator)?,
    };

    if current.enabled && current.active.as_deref() == Some(accelerator.as_str()) {
        return Ok(Outcome {
            registry: current.clone(),
            warning: None,
        });
    }

    // Register first: a conflict or an unknown key must not cost the working
    // shortcut that is still registered.
    backend
        .register(&accelerator)
        .map_err(ApplyError::Register)?;

    let mut warning = None;
    let previous = current.active.clone().filter(|old| old != &accelerator);
    if let Some(previous) = previous {
        if let Err(message) = backend.unregister(&previous) {
            if backend.is_registered(&previous) {
                match backend.unregister(&accelerator) {
                    Ok(()) => {
                        return Err(ApplyError::UnregisterPrevious {
                            message,
                            rolled_back: true,
                        });
                    }
                    Err(rollback_error) => {
                        warning = Some(format!(
                            "previous shortcut {previous} could not be released ({message}) and rollback failed ({rollback_error})"
                        ));
                    }
                }
            }
        }
    }

    let mut registry = current.clone();
    registry.enabled = true;
    registry.configured = Some(accelerator.clone());
    registry.active = Some(accelerator);
    Ok(Outcome { registry, warning })
}

#[cfg(all(feature = "record-shortcut", windows))]
pub(crate) mod platform {
    use std::sync::{Mutex, MutexGuard};

    use tauri::{AppHandle, Emitter, Manager, State};
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

    use super::{EVENT_NAME, Edge, Registry, ReleaseGate, ShortcutBackend, Status, apply};

    /// Managed Tauri state. Construct with [`RecordShortcutState::new`] and
    /// register with `app.manage(...)` during setup.
    #[derive(Default)]
    pub struct RecordShortcutState {
        operation: Mutex<()>,
        registry: Mutex<Registry>,
    }

    impl RecordShortcutState {
        pub fn new() -> Self {
            Self::default()
        }

        fn status(&self) -> Status {
            lock(&self.registry).status()
        }
    }

    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    struct PluginBackend<'a> {
        app: &'a AppHandle,
    }

    impl ShortcutBackend for PluginBackend<'_> {
        fn register(&mut self, accelerator: &str) -> Result<(), String> {
            let active_accelerator = accelerator.to_owned();
            let gate = Mutex::new(ReleaseGate::new());
            self.app
                .global_shortcut()
                .on_shortcut(accelerator, move |app, _shortcut, event| {
                    let Some(state) = app.try_state::<RecordShortcutState>() else {
                        return;
                    };
                    // The old chord can deliver a stale event while a rebind is
                    // in flight. Only the committed registration may emit.
                    if lock(&state.registry).active() != Some(active_accelerator.as_str()) {
                        return;
                    }
                    let edge = match event.state {
                        ShortcutState::Pressed => Edge::Pressed,
                        ShortcutState::Released => Edge::Released,
                    };
                    if lock(&gate).observe(edge) {
                        let _ = app.emit_to("main", EVENT_NAME, ());
                    }
                })
                .map_err(|error| error.to_string())
        }

        fn unregister(&mut self, accelerator: &str) -> Result<(), String> {
            self.app
                .global_shortcut()
                .unregister(accelerator)
                .map_err(|error| error.to_string())
        }

        fn is_registered(&self, accelerator: &str) -> bool {
            self.app.global_shortcut().is_registered(accelerator)
        }
    }

    /// Response of [`record_shortcut_set`]. `warning` is set when the new
    /// shortcut works but the previous one could not be fully released.
    #[derive(Debug, serde::Serialize)]
    pub struct RecordShortcutStatus {
        pub enabled: bool,
        pub accelerator: Option<String>,
        pub warning: Option<String>,
    }

    /// Restores persisted shortcut settings on app startup without overwriting
    /// stored user preference on OS conflict.
    pub fn restore_persisted(
        app: &AppHandle,
        state: &RecordShortcutState,
        enabled: bool,
        accelerator: Option<&str>,
    ) -> Result<RecordShortcutStatus, String> {
        let _operation = lock(&state.operation);
        let current = lock(&state.registry).clone();
        let mut backend = PluginBackend { app };
        if !enabled {
            let mut reg = current;
            reg.enabled = false;
            reg.configured = accelerator.map(str::to_string);
            reg.active = None;
            let status = reg.status();
            *lock(&state.registry) = reg;
            return Ok(RecordShortcutStatus {
                enabled: status.enabled,
                accelerator: status.accelerator,
                warning: None,
            });
        }
        let outcome = apply(&current, &mut backend, true, accelerator).map_err(|e| {
            // Keep configured accelerator visible even if OS rejected bind on boot.
            let mut reg = lock(&state.registry);
            reg.configured = accelerator.map(str::to_string);
            reg.enabled = false;
            reg.active = None;
            e.to_string()
        })?;
        let status = outcome.registry.status();
        *lock(&state.registry) = outcome.registry;
        Ok(RecordShortcutStatus {
            enabled: status.enabled,
            accelerator: status.accelerator,
            warning: outcome.warning,
        })
    }

    /// Enables, disables or re-binds the record shortcut atomically.
    ///
    /// `enabled = true` without `accelerator` reuses the last configured
    /// accelerator. Any error leaves the previous registration untouched.
    #[tauri::command]
    // Registration dispatches to the main thread and waits. Tauri must run
    // this command off the UI thread.
    pub async fn record_shortcut_set(
        app: AppHandle,
        state: State<'_, RecordShortcutState>,
        store: State<'_, std::sync::Arc<std::sync::Mutex<crate::storage::Store>>>,
        enabled: bool,
        accelerator: Option<String>,
    ) -> Result<RecordShortcutStatus, String> {
        let _operation = lock(&state.operation);
        let current = lock(&state.registry).clone();
        let mut backend = PluginBackend { app: &app };
        let outcome = apply(&current, &mut backend, enabled, accelerator.as_deref())
            .map_err(|error| error.to_string())?;

        let status = outcome.registry.status();
        *lock(&state.registry) = outcome.registry;

        let persisted = serde_json::json!({
            "enabled": status.enabled,
            "accelerator": status.accelerator,
        })
        .to_string();
        if let Ok(guard) = store.lock() {
            let _ = guard.set_setting("record_shortcut_v1", &persisted);
        }

        Ok(RecordShortcutStatus {
            enabled: status.enabled,
            accelerator: status.accelerator,
            warning: outcome.warning,
        })
    }

    /// Returns the effective state without touching the OS registration.
    #[tauri::command]
    pub fn record_shortcut_status(state: State<'_, RecordShortcutState>) -> Status {
        state.status()
    }

    /// Plugin factory so `lib.rs` stays free of cfg attributes.
    pub fn plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
        tauri_plugin_global_shortcut::Builder::new().build()
    }
}

#[cfg(all(feature = "record-shortcut", not(windows)))]
pub(crate) mod platform {
    use std::sync::{Mutex, MutexGuard};

    use tauri::State;

    use super::{Registry, Status};

    const UNAVAILABLE: &str = "the record shortcut is only available on Windows";

    /// Placeholder state so `lib.rs` wiring is identical on every platform.
    #[derive(Default)]
    pub struct RecordShortcutState {
        registry: Mutex<Registry>,
    }

    impl RecordShortcutState {
        pub fn new() -> Self {
            Self::default()
        }
    }

    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[tauri::command]
    pub fn record_shortcut_set(
        _state: State<'_, RecordShortcutState>,
        _enabled: bool,
        _accelerator: Option<String>,
    ) -> Result<Status, String> {
        Err(UNAVAILABLE.to_string())
    }

    #[tauri::command]
    pub fn record_shortcut_status(state: State<'_, RecordShortcutState>) -> Status {
        lock(&state.registry).status()
    }

    pub fn plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
        tauri::plugin::Builder::new("record-shortcut").build()
    }
}

#[cfg(feature = "record-shortcut")]
pub use platform::{RecordShortcutState, plugin};

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeBackend {
        registered: Vec<String>,
        calls: Vec<(String, String)>,
        fail_register: Option<String>,
        fail_unregister: Option<String>,
        report_registered_after_failed_unregister: bool,
        fail_rollback: bool,
    }

    impl ShortcutBackend for FakeBackend {
        fn register(&mut self, accelerator: &str) -> Result<(), String> {
            self.calls.push(("register".into(), accelerator.into()));
            if self.fail_register.as_deref() == Some(accelerator) {
                return Err("already registered by another application".into());
            }
            if self.registered.iter().any(|item| item == accelerator) {
                return Err("already registered".into());
            }
            self.registered.push(accelerator.to_string());
            Ok(())
        }

        fn unregister(&mut self, accelerator: &str) -> Result<(), String> {
            self.calls.push(("unregister".into(), accelerator.into()));
            if self.fail_rollback && accelerator == "Ctrl+Shift+Space" {
                return Err("rollback refused".into());
            }
            if self.fail_unregister.as_deref() == Some(accelerator) {
                return Err("not registered".into());
            }
            self.registered.retain(|item| item != accelerator);
            Ok(())
        }

        fn is_registered(&self, accelerator: &str) -> bool {
            if self.fail_unregister.as_deref() == Some(accelerator) {
                return self.report_registered_after_failed_unregister;
            }
            self.registered.iter().any(|item| item == accelerator)
        }
    }

    #[test]
    fn parse_accelerator_normalizes_aliases_and_order() {
        let parsed = parse_accelerator(" shift + ctrl + r ").expect("valid accelerator");
        assert_eq!(parsed.as_str(), "Ctrl+Shift+R");
    }

    #[test]
    fn parse_accelerator_maps_windows_and_meta_aliases() {
        let parsed = parse_accelerator("ctrl+win+space").expect("valid accelerator");
        assert_eq!(parsed.as_str(), "Ctrl+Super+Space");
    }

    #[test]
    fn parse_accelerator_rejects_empty() {
        assert_eq!(parse_accelerator("   "), Err(AcceleratorError::Empty));
    }

    #[test]
    fn parse_accelerator_requires_modifier() {
        assert_eq!(
            parse_accelerator("R"),
            Err(AcceleratorError::MissingModifier)
        );
    }

    #[test]
    fn parse_accelerator_requires_key() {
        assert_eq!(
            parse_accelerator("Ctrl+Shift"),
            Err(AcceleratorError::MissingKey)
        );
    }

    #[test]
    fn parse_accelerator_rejects_empty_token() {
        assert_eq!(
            parse_accelerator("Ctrl++R"),
            Err(AcceleratorError::EmptyToken)
        );
    }

    #[test]
    fn parse_accelerator_rejects_modifier_after_key() {
        assert_eq!(
            parse_accelerator("Ctrl+R+Shift"),
            Err(AcceleratorError::ModifierAfterKey)
        );
    }

    #[test]
    fn parse_accelerator_rejects_two_keys() {
        assert_eq!(
            parse_accelerator("Ctrl+R+A"),
            Err(AcceleratorError::MultipleKeys)
        );
    }

    #[test]
    fn parse_accelerator_rejects_duplicate_modifier() {
        assert_eq!(
            parse_accelerator("Ctrl+Ctrl+R"),
            Err(AcceleratorError::DuplicateModifier)
        );
    }

    #[test]
    fn enabling_registers_and_reports() {
        let mut backend = FakeBackend::default();
        let outcome = apply(
            &Registry::default(),
            &mut backend,
            true,
            Some("ctrl+shift+r"),
        )
        .expect("enable");
        assert!(outcome.registry.enabled());
        assert_eq!(outcome.registry.active(), Some("Ctrl+Shift+R"));
        assert_eq!(backend.registered, vec!["Ctrl+Shift+R"]);
        assert!(outcome.warning.is_none());
    }

    #[test]
    fn enabling_twice_is_idempotent() {
        let mut backend = FakeBackend::default();
        let registry = apply(
            &Registry::default(),
            &mut backend,
            true,
            Some("Ctrl+Shift+R"),
        )
        .expect("enable")
        .registry;
        backend.calls.clear();

        let outcome = apply(&registry, &mut backend, true, Some("Ctrl+Shift+R")).expect("again");

        assert_eq!(outcome.registry, registry);
        assert!(backend.calls.is_empty(), "no re-registration expected");
    }

    #[test]
    fn rebinding_registers_new_before_releasing_old() {
        let mut backend = FakeBackend::default();
        let registry = apply(
            &Registry::default(),
            &mut backend,
            true,
            Some("Ctrl+Shift+R"),
        )
        .expect("enable")
        .registry;
        backend.calls.clear();

        let outcome =
            apply(&registry, &mut backend, true, Some("Ctrl+Shift+Space")).expect("rebind");

        assert_eq!(outcome.registry.active(), Some("Ctrl+Shift+Space"));
        assert_eq!(
            backend.calls,
            vec![
                ("register".to_string(), "Ctrl+Shift+Space".to_string()),
                ("unregister".to_string(), "Ctrl+Shift+R".to_string()),
            ]
        );
        assert_eq!(backend.registered, vec!["Ctrl+Shift+Space"]);
    }

    #[test]
    fn failed_registration_keeps_previous_shortcut() {
        let mut backend = FakeBackend::default();
        let registry = apply(
            &Registry::default(),
            &mut backend,
            true,
            Some("Ctrl+Shift+R"),
        )
        .expect("enable")
        .registry;
        backend.fail_register = Some("Ctrl+Shift+Space".into());

        let error = apply(&registry, &mut backend, true, Some("Ctrl+Shift+Space"))
            .expect_err("conflict must fail");

        assert!(matches!(error, ApplyError::Register(_)));
        assert_eq!(registry.active(), Some("Ctrl+Shift+R"));
        assert_eq!(backend.registered, vec!["Ctrl+Shift+R"]);
        assert!(backend.calls.iter().all(|(action, _)| action == "register"));
    }

    #[test]
    fn invalid_accelerator_keeps_previous_shortcut() {
        let mut backend = FakeBackend::default();
        let registry = apply(
            &Registry::default(),
            &mut backend,
            true,
            Some("Ctrl+Shift+R"),
        )
        .expect("enable")
        .registry;
        backend.calls.clear();

        let error = apply(&registry, &mut backend, true, Some("R")).expect_err("no modifier");

        assert_eq!(
            error,
            ApplyError::InvalidAccelerator(AcceleratorError::MissingModifier)
        );
        assert_eq!(registry.active(), Some("Ctrl+Shift+R"));
        assert!(backend.calls.is_empty());
    }

    #[test]
    fn disabling_unregisters_active() {
        let mut backend = FakeBackend::default();
        let registry = apply(
            &Registry::default(),
            &mut backend,
            true,
            Some("Ctrl+Shift+R"),
        )
        .expect("enable")
        .registry;

        let outcome = apply(&registry, &mut backend, false, None).expect("disable");

        assert!(!outcome.registry.enabled());
        assert_eq!(outcome.registry.active(), None);
        assert!(backend.registered.is_empty());
    }

    #[test]
    fn enabling_without_accelerator_is_an_error() {
        let mut backend = FakeBackend::default();
        let error = apply(&Registry::default(), &mut backend, true, None).expect_err("missing");
        assert_eq!(error, ApplyError::MissingAccelerator);
    }

    #[test]
    fn disabling_keeps_last_accelerator_for_next_enable() {
        let mut backend = FakeBackend::default();
        let registry = apply(
            &Registry::default(),
            &mut backend,
            true,
            Some("Ctrl+Shift+R"),
        )
        .expect("enable")
        .registry;
        let registry = apply(&registry, &mut backend, false, None)
            .expect("disable")
            .registry;

        let outcome = apply(&registry, &mut backend, true, None).expect("re-enable");

        assert_eq!(outcome.registry.active(), Some("Ctrl+Shift+R"));
    }

    #[test]
    fn failed_release_rolls_back_to_previous_shortcut() {
        let mut backend = FakeBackend::default();
        let registry = apply(
            &Registry::default(),
            &mut backend,
            true,
            Some("Ctrl+Shift+R"),
        )
        .expect("enable")
        .registry;
        backend.fail_unregister = Some("Ctrl+Shift+R".into());
        backend.report_registered_after_failed_unregister = true;

        let error = apply(&registry, &mut backend, true, Some("Ctrl+Shift+Space"))
            .expect_err("release failure must fail");

        assert_eq!(
            error,
            ApplyError::UnregisterPrevious {
                message: "not registered".into(),
                rolled_back: true,
            }
        );
        assert_eq!(registry.active(), Some("Ctrl+Shift+R"));
        assert_eq!(backend.registered, vec!["Ctrl+Shift+R"]);
    }

    #[test]
    fn failed_release_of_already_gone_shortcut_still_switches() {
        let mut backend = FakeBackend::default();
        let registry = apply(
            &Registry::default(),
            &mut backend,
            true,
            Some("Ctrl+Shift+R"),
        )
        .expect("enable")
        .registry;
        backend.fail_unregister = Some("Ctrl+Shift+R".into());
        backend.report_registered_after_failed_unregister = false;

        let outcome = apply(&registry, &mut backend, true, Some("Ctrl+Shift+Space"))
            .expect("old shortcut already gone");

        assert_eq!(outcome.registry.active(), Some("Ctrl+Shift+Space"));
    }

    #[test]
    fn failed_release_and_rollback_keeps_new_shortcut_and_warns() {
        let mut backend = FakeBackend::default();
        let registry = apply(
            &Registry::default(),
            &mut backend,
            true,
            Some("Ctrl+Shift+R"),
        )
        .expect("enable")
        .registry;
        backend.fail_unregister = Some("Ctrl+Shift+R".into());
        backend.report_registered_after_failed_unregister = true;
        backend.fail_rollback = true;

        let outcome = apply(&registry, &mut backend, true, Some("Ctrl+Shift+Space"))
            .expect("new shortcut works");

        assert_eq!(outcome.registry.active(), Some("Ctrl+Shift+Space"));
        assert!(outcome.warning.is_some());
    }

    #[test]
    fn gate_emits_once_per_press_release() {
        let mut gate = ReleaseGate::new();
        assert!(!gate.observe(Edge::Pressed));
        assert!(gate.observe(Edge::Released));
    }

    #[test]
    fn gate_ignores_release_without_press() {
        let mut gate = ReleaseGate::new();
        assert!(!gate.observe(Edge::Released));
    }

    #[test]
    fn gate_ignores_auto_repeat_presses() {
        let mut gate = ReleaseGate::new();
        assert!(!gate.observe(Edge::Pressed));
        assert!(!gate.observe(Edge::Pressed));
        assert!(!gate.observe(Edge::Pressed));
        assert!(gate.observe(Edge::Released));
        assert!(!gate.observe(Edge::Released));
    }

    #[test]
    fn gate_rearms_after_fire() {
        let mut gate = ReleaseGate::new();
        assert!(!gate.observe(Edge::Pressed));
        assert!(gate.observe(Edge::Released));
        assert!(!gate.observe(Edge::Pressed));
        assert!(gate.observe(Edge::Released));
    }
}
