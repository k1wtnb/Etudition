"""配布物に同梱するライセンス表示（THIRD-PARTY-NOTICES.txt）を作る（下書き。M-Release で使う）。

対象は、実行ファイルに入る部品だけとする。
- Rust：`cargo tree -e normal,no-proc-macro` で出る、Windows 向けの etudition-app の依存
  （手続きマクロとビルドだけの依存は実行ファイルに入らないので外す）。
- 画面：`pnpm licenses list --prod` で出る、配布物に入る npm の依存。

各部品のフォルダーにある LICENSE、COPYING、NOTICE などのファイルの中身を、そのまま並べる。
ライセンスのファイルがない部品は、最後に一覧にする（人間が中身を確かめる）。

これは依存の一覧から作る候補の下書きで、配布物にそのまま入れられる完全な表示ではない。
既知の漏れ：画面に組み込まれる svelte の実行部分（package.json では開発の依存なので `--prod` に出ない）。
探すのは各部品のフォルダーの直下だけ。

使い方（リポジトリのルートで。Python 3.10 以上、標準ライブラリだけ）：
    python scripts/third_party_notices.py <出力のファイル>
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-msvc"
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
    return out


def read_texts(c: Component) -> None:
    """部品のフォルダーにあるライセンスのファイルを読む。"""
    if c.folder is None or not c.folder.is_dir():
        return
    for f in sorted(c.folder.iterdir()):
        if f.is_file() and LICENSE_FILE.match(f.name):
            c.texts.append(
                (f.name, f.read_text(encoding="utf-8", errors="replace").strip())
            )


def write(components: list[Component], dest: Path) -> list[Component]:
    """表示のファイルを書き、ライセンスのファイルがない部品を返す。"""
    missing = [c for c in components if not c.texts]
    lines = [
        "Etudition が使っている第三者の部品と、そのライセンス",
        "",
        "この配布物には、次の部品が含まれます。各部品の著作権表示とライセンスの全文を、部品ごとに載せます。",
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
    components = sorted(
        rust_components() + npm_components(),
        key=lambda c: (c.kind, c.name.lower(), c.version),
    )
    for c in components:
        read_texts(c)
    missing = write(components, Path(sys.argv[1]))
    rust = sum(c.kind == "Rust" for c in components)
    print(f"部品 {len(components)} 件（Rust {rust}、npm {len(components) - rust}）")
    print(f"ライセンスのファイルがないもの {len(missing)} 件")
    for c in missing:
        print(f"  {c.kind} {c.name} {c.version}：{c.license}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
