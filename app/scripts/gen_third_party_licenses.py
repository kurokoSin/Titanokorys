#!/usr/bin/env python3
"""配布版に入る Rust クレートのライセンス一覧(リポジトリ直下の THIRD_PARTY_LICENSES.md)を作る。

標準ライブラリだけを使う(Python 3)。使い方(app/ で動かさなくてよい):

    python3 app/scripts/gen_third_party_licenses.py

- クレートの一覧: Linux と Windows の両方の目標で `cargo tree -e normal` を取り、和集合にする
  (Windows だけに入るクレートも漏らさないため)。ビルドだけに使う proc-macro も含む(安全側)。
  Titanokorys 自身(パスのクレート)は外す。
- ライセンス文: cargo が取ってきたソース(~/.cargo/registry/src/*/<名前>-<版>/)の、LICENSE・COPYING・NOTICE などの
  ファイル。同じ文は 1 つにまとめ、どのクレートの文かを書く。ファイルの無いクレートは SPDX 表記だけを書く。
- 出力に絶対パス(/home など)は書かない。書いたら止まる。
- tauri.conf.json の bundle.resources で、この出力を配布版に入れる。
"""

import hashlib
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Optional

APP_DIR = Path(__file__).resolve().parent.parent
REPO_DIR = APP_DIR.parent
OUT = REPO_DIR / "THIRD_PARTY_LICENSES.md"
TARGETS = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]
OWN_CRATES = {"titanokorys", "titanokorys_core"}

# cargo tree の行: "<名前> v<版> [(<出どころ>)] <ライセンス>"。出どころは、パス・git のときだけ付く。
LINE = re.compile(r"^(\S+) v(\S+)(?: (\((?:/|[A-Za-z]:\\|https?://|git\+)[^)]*\)))?(?: (.*))?$")
LICENSE_FILE = re.compile(r"^(licen[cs]e|copying|unlicen[cs]e|notice)", re.IGNORECASE)


def cargo_home() -> Path:
    return Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo")


PROC_MACRO = "(proc-macro)"


def crates_in_targets() -> dict:
    """(名前, 版) → (SPDX 表記(無ければ空文字), proc-macro かどうか)。"""
    found = {}
    for target in TARGETS:
        cmd = ["cargo", "tree", "--locked", "-p", "titanokorys", "-e", "normal", "--prefix", "none",
               "-f", "{p} {l}", "--target", target]
        out = subprocess.run(cmd, cwd=APP_DIR, capture_output=True, text=True, check=True).stdout
        for raw in out.splitlines():
            line = raw.strip()
            if not line:
                continue
            m = LINE.match(line)
            if not m:
                sys.exit(f"cargo tree の行を読めません: {line!r}")
            name, version, source, license_expr = m.group(1), m.group(2), m.group(3), (m.group(4) or "").strip()
            if name in OWN_CRATES:
                continue
            if source is not None:
                # 自分のクレート以外のパス・git のクレートは無い想定。出てきたら、ライセンス文の取り方を決め直す
                sys.exit(f"パス・git のクレートが依存にあります: {name} {version}(ライセンス文の取り方を決めてください)")
            # cargo tree は、同じクレートを 2 度目以降に出すとき末尾に " (*)" を付ける。外す
            license_expr = license_expr.removesuffix(" (*)").strip()
            is_proc_macro = license_expr.startswith(PROC_MACRO)
            if is_proc_macro:
                license_expr = license_expr[len(PROC_MACRO):].strip()
            key = (name, version)
            old_expr, old_pm = found.get(key, ("", True))
            # 2 つの目標で同じクレートを見つけたら、SPDX が取れている方・ビルド時専用でない方を取る
            found[key] = (license_expr or old_expr, is_proc_macro and old_pm)
    return found


def license_dirs(name: str, version: str) -> Optional[Path]:
    for src in sorted((cargo_home() / "registry" / "src").glob("*")):
        d = src / f"{name}-{version}"
        if d.is_dir():
            return d
    return None


