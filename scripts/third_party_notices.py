"""配布物に同梱するライセンス表示（THIRD-PARTY-NOTICES.txt）を作る（下書き。M-Release で使う）。

対象は、実行ファイルに入る部品だけとする。
- Rust：`cargo tree -e normal,no-proc-macro` で出る、Windows 向けの etudition-app の依存
  （手続きマクロとビルドだけの依存は実行ファイルに入らないので外す）。
- 画面：`pnpm licenses list --prod` で出る、配布物に入る npm の依存と、
  開発の依存だが画面に組み込まれるもの（`BUNDLED_DEV`。svelte の実行部分）。
- crate が実行ファイルに取り込む、crate ではない部品（`EMBEDDED`）。
  `webview2-com-sys` が MSVC で静的にリンクする、Microsoft の WebView2 SDK のローダー
  （`WebView2LoaderStatic`）。SDK の版は、crate の上流の生成ツールが取る版（同梱の DLL の版と同じ）。
- 導入ファイルに入る部品（`INSTALLER`）。Tauri の CLI が取得する NSIS と `nsis_tauri_utils`。
  NSIS の文は、Tauri の置き場所の `COPYING` を読む（作者の連絡先が入るため、リポジトリには写さない）。

各部品のフォルダーにある LICENSE、COPYING、NOTICE などのファイルの中身を、そのまま並べる。
部品の中にないときは `scripts/third_party_licenses/<名前>-<版>/` のファイルを使う（取った元はその README.md）。
それもないときは、部品の README.md の「License」の節を使う（isarray。上流の文をリポジトリに写さずに済む）。
どれにもない部品は、最後に一覧にする（人間が中身を確かめる）。

これは依存の一覧から作る候補の下書きで、配布物にそのまま入れられる完全な表示ではない。
探すのは各部品のフォルダーの直下だけ。

使い方（リポジトリのルートで。Python 3.10 以上、標準ライブラリだけ）：
    python scripts/third_party_notices.py <出力のファイル>
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-msvc"
SUPPLEMENT = ROOT / "scripts" / "third_party_licenses"
# 開発の依存だが、画面の配布物に組み込まれる npm の部品
BUNDLED_DEV = ["svelte"]
# crate が実行ファイルに取り込む、crate ではない部品：
# （取り込む crate、その crate の版、部品の名前、部品の版、ライセンス）。
# crate の版が変わったら、部品の版とライセンスの文を確かめ直す。
EMBEDDED = [
    (
        "webview2-com-sys",
        "0.39.1",
        "Microsoft.Web.WebView2",
        "1.0.3800.47",
        "Microsoft の BSD 3 条項型の文（下に載せる）",
    ),
]
# 導入ファイル（NSIS）に入る部品。版は、この版の Tauri の CLI が取得するもの。
# CLI の版が変わったら、部品の版とライセンスの文を確かめ直す。
TAURI_CLI = "2.12.6"
INSTALLER = [
    (
        "NSIS",
        "3.13",
        "zlib/libpng（圧縮も zlib。下の文にある bzip2 と LZMA の部分は、"
        "この導入ファイルには入っていない）",
    ),
    ("nsis_tauri_utils", "0.5.3", "MIT OR Apache-2.0"),
]
NSIS_FOLDER = Path(os.environ.get("LOCALAPPDATA", "")) / "tauri" / "NSIS"
LICENSE_FILE = re.compile(r"^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT)", re.IGNORECASE)


@dataclass
class Component:
    """配布物に入る部品 1 つ。"""

    kind: str
    name: str
    version: str
    license: str
    folder: Path | None
    texts: list[tuple[str, str]] = field(default_factory=list)


def run(args: list[str]) -> str:
    """コマンドを実行し、標準出力を返す。失敗したら止める。"""
    return subprocess.run(
        args, cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8"
    ).stdout


def rust_components() -> list[Component]:
    """Windows 向けの etudition-app の実行ファイルに入る crate。"""
    tree = run(
        [
            "cargo",
            "tree",
            "-p",
            "etudition-app",
            "--target",
            TARGET,
            "-e",
            "normal,no-proc-macro",
            "--prefix",
            "none",
            "-f",
            "{p}",
        ]
    )
    wanted: set[tuple[str, str]] = set()
    for line in tree.splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[1].startswith("v"):
            wanted.add((parts[0], parts[1][1:]))
    meta = json.loads(
        run(["cargo", "metadata", "--format-version", "1", "--filter-platform", TARGET])
    )
    workspace = set(meta["workspace_members"])
    out = []
    for p in meta["packages"]:
        if p["id"] in workspace or (p["name"], p["version"]) not in wanted:
            continue
        out.append(
            Component(
                "Rust",
                p["name"],
                p["version"],
                p.get("license") or "(記載なし)",
                Path(p["manifest_path"]).parent,
            )
        )
    return out


def npm_components() -> list[Component]:
    """画面の配布物に入る npm の依存。"""
    pnpm = "pnpm.cmd" if sys.platform == "win32" else "pnpm"
    data = json.loads(
        run([pnpm, "-C", "app/ui", "licenses", "list", "--prod", "--json"])
    )
    out = []
    for lic, pkgs in data.items():
        for p in pkgs:
            for version, path in zip(p["versions"], p["paths"]):
                out.append(Component("npm", p["name"], version, lic, Path(path)))
    for name in BUNDLED_DEV:
        folder = ROOT / "app" / "ui" / "node_modules" / name
        meta = json.loads((folder / "package.json").read_text(encoding="utf-8"))
        out.append(
            Component(
                "npm", name, meta["version"], meta.get("license", "(記載なし)"), folder
            )
        )
    return out


def embedded_components(rust: list[Component]) -> list[Component]:
    """crate が実行ファイルに取り込む、crate ではない部品。crate の版が違えば止める。"""
    versions = {c.name: c.version for c in rust}
    out = []
    for crate, crate_version, name, version, lic in EMBEDDED:
        if crate not in versions:
            continue
        if versions[crate] != crate_version:
            sys.exit(
                f"{crate} が {versions[crate]} になった。{name} の版とライセンスを確かめ、"
                "EMBEDDED を直す"
            )
        out.append(Component(f"{crate} が取り込む", name, version, lic, None))
    return out


def installer_components() -> list[Component]:
    """導入ファイルに入る部品。Tauri の CLI の版か圧縮の設定が違えば止める。"""
    package = json.loads((ROOT / "app/ui/package.json").read_text(encoding="utf-8"))
    cli = package["devDependencies"]["@tauri-apps/cli"]
    if cli != TAURI_CLI:
        sys.exit(
            f"@tauri-apps/cli が {cli} になった。導入ファイルに入る部品の版とライセンスを確かめ、"
            "TAURI_CLI と INSTALLER を直す"
        )
    release = json.loads(
        (ROOT / "app/src-tauri/tauri.release.conf.json").read_text(encoding="utf-8")
    )
    if release["bundle"]["windows"].get("nsis", {}).get("compression") != "zlib":
        sys.exit(
            "導入ファイルの圧縮が zlib ではない（既定の LZMA の部分は CPL 1.0 で、"
            "許可したライセンスにない）。tauri.release.conf.json を直す"
        )
    makensis = NSIS_FOLDER / "makensis.exe"
    if not makensis.is_file() or not (NSIS_FOLDER / "COPYING").is_file():
        sys.exit(
            f"{NSIS_FOLDER} に makensis.exe か COPYING がない。このフォルダーがあれば"
            "名前を変えて退避し、表示のファイルを空で置いて導入ファイルを1回作ると、"
            "Tauri が NSIS を取得する。その後にやり直す"
        )
    found = subprocess.run(
        [str(makensis), "-VERSION"], capture_output=True, text=True, check=True
    ).stdout.strip()
    if found != f"v{INSTALLER[0][1]}":
        sys.exit(
            f"NSIS の版が {found}（この版の Tauri が取得するのは {INSTALLER[0][1]}）。"
            f"{NSIS_FOLDER} の名前を変えて退避し、表示のファイルを空で置いて"
            "導入ファイルを1回作ると、取り直す。その後にやり直す"
        )
    return [
        Component(
            "導入ファイル", name, version, lic, NSIS_FOLDER if name == "NSIS" else None
        )
        for name, version, lic in INSTALLER
    ]


def read_texts(c: Component) -> None:
    """部品のフォルダーにあるライセンスのファイルを読む。なければ補いのフォルダーから読む。"""
    if c.folder is not None and c.folder.is_dir():
        for f in sorted(c.folder.iterdir()):
            if f.is_file() and LICENSE_FILE.match(f.name):
                c.texts.append(
                    (f.name, f.read_text(encoding="utf-8", errors="replace").strip())
                )
    supplement = SUPPLEMENT / f"{c.name}-{c.version}"
    if not c.texts and supplement.is_dir():
        for f in sorted(supplement.iterdir()):
            if f.is_file():
                text = f.read_text(encoding="utf-8", errors="replace").strip()
                c.texts.append(
                    (f"{f.name}（部品の元のリポジトリなどから補った）", text)
                )
    if not c.texts and c.folder is not None:
        section = readme_license(c.folder)
        if section:
            c.texts.append(("README.md の License の節", section))


def readme_license(folder: Path) -> str | None:
    """部品の README.md の「License」の見出しから、同じ深さ以上の次の見出しの前までを返す。"""
    readme = folder / "README.md"
    if not readme.is_file():
        return None
    lines = readme.read_text(encoding="utf-8", errors="replace").splitlines()
    for i, line in enumerate(lines):
        head = re.match(r"^(#+)\s*licen[cs]e\s*$", line.strip(), re.IGNORECASE)
        if not head:
            continue
        body = []
        for rest in lines[i + 1 :]:
            nxt = re.match(r"^(#+)\s", rest)
            if nxt and len(nxt.group(1)) <= len(head.group(1)):
                break
            body.append(rest)
        text = "\n".join(body).strip()
        text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
        return text or None
    return None


def write(components: list[Component], dest: Path) -> list[Component]:
    """表示のファイルを書き、ライセンスのファイルがない部品を返す。"""
    missing = [c for c in components if not c.texts]
    lines = [
        "Etudition が使っている第三者の部品と、そのライセンス",
        "",
        "この配布物には、次の部品が含まれます。部品ごとに、集めた著作権表示とライセンスの文を載せます。",
        "",
    ]
    for c in components:
        lines += [
            "=" * 78,
            f"{c.name} {c.version}（{c.kind}）",
            f"ライセンス：{c.license}",
            "",
        ]
        for name, text in c.texts:
            lines += [f"--- {name} ---", text, ""]
    if missing:
        lines += [
            "=" * 78,
            "ライセンスのファイルが部品の中にないもの（記載のライセンスだけ）",
            "",
        ]
        lines += [f"- {c.name} {c.version}（{c.kind}）：{c.license}" for c in missing]
    dest.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    return missing


def main() -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    rust = rust_components()
    components = sorted(
        rust
        + embedded_components(rust)
        + npm_components()
        + installer_components(),
        key=lambda c: (c.kind, c.name.lower(), c.version),
    )
    for c in components:
        read_texts(c)
    missing = write(components, Path(sys.argv[1]))
    kinds: dict[str, int] = {}
    for c in components:
        kinds[c.kind] = kinds.get(c.kind, 0) + 1
    detail = "、".join(f"{k} {n}" for k, n in kinds.items())
    print(f"部品 {len(components)} 件（{detail}）")
    print(f"ライセンスのファイルがないもの {len(missing)} 件")
    for c in missing:
        print(f"  {c.kind} {c.name} {c.version}：{c.license}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
