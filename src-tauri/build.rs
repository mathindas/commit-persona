#[cfg(not(feature = "desktop"))]
fn main() {}
#[cfg(feature = "desktop")]
fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "load_library",
        "github_login",
        "cancel_login",
        "add_folder",
        "save_profile",
        "remove_profile",
        "forget_repo",
        "refresh",
        "preview",
        "apply",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).unwrap()
}