def license_texts(d: Path) -> list:
    """(ファイル名, 文)の一覧。ファイル名は並べ替えて、決まった順にする。"""
    texts = []
    for p in sorted(d.iterdir(), key=lambda x: x.name):
        if p.is_file() and LICENSE_FILE.match(p.name):
            raw = p.read_bytes().decode("utf-8", errors="replace")
            text = raw.replace("\r\n", "\n").replace("\r", "\n").strip("\n")
            texts.append((p.name, text))
    return texts


def fence_for(text: str) -> str:
    """本文の中のバッククォートより長い囲みを選ぶ(本文を壊さないため)。"""
    longest = max((len(m.group(0)) for m in re.finditer(r"`+", text)), default=0)
    return "`" * max(3, longest + 1)


def main() -> None:
    crates = crates_in_targets()
    rows = []          # (名前, 版, SPDX, 文の番号の一覧, 注)
    texts = {}         # 文の sha256 → (番号, 文, [クレート名 版])
    order = []
    for (name, version) in sorted(crates):
        spdx, proc_macro = crates[(name, version)]
        d = license_dirs(name, version)
        notes = ["ビルド時だけに使う proc-macro(配布物には入らない。安全側で載せる)"] if proc_macro else []
        refs = []
        if d is None:
            notes.append("ソースが見つかりません(cargo fetch を実行してから作り直してください)")
        else:
            found = license_texts(d)
            if not found:
                notes.append("ライセンス文のファイルがクレートに無い(SPDX 表記のみ)")
            for fname, text in found:
                digest = hashlib.sha256(text.encode("utf-8")).hexdigest()
                if digest not in texts:
                    texts[digest] = [len(texts) + 1, text, []]
                    order.append(digest)
                entry = texts[digest]
                label = f"{name} {version}"
                if label not in entry[2]:
                    entry[2].append(label)
                if entry[0] not in refs:
                    refs.append(entry[0])
        if not spdx:
            notes.append("Cargo.toml に SPDX 表記が無い")
        rows.append((name, version, spdx or "(不明)", refs, "; ".join(notes)))

    lines = []
    add = lines.append
    add("# サードパーティのライセンス一覧(配布版)")
    add("")
    add("このファイルは `python3 app/scripts/gen_third_party_licenses.py` で作ります。直接編集しないでください。")
    add("")
    add("配布版(Linux・Windows)に入る Rust のクレート(ビルドだけに使うものを含む)と、そのライセンスです。")
    add("ライセンス文は、クレートに入っていたファイルをそのまま載せています。同じ文は 1 つにまとめ、どのクレートの文かを書いています。")
    add("ONNX Runtime と OCR のモデルのライセンスは、THIRD_PARTY_NOTICES.md と、配布版の resources の中の文にあります。")
    add("")
    add(f"クレート数: {len(rows)}。ライセンス文: {len(order)} 種。")
    add("")
    add("## クレート一覧")
    add("")
    add("| クレート | 版 | ライセンス(SPDX) | ライセンス文 | 注 |")
    add("|---|---|---|---|---|")
    for name, version, spdx, refs, note in rows:
        ref_text = ", ".join(f"文{r}" for r in refs) if refs else "—"
        cells = [name, version, spdx.replace("|", "\\|"), ref_text, note.replace("|", "\\|") or ""]
        add("| " + " | ".join(cells) + " |")
    add("")
    add("## ライセンス文")
    for digest in order:
        num, text, users = texts[digest]
        add("")
        add(f"### 文{num}")
        add("")
        add(f"使っているクレート({len(users)}): " + ", ".join(users))
        add("")
        fence = fence_for(text)
        add(fence + "text")
        add(text)
        add(fence)
    add("")

    content = "\n".join(lines)
    home = str(Path.home())
    if "/home/" in content or (home and home in content):
        sys.exit("出力に絶対パスが入りました。作り直せません(確かめてください)")
    OUT.write_text(content, encoding="utf-8")
    print(f"書きました: {OUT.name}(クレート {len(rows)}、ライセンス文 {len(order)} 種)")


if __name__ == "__main__":
    main()
