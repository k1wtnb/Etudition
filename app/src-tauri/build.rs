fn main() {
    // マニフェストは下の windows_manifest で埋め込むので、tauri_build には埋め込ませない
    let windows = tauri_build::WindowsAttributes::new_without_app_manifest();
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("tauri_build が失敗した");
    windows_manifest();
}

/// Windows（MSVC）で、アプリとテストの両方の実行ファイルに、Common Controls 6 を使う宣言（マニフェスト）を埋め込む。
///
/// `tauri_build` の既定は、この宣言を普通の実行ファイル（bin）にだけ埋め込む。ファイルの選択の窓の部品は
/// Common Controls 6 にしかない `TaskDialogIndirect` を使うので、宣言のないテストの実行ファイルは
/// 起動の時点で止まっていた（STATUS_ENTRYPOINT_NOT_FOUND）。Tauri 自身のテストと同じやり方
/// （tauri 2.12.7 の build.rs の `embed_manifest_for_tests`）で、リンカーに埋め込ませる。
fn windows_manifest() {
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if !(windows && msvc) {
        return;
    }
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("windows-manifest.xml");
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
}
