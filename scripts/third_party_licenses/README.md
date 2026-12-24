# 部品の中にライセンスのファイルがないものの、ライセンスの文

`scripts/third_party_notices.py` が、部品のフォルダーにライセンスのファイルを見つけられなかったときに使います。
フォルダーの名前は `<部品の名前>-<版>` です。npm の `isarray` 1.0.0 は、ここには写さず、生成するときにパッケージの README.md の「License」の節を読みます。NSIS 3.13 も写さず、Tauri の CLI が取得した NSIS の `COPYING` を読みます。中身は、元の文を改変せずに写しています（取った日：とくに書かないものは 2026-12-06）。

| 部品 | 取った元 |
|---|---|
| `alloc-stdlib` 0.3.0 | dropbox/rust-alloc-no-stdlib の `LICENSE`（コミット 0a81fd6928ea3b33c8cd484aa4575d50ffb98012。crate の `.cargo_vcs_info.json` の値） |
| `dasp_sample` 0.11.0 | RustAudio/sample の `LICENSE-MIT` と `LICENSE-APACHE`（コミット 97c3bb9b2363c0b46ac1633858bf1054fd02a980。同上） |
| `midly` 0.5.3 | negamartin/midly の `LICENSE`（コミット 816cb2a585b4d5d1fd7aeb0cb35668f21dc00869。同上） |
| `ts-rs` 12.0.1 | Aleph-Alpha/ts-rs の `LICENSE`（コミット 7182ad8289596097235406b715fa04506443b4ad。同上） |
| `webview2-com` 0.39.1、`webview2-com-sys` 0.39.1 | wravery/webview2-rs の `LICENSE`（コミット edc2caf886175ccaebe86078c9cfe1ae2a187328。同上） |
| `Microsoft.Web.WebView2` 1.0.3800.47（`webview2-com-sys` 0.39.1 が取り込む WebView2 SDK のローダー） | https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47/License （パッケージの `LICENSE.txt` を表示したもの。取った日：2026-12-12）。版は、wravery/webview2-rs のコミット edc2caf886175ccaebe86078c9cfe1ae2a187328 の `crates/update-bindings/src/main.rs` の `WEBVIEW2_VERSION`（この版のパッケージから `WebView2LoaderStatic.lib` を写す）と、crate に同梱の `WebView2Loader.dll` の版による |
| `nsis_tauri_utils` 0.5.3（導入ファイルに入る DLL） | tauri-apps/nsis-tauri-utils の `LICENSE_MIT` と `LICENSE_APACHE-2.0`（タグ `nsis_tauri_utils-v0.5.3`、コミット 13d9edd27b69310e108d6fbd49f90992f8a05390。取った日：2026-12-24）。DLL に組み込まれる `semver` と `windows-sys` は、アプリの部品として同じ表示に載る |
