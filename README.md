# Etudition

楽譜に合わせてピアノを弾くと、音程、タイミング、音の長さを採点する、Windows 用の練習アプリです。
1人で使うための PoC（概念実証）として作っています。

**開発中です。導入ファイルはまだ配っていません。本物の鍵盤での確かめもまだ済んでいません。**

## できること

- MusicXML の楽譜（`.mxl`、`.musicxml`、`.xml`）を開きます。
- クリックに合わせて弾くと、繰り返しに沿って楽譜の上のカーソルが進みます。
- 弾き終わると、3つの項目の点数と合否、誤りのある小節と音を表示します。
  合否は音程と音の長さで決めます。タイミングは、機器の遅れの補正がまだないため、点数だけを出します。
- 弾く範囲を小節の番号で選べます。誤りの割合が大きい小節だけを練習することもできます。
- 途中で止まった回は採点しません。止まった小節から始め直せます。
- 回ごとに、結果と演奏の MIDI をこの PC の中に保存します。

くわしくは [CHANGELOG.md](CHANGELOG.md) を見てください。

## 必要なもの

- Windows 11（ほかの版では確かめていません）
- Microsoft Edge WebView2 ランタイム（アプリには入っていません）
- PC につながる MIDI の鍵盤
- 音声の出力先（クリックを鳴らします）

## 使い方

1. 「楽譜を開く」を押すか、楽譜のファイルを窓にドロップします。
2. テンポを決めます。一部だけを練習するときは、範囲の小節も選びます。
3. 「練習を始める」を押します。5 秒の構える間と 1 小節の前カウントのあとに弾き始めます。
4. 結果を見ます。「振り返る」で、誤りを1つずつたどれます。

| キー | 操作 |
|---|---|
| Space | 練習を始める、もう一度 |
| Esc | 練習を止める |
| ↑、↓ | テンポを変える |
| → | 結果から振り返りへ |
| ←、→ | 振り返りで、前と次の誤りへ |
| Ctrl+O | 楽譜を開く |

## 記録の場所

`%APPDATA%\io.github.k1wtnb.etudition\runs` に、1 回ごとのフォルダーを作ります。

| ファイル | 中身 |
|---|---|
| `result.json` | 点数、合否、受けた MIDI のメッセージ、クリックの時刻 |
| `performance.mid` | 演奏の MIDI |

## 開発

Rust、Tauri、Svelte で作っています。必要な版は [rust-toolchain.toml](rust-toolchain.toml)、[app/ui/package.json](app/ui/package.json)、[.devcontainer/Dockerfile](.devcontainer/Dockerfile) に書いています。

| フォルダー | 中身 |
|---|---|
| `crates/core` | 楽譜の読み込みと採点 |
| `crates/engine` | MIDI の入力、クリック、記録 |
| `crates/cli` | 確かめ用のコマンド |
| `app/src-tauri` | アプリの本体 |
| `app/ui` | 画面 |

Windows でアプリを動かすとき：

```powershell
cd app/ui
pnpm.cmd install --frozen-lockfile
pnpm.cmd tauri dev
```

すべての検査は、Dev Container の中で実行します。

```bash
./scripts/check-container.sh
```

## ライセンス

このリポジトリのライセンスはまだ決めていません。
使っている第三者の部品のライセンス表示は、`scripts/third_party_notices.py` で作ります。
