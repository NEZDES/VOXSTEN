fn main() {
    // Build scripts are compiled for the host, so the built target must come from
    // the environment Cargo provides, never from cfg(target_os) in this file.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    // Tauri codegen is a desktop concern: the Android build is driven by Flutter
    // through the `flutter-bridge` FFI surface and has no Tauri mobile project.
    if target_os == "android" {
        if cfg!(feature = "tauri-shell") {
            println!(
                "cargo:warning=tauri-shell set for Android; use --no-default-features --features flutter-bridge"
            );
        }
        return;
    }

    #[cfg(feature = "tauri-shell")]
    tauri_build::build();
}
