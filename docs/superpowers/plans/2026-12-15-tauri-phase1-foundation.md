# Tauri 版 ① 土台 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 個人のデータを `private/` に分けたリポジトリの形を作り、Rust の土台(DB・マスタ・設定・翻訳)と Tauri の殻を用意して、引き継いだ DB の走行数をアプリの画面に出す。

**Architecture:** `app/` を Cargo のワークスペースにし、ロジックはすべて GUI に依存しないライブラリ `app/core`(crate 名 `titanokorys_core`)に置く(GTK の開発用パッケージ無しでテストできるようにするため。設計書の `app/src-tauri/src/` のモジュールは `app/core/src/` に置く)。`app/src-tauri` は薄い殻で、独自の URL スキーム `app://` で HTML を返す。Python 版は参照用として `python/` に移し、公開しない。

**Tech Stack:** Rust 1.99 / Tauri 2 / rusqlite(bundled)/ minijinja / fluent-bundle / serde / csv / sha1 / unicode-normalization / sys-locale。Python 3.14(既存の `.venv`)。

**設計書:** `docs/superpowers/specs/2026-12-15-tauri-app-design.md`

**設計書からの変更(作業中に分かったこと):**
- `python/` は公開しない(`.gitignore`)。Python のテストに作者の PSN 名が入っているため。⑤ で消すので困らない。
- `CLAUDE.md` は `private/` に移さず、直下のまま `.gitignore`(Claude Code が直下のものだけを読むため)。
- Rust のモジュールは `app/core/src/` に置く(上の Architecture)。

**前提(作者が手で行う):** Task 9 の前に、Tauri の Linux 用の開発パッケージを入れる。
```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

---

## ファイルの地図(この回で作る・動かすもの)

```
Titanokorys/
├─ .gitignore                         (変更) python/ を足す
├─ LICENSE                            (新) MIT
├─ data/stages.csv                    (変更) country_en 列を足す
├─ data/cars.csv                      (そのまま)
├─ data/car_specs.csv                 (新) DB の cars から書き出す
├─ data/stages_ja_estimated.csv       (そのまま)
├─ python/                            (移動・非公開) *.py, templates/, tests/, tools/import_courses.py, tools/export_car_specs.py(新)
├─ private/                           (新・非公開) wrc.db, ocr_cache/, thumbs/, pacenotes.csv, Screenshots/, output/, fixtures/, tools/
├─ app/
│  ├─ Cargo.toml                      (新) ワークスペース
│  ├─ core/Cargo.toml                 (新)
│  ├─ core/src/lib.rs                 (新) モジュールの宣言
│  ├─ core/src/text.rs                (新) norm_key, to_ms
│  ├─ core/src/db.rs                  (新) 表と View(v6)、connect、v5 → v6
│  ├─ core/src/master.rs              (新) stages.csv / cars.csv / car_specs.csv の同期
│  ├─ core/src/settings.rs            (新) settings.json
│  ├─ core/src/i18n.rs                (新) Fluent
│  ├─ core/tests/fixtures/schema_v5.sql (新) v5 の表の定義(データ無し)
│  ├─ ui/locales/ja/main.ftl          (新)
│  ├─ ui/locales/en/main.ftl          (新)
│  ├─ ui/templates/home.html          (新) ① の確認用の 1 画面
│  └─ src-tauri/                      (新) Cargo.toml, build.rs, tauri.conf.json, capabilities/default.json, icons/, src/main.rs
└─ private/tools/migrate_to_tauri.py  (新・非公開)
```

---

### Task 1: 個人のデータを private/ に、Python 版を python/ に移す

**Files:**
- Move: 下の表のとおり
- Modify: `python/db.py:26-30`, `python/wrc_log.py:32-36`, `python/webapp.py:21-23`, `python/tools/import_courses.py:21-28`, `python/tools/import_legacy_csv.py` → `private/tools/`, `python/tests/test_wrc_log.py:13`, `.claude/launch.json`, `.gitignore`

| 元 | 先 |
|---|---|
| `*.py`(charts, db, insights, webapp, wrc_log)、`requirements.txt`、`templates/`、`tests/`(fixtures 以外)、`tools/import_courses.py` | `python/` の下の同じ名前 |
| `tests/fixtures/` | `private/fixtures/` |
| `tools/import_legacy_csv.py` | `private/tools/import_legacy_csv.py` |
| `data/wrc.db`、`data/ocr_cache/`、`data/thumbs/`、`data/pacenotes.csv` | `private/` の直下 |
| `Screenshots/`、`output/` | `private/` の直下 |
| `data/stages.csv`、`data/cars.csv`、`data/stages_ja_estimated.csv` | 動かさない(公開) |

- [ ] **Step 1: 作者の Web アプリ(ポート 5000)が動いていたら止めてもらう必要はない**(ファイルを動かすと次の再起動で新しい場所から動く)。確認用のプレビュー(webapp-check)が動いていれば止める。

- [ ] **Step 2: ファイルを動かす**

```bash
cd <リポジトリ>
mkdir -p python/tools private/tools
mv charts.py db.py insights.py webapp.py wrc_log.py requirements.txt templates python/
mv tests python/tests
mv python/tests/fixtures private/fixtures
mv tools/import_courses.py python/tools/
mv tools/import_legacy_csv.py private/tools/
rmdir tools
mv data/wrc.db data/ocr_cache data/thumbs data/pacenotes.csv private/
mv Screenshots output private/
rm -rf __pycache__
ls; ls data python private
```
Expected: 直下に `CLAUDE.md data docs python private .claude .venv .gitignore`、`data` に `cars.csv stages.csv stages_ja_estimated.csv`。

- [ ] **Step 3: Python のパスを向け直す**

`python/db.py` の 26〜30 行目を次にする:
```python
ROOT = Path(__file__).resolve().parent.parent          # リポジトリの直下
PRIVATE = ROOT / "private"                             # 公開しない個人のデータ
DB_PATH = PRIVATE / "wrc.db"
STAGES_CSV = ROOT / "data" / "stages.csv"
CARS_CSV = ROOT / "data" / "cars.csv"
PACENOTES_CSV = PRIVATE / "pacenotes.csv"
```

`python/wrc_log.py` の 32〜36 行目を次にする:
```python
ROOT = Path(__file__).resolve().parent.parent
SHOT_DIR = ROOT / "private" / "Screenshots"
CACHE_DIR = ROOT / "private" / "ocr_cache"
CARS_CSV = ROOT / "data" / "cars.csv"   # クラスと車種の対応表(EA公式の車種一覧 2025年3月版から)
OUT_DIR = ROOT / "private" / "output"
```
同じファイルの `print(... dest.relative_to(ROOT) ...)` と `p.relative_to(ROOT)` はそのままでよい(ROOT の下にあるため)。

`python/webapp.py` の 21〜23 行目を次にする:
```python
ROOT = Path(__file__).resolve().parent.parent
SHOT_DIR = ROOT / "private" / "Screenshots"
THUMB_DIR = ROOT / "private" / "thumbs"
```
`webapp.py` の中で `Flask(__name__)` のテンプレートは `python/templates` を自動で見るので変えない。

`python/tools/import_courses.py` の 21〜28 行目を次にする:
```python
ROOT = Path(__file__).resolve().parent.parent.parent      # リポジトリの直下
sys.path.insert(0, str(ROOT / "python"))
```
(22 行目の `sys.path.insert(0, str(ROOT))` を上の 2 行目に置き換える)そして:
```python
OUT = ROOT / "data" / "stages.csv"
PACENOTES = ROOT / "private" / "pacenotes.csv"
ESTIMATED = ROOT / "data" / "stages_ja_estimated.csv"   # Claude が付けた読み(推定)
```

`private/tools/import_legacy_csv.py` の 21〜22 行目を次にする:
```python
ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "python"))
```
このファイルの中で `ROOT / "data" / ...` や `ROOT / "Screenshots"` を使っていれば、上の表の新しい場所に合わせる(`grep -n ROOT private/tools/import_legacy_csv.py` で確かめる)。

`python/tests/test_wrc_log.py` の 13 行目を次にする:
```python
FIX = Path(__file__).resolve().parent.parent.parent / "private" / "fixtures"
```
`python/tests/test_import_courses.py` の 6 行目はそのまま(`python/tools` を指す)。

- [ ] **Step 4: パスの書き忘れを探す**

```bash
cd <リポジトリ>
grep -rn '"data"\|Screenshots\|ocr_cache\|thumbs\|"output"' python private/tools --include=*.py
```
Expected: 出てくる行がすべて Step 3 で直した新しい場所(`ROOT / "private"` か `ROOT / "data"` の stages/cars/estimated)を指している。違う行があれば同じ考え方で直す。

- [ ] **Step 5: Python のテストを流す**

Run: `.venv/bin/python -m unittest discover -s python/tests -t python/tests 2>&1 | tail -3`
Expected: `Ran 95 tests` と `OK`

- [ ] **Step 6: 取り込みスクリプトが新しい場所で動くか(書き込まずに)確かめる**

Run: `.venv/bin/python python/wrc_log.py 2>&1 | tail -3`
Expected: 走行の一覧が出て、最後の方に 524 前後の件数(エラーなし)。`private/output/runs.csv` が更新される。

- [ ] **Step 7: launch.json を直す**

`.claude/launch.json` の `"runtimeArgs": ["webapp.py"]` を `["python/webapp.py"]` に、`["webapp.py", "--port", "5001"]` を `["python/webapp.py", "--port", "5001"]` にする。

- [ ] **Step 8: .gitignore を直す**

`.gitignore` を次の内容にする(`tests/fixtures/`・`tools/import_legacy_csv.py` などの古い行は、ファイルが動いたので消す):
```gitignore
# 個人のデータ(公開しない)
private/
CLAUDE.md
.claude/

# Python 版(参照用。作者の PSN 名がテストに入っているので公開しない。⑤ で消す)
python/
.venv/
__pycache__/

# Rust
target/
```

- [ ] **Step 9: 公開されるものに個人の情報が無いか確かめてコミット**

```bash
cd <リポジトリ>
git status --short
grep -rn "<自分の PSN 名>\|<自分の名前>" $(git ls-files --others --exclude-standard) .gitignore || echo "個人の名前なし"
git add .gitignore data/
git commit -m "公開するマスタを追加し、個人のデータと Python 版を外す"
```
Expected: `git status` に出るのは `.gitignore` と `data/` の 3 つの CSV だけ。grep は「個人の名前なし」。コミットの末尾に `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` を付ける。

- [ ] **Step 10: CLAUDE.md の実行方法を新しい場所に直す**(CLAUDE.md は公開しないのでコミットしない)

CLAUDE.md の次の書き方を置き換える:
- `.venv/bin/python wrc_log.py` → `.venv/bin/python python/wrc_log.py`
- `.venv/bin/python webapp.py` → `.venv/bin/python python/webapp.py`
- `python3 tools/import_courses.py` → `python3 python/tools/import_courses.py`
- `tools/import_legacy_csv.py` → `private/tools/import_legacy_csv.py`
- `.venv/bin/python -m unittest discover -s tests -v` → `.venv/bin/python -m unittest discover -s python/tests -t python/tests -v`
- `data/wrc.db` → `private/wrc.db`、`data/ocr_cache/` → `private/ocr_cache/`、`output/runs.csv` → `private/output/runs.csv`、`data/pacenotes.csv` → `private/pacenotes.csv`
- 先頭に 1 行足す: 「Tauri 版を作成中(設計書 `docs/superpowers/specs/2026-12-15-tauri-app-design.md`)。Python 版は `python/`、個人のデータは `private/`(どちらも公開しない)。」

---

### Task 2: stages.csv に英語の国名を足す

**Files:**
- Modify: `python/tools/import_courses.py:29-53`(FIELDS と COUNTRY)
- Test: `python/tests/test_import_courses.py`

- [ ] **Step 1: 失敗するテストを書く**

`python/tests/test_import_courses.py` の最後のテストクラスの中に足す:
```python
    def test_country_en(self):
        """どのラリーにも英語の国名がある(Tauri 版の英語表示で使う)。"""
        import import_courses as ic
        self.assertEqual(set(ic.COUNTRY), set(ic.COUNTRY_EN))
        self.assertEqual(ic.COUNTRY_EN["Forum8 Rally Japan"], "Japan")
        self.assertIn("country_en", ic.FIELDS)
```

- [ ] **Step 2: 失敗を確かめる**

Run: `.venv/bin/python -m unittest discover -s python/tests -t python/tests -k country_en 2>&1 | tail -3`
Expected: FAIL(`COUNTRY_EN` が無い)

- [ ] **Step 3: 実装する**

`FIELDS` を次にする:
```python
FIELDS = ["stage", "stage_ja", "ja_source", "rally", "country", "country_en", "length_km", "surface", "dlc", "roadbook"]
```
`COUNTRY` の辞書のすぐ下に足す:
```python
# 英語表示用の国名(COUNTRY と同じキー)
COUNTRY_EN = {
    "Agon by AOC Rally Pacifico": "Indonesia",
    "Bio Bío Rally Chile": "Chile",
    "Central Europe Rally": "Czechia / Austria / Germany",
    "Croatia Rally": "Croatia",
    "EKO Acropolis Rally Greece": "Greece",
    "Fanatec Rally Oceania": "New Zealand",
    "Forum8 Rally Japan": "Japan",
    "Guanajuato Rally México": "Mexico",
    "Orlen 80th Rally Poland": "Poland",
    "Rally Estonia": "Estonia",
    "Rally Iberia": "Spain",
    "Rally Italia Sardegna": "Italy",
    "Rally Mediterraneo": "France (Corsica)",
    "Rally Scandia": "Norway",
    "Rally Sweden": "Sweden",
    "Rallye Monte Carlo": "Monaco / France",
    "Safari Rally Kenya": "Kenya",
    "Secto Rally Finland": "Finland",
    "Tet Rally Latvia": "Latvia",
    "Vodafone Rally de Portugal": "Portugal",
}
```
行を作っている 2 か所(`"country": COUNTRY.get(event, "")` と `"country": COUNTRY.get(rally, "")`)の直後に、それぞれ `"country_en": COUNTRY_EN.get(event, ""),` / `"country_en": COUNTRY_EN.get(rally, ""),` を足す。

- [ ] **Step 4: テストを通す**

Run: `.venv/bin/python -m unittest discover -s python/tests -t python/tests 2>&1 | tail -3`
Expected: `Ran 96 tests` / `OK`

- [ ] **Step 5: stages.csv を作り直す**

Run: `.venv/bin/python python/tools/import_courses.py`
Expected: 「264 コース / 20 ラリー → data/stages.csv」。`git diff --stat data/stages.csv` で、変わったのが country_en の列の追加だけであることを確かめる(`git diff data/stages.csv | grep '^[-+]' | grep -v country | head` で、日本語名などが変わっていないこと)。

- [ ] **Step 6: コミット**

```bash
git add data/stages.csv
git commit -m "stages.csv に英語の国名(country_en)を足す"
```

---

### Task 3: 車の諸元を data/car_specs.csv に書き出す

**Files:**
- Create: `python/tools/export_car_specs.py`
- Create: `data/car_specs.csv`

- [ ] **Step 1: スクリプトを書く**

`python/tools/export_car_specs.py`:
```python
"""DB の cars 表の諸元(作者が撮った車両選択画面から読んだ値)を data/car_specs.csv に書き出す。Tauri 版に同梱する。

    .venv/bin/python python/tools/export_car_specs.py
"""
import csv
import sqlite3
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
COLS = ["car", "manufacturer", "year", "drivetrain", "power_bhp", "engine_cc", "cylinders", "weight_kg"]


def main() -> int:
    con = sqlite3.connect(ROOT / "private" / "wrc.db")
    rows = con.execute(
        "SELECT name, manufacturer, year, drivetrain, power_bhp, engine_cc, cylinders, weight_kg "
        "FROM cars WHERE in_master = 1 AND year IS NOT NULL ORDER BY name").fetchall()
    out = ROOT / "data" / "car_specs.csv"
    with out.open("w", encoding="utf-8", newline="") as f:
        w = csv.writer(f)
        w.writerow(COLS)
        w.writerows(["" if v is None else v for v in r] for r in rows)
    print(f"{len(rows)} 台 → {out.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
```

- [ ] **Step 2: 実行する**

Run: `.venv/bin/python python/tools/export_car_specs.py && head -3 data/car_specs.csv`
Expected: 「93 台 → data/car_specs.csv」。先頭行は `car,manufacturer,year,drivetrain,power_bhp,engine_cc,cylinders,weight_kg`。

- [ ] **Step 3: コミット**

```bash
git add data/car_specs.csv
git commit -m "車の諸元を data/car_specs.csv に書き出す"
```

---

### Task 4: LICENSE と Cargo のワークスペース、文字の照合(text)

**Files:**
- Create: `LICENSE`, `app/Cargo.toml`, `app/core/Cargo.toml`, `app/core/src/lib.rs`, `app/core/src/text.rs`

- [ ] **Step 1: LICENSE を書く**

`LICENSE`:
```
MIT License

Copyright (c) 2026 Titanokorys contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

- [ ] **Step 2: ワークスペースと core の雛形**

`app/Cargo.toml`(この時点では core だけ。src-tauri は Task 9 で足す):
```toml
[workspace]
resolver = "2"
members = ["core"]

[workspace.package]
edition = "2021"
license = "MIT"
```

`app/core/Cargo.toml`:
```toml
[package]
name = "titanokorys_core"
version = "0.1.0"
edition.workspace = true
license.workspace = true

[dependencies]
```
依存は cargo add で最新を入れる:
```bash
cd <リポジトリ>/app/core
cargo add rusqlite --features bundled
cargo add unicode-normalization sha1 hex csv serde_json anyhow fluent-bundle unic-langid sys-locale
cargo add serde --features derive
cargo add --dev tempfile
```

`app/core/src/lib.rs`:
```rust
//! Titanokorys の中身(GUI に依存しない)。Tauri の殻(src-tauri)から使う。
pub mod text;
```

- [ ] **Step 3: 失敗するテストを書く**

`app/core/src/text.rs`:
```rust
//! 文字の照合と時間の変換(Python 版 db.norm_key / db.to_ms と同じ動き)。

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn norm_key_ignores_case_accents_and_symbols() {
        assert_eq!(norm_key("Bergsøytjønn"), "bergsoytjonn");
        assert_eq!(norm_key("Bergsoytjonn"), norm_key("Bergsøytjønn"));
        assert_eq!(norm_key("La Bollène-Vésubie - Col de Turini"), "labollenevesubiecoldeturini");
        assert_eq!(norm_key("Toyota GR Yaris Rally1 HYBRID '24"), "toyotagryarisrally1hybrid24");
        assert_eq!(norm_key("Kraków Łódź"), "krakowlodz");
        assert_eq!(norm_key("Straße Æ Œ ı đ"), "strasseaeoeid");
        assert_eq!(norm_key(""), "");
    }

    #[test]
    fn to_ms_reads_times() {
        assert_eq!(to_ms("05:25.566"), Some(325_566));
        assert_eq!(to_ms("+00:21.877"), Some(21_877));
        assert_eq!(to_ms("-00:28.906"), Some(-28_906));
        assert_eq!(to_ms(" 1:02.003 "), Some(62_003));
        assert_eq!(to_ms("DNF"), None);
        assert_eq!(to_ms(""), None);
    }
}
```
`lib.rs` で既に `pub mod text;` を宣言している。

- [ ] **Step 4: 失敗を確かめる**

Run: `cd app && cargo test -p titanokorys_core 2>&1 | tail -5`
Expected: コンパイルエラー(`norm_key` が無い)

- [ ] **Step 5: 実装する**

`app/core/src/text.rs` のテストの上に足す:
```rust
use unicode_normalization::UnicodeNormalization;

/// 照合用のキー。'Bergsøytjønn' と OCR の 'Bergsoytjonn' を同じにする(大小・記号・アクセントを無視)。
pub fn norm_key(s: &str) -> String {
    let lowered: String = s.to_lowercase().chars().map(translit).collect();
    lowered.nfkd().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

/// NFKD で分解できない文字の置き換え(Python 版の _TRANSLIT と同じ)。
fn translit(c: char) -> String {
    match c {
        'ø' => "o".into(),
        'æ' => "ae".into(),
        'œ' => "oe".into(),
        'ß' => "ss".into(),
        'ł' => "l".into(),
        'đ' => "d".into(),
        'ı' => "i".into(),
        _ => c.to_string(),
    }
}

/// '05:25.566' / '+00:21.877' / '-00:28.906' → ミリ秒。読めなければ None。
pub fn to_ms(t: &str) -> Option<i64> {
    let t = t.trim();
    let (sign, body) = match t.chars().next()? {
        '-' => (-1, &t[1..]),
        '+' => (1, &t[1..]),
        _ => (1, t),
    };
    let (m, rest) = body.split_once(':')?;
    let (s, ms) = rest.split_once('.')?;
    if m.is_empty() || m.len() > 2 || s.len() != 2 || ms.len() != 3 {
        return None;
    }
    let all_digits = |x: &str| x.chars().all(|c| c.is_ascii_digit());
    if !(all_digits(m) && all_digits(s) && all_digits(ms)) {
        return None;
    }
    let v = (m.parse::<i64>().ok()? * 60 + s.parse::<i64>().ok()?) * 1000 + ms.parse::<i64>().ok()?;
    Some(sign * v)
}
```

- [ ] **Step 6: テストを通す**

Run: `cd app && cargo test -p titanokorys_core 2>&1 | tail -5`
Expected: `test result: ok. 2 passed`

- [ ] **Step 7: コミット**

```bash
cd <リポジトリ>
git add LICENSE app/Cargo.toml app/Cargo.lock app/core
git commit -m "MIT ライセンスと Rust の土台(文字の照合)を追加"
```

---

### Task 5: DB の表と View(v6)、v5 からの移行

**Files:**
- Create: `app/core/src/db.rs`, `app/core/tests/fixtures/schema_v5.sql`, `app/core/tests/db.rs`
- Modify: `app/core/src/lib.rs`

**背景:** Python 版の `python/db.py` の `RUNS_DDL`・`SCHEMA`・`connect`・`_migrate` を移す。違いは v6 の 2 点だけ:
- `runs` に `source TEXT NOT NULL DEFAULT 'ps5'`(`'ps5'` / `'pc'`)
- 新しい表 `skipped_images (path TEXT NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL, PRIMARY KEY (path, size, mtime))`
- `v_runs` の最後の列に `r.source` を足す
- v5 より古い DB は扱わない(作者の DB は v5。古いものは Python 版で開けば v5 になる)

- [ ] **Step 1: v5 の表の定義をテスト用に書き出す**

```bash
cd <リポジトリ>
mkdir -p app/core/tests/fixtures
sqlite3 private/wrc.db .schema > app/core/tests/fixtures/schema_v5.sql
sqlite3 private/wrc.db "PRAGMA user_version"
```
Expected: 2 つ目のコマンドの出力が `5`。`schema_v5.sql` に `CREATE TABLE runs` と `CREATE VIEW v_runs` がある(データは入らない)。

- [ ] **Step 2: 失敗するテストを書く**

`app/core/tests/db.rs`:
```rust
use rusqlite::Connection;
use titanokorys_core::db;

fn make_v5(path: &std::path::Path) {
    let con = Connection::open(path).unwrap();
    con.execute_batch(include_str!("fixtures/schema_v5.sql")).unwrap();
    con.execute_batch(
        "PRAGMA user_version = 5;
         INSERT INTO rallies (id, name, country) VALUES (1, 'Rally Estonia', 'エストニア');
         INSERT INTO stages (id, key, name, rally_id, length_km, in_master) VALUES (1, 'vellavere', 'Vellavere', 1, 8.68, 1);
         INSERT INTO runs (id, run_key, taken_at, stage_id, time_ms, penalty_ms, memo)
           VALUES (1, '2026-12-15 01:52:00|vellavere', '2026-12-15 01:52:00', 1, 228702, 0, 'メモ');
         INSERT INTO splits VALUES (1, 1, 100000), (1, 2, 128702);
         INSERT INTO shots VALUES (1, 'EA SPORTS™ WRC_20261215015200.png');",
    )
    .unwrap();
}

#[test]
fn new_db_is_v6() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("new.db")).unwrap();
    let ver: i64 = con.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(ver, db::SCHEMA_VERSION);
    assert_eq!(db::SCHEMA_VERSION, 6);
    con.execute("INSERT INTO skipped_images VALUES ('a.png', 10, 20)", []).unwrap();
}

#[test]
fn v5_is_migrated_and_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.db");
    make_v5(&path);
    let con = db::connect(&path).unwrap();
    let ver: i64 = con.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(ver, 6);
    let (time, source, memo, splits): (String, String, String, String) = con
        .query_row("SELECT time, source, memo, split1 || ' ' || split2 FROM v_runs WHERE id = 1", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .unwrap();
    assert_eq!(time, "03:48.702");
    assert_eq!(source, "ps5");
    assert_eq!(memo, "メモ");
    assert_eq!(splits, "01:40.000 02:08.702");
    let shots: i64 = con.query_row("SELECT COUNT(*) FROM shots", [], |r| r.get(0)).unwrap();
    assert_eq!(shots, 1);
}

#[test]
fn second_connect_does_not_rewrite_schema() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.db");
    drop(db::connect(&path).unwrap());
    let con = db::connect(&path).unwrap();
    // 2 回目は定義を流さない: changes() が 0 のまま(書き込みが起きていない)
    let total: i64 = con.query_row("SELECT total_changes()", [], |r| r.get(0)).unwrap();
    assert_eq!(total, 0);
}

#[test]
fn older_than_v5_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v4.db");
    let con = Connection::open(&path).unwrap();
    con.execute_batch("CREATE TABLE runs (id INTEGER PRIMARY KEY); PRAGMA user_version = 4;").unwrap();
    drop(con);
    let err = db::connect(&path).unwrap_err().to_string();
    assert!(err.contains("v4"), "{err}");
}

#[test]
fn retired_runs_have_no_time_sec_and_dnf_shows() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("r.db")).unwrap();
    con.execute_batch(
        "INSERT INTO stages (id, key, name) VALUES (1, 'pisia', 'Pisia');
         INSERT INTO runs (id, run_key, taken_at, stage_id, time_ms, penalty_ms, retired)
           VALUES (1, 'a', '2026-12-14 22:00:00', 1, 960000, 960000, 1),
                  (2, 'b', '2026-12-14 22:10:00', 1, NULL, NULL, 1);",
    )
    .unwrap();
    let a: (String, Option<f64>) =
        con.query_row("SELECT time, time_sec FROM v_runs WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(a, ("16:00.000".to_string(), None));
    let b: String = con.query_row("SELECT time FROM v_runs WHERE id = 2", [], |r| r.get(0)).unwrap();
    assert_eq!(b, "DNF");
}
```

`app/core/src/lib.rs` に `pub mod db;` を足し、空の `app/core/src/db.rs` を作る。

- [ ] **Step 3: 失敗を確かめる**

Run: `cd app && cargo test -p titanokorys_core --test db 2>&1 | tail -5`
Expected: コンパイルエラー(`db::connect` が無い)

- [ ] **Step 4: 実装する**

`app/core/src/db.rs`:
```rust
//! 走行記録の SQLite(Python 版 python/db.py の v5 を v6 にしたもの)。
//!
//! 表の関係: rallies 1─* stages 1─* runs *─1 cars *─* classes(car_classes)、runs 1─* splits / shots、
//! stages 1─* pacenotes。時間はミリ秒の整数で持ち、表示用の文字列は v_runs で作る。
//! v6 = v5 + runs.source('ps5' / 'pc')+ skipped_images(WRC ではないと分かった画像)。

use anyhow::{bail, Result};
use rusqlite::Connection;
use sha1::{Digest, Sha1};
use std::path::Path;
use std::sync::OnceLock;

pub const SCHEMA_VERSION: i64 = 6;
/// v_runs に列として出す区間数(splits 表には何区間でも入る)
pub const MAX_SPLITS: usize = 16;

const RUNS_DDL: &str = "CREATE TABLE IF NOT EXISTS runs (
    id                  INTEGER PRIMARY KEY,
    run_key             TEXT NOT NULL UNIQUE,
    taken_at            TEXT NOT NULL,
    mode                TEXT,
    stage_id            INTEGER NOT NULL REFERENCES stages(id),
    car_id              INTEGER REFERENCES cars(id),
    driver              TEXT,
    weather             TEXT,
    pos                 INTEGER,
    time_ms             INTEGER,
    penalty_ms          INTEGER,
    diff_ms             INTEGER,
    mark                TEXT,
    theoretical_best_ms INTEGER,
    check_status        TEXT,
    retired             INTEGER NOT NULL DEFAULT 0,
    tcs                 INTEGER,
    abs                 INTEGER,
    origin              TEXT NOT NULL DEFAULT 'screenshot',
    memo                TEXT NOT NULL DEFAULT '',
    stale               INTEGER NOT NULL DEFAULT 0,
    source              TEXT NOT NULL DEFAULT 'ps5'
);
";

/// ミリ秒の列を 'mm:ss.mmm' にする SQL 式(Python 版 _fmt_sql と同じ)。
fn fmt_sql(col: &str, signed: bool) -> String {
    let mut body = format!(
        "printf('%02d:%02d.%03d', abs({col}) / 60000, abs({col}) / 1000 % 60, abs({col}) % 1000)"
    );
    if signed {
        body = format!("(CASE WHEN {col} < 0 THEN '-' ELSE '+' END || {body})");
    }
    format!("(CASE WHEN {col} IS NULL THEN NULL ELSE {body} END)")
}

/// 表と View の定義。中身は python/db.py の SCHEMA と同じで、v6 の追加分だけが違う。
pub fn schema() -> &'static str {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| {
        let splits: Vec<String> = (1..=MAX_SPLITS)
            .map(|i| format!("(SELECT {} FROM splits WHERE run_id = r.id AND n = {i}) AS split{i}", fmt_sql("time_ms", false)))
            .collect();
        format!(
            "PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS rallies (
    id      INTEGER PRIMARY KEY,
    name    TEXT NOT NULL UNIQUE,
    country TEXT
);

CREATE TABLE IF NOT EXISTS stages (
    id             INTEGER PRIMARY KEY,
    key            TEXT NOT NULL UNIQUE,
    name           TEXT NOT NULL,
    name_ja        TEXT,
    name_ja_source TEXT,
    rally_id       INTEGER REFERENCES rallies(id),
    length_km      REAL,
    surface        TEXT,
    surface_detail TEXT,
    elevation_m    REAL,
    dlc            TEXT,
    in_master      INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS classes (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE,
    sort_order INTEGER NOT NULL DEFAULT 999
);

CREATE TABLE IF NOT EXISTS cars (
    id           INTEGER PRIMARY KEY,
    key          TEXT NOT NULL UNIQUE,
    name         TEXT NOT NULL,
    manufacturer TEXT,
    year         INTEGER,
    drivetrain   TEXT,
    power_bhp    INTEGER,
    engine_cc    INTEGER,
    cylinders    INTEGER,
    weight_kg    INTEGER,
    content_pack TEXT,
    in_master    INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS car_classes (
    car_id   INTEGER NOT NULL REFERENCES cars(id) ON DELETE CASCADE,
    class_id INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    PRIMARY KEY (car_id, class_id)
);

{RUNS_DDL}
CREATE INDEX IF NOT EXISTS runs_stage_car ON runs(stage_id, car_id);

CREATE TABLE IF NOT EXISTS pacenotes (
    stage_id INTEGER NOT NULL REFERENCES stages(id) ON DELETE CASCADE,
    seq      INTEGER NOT NULL,
    km       REAL NOT NULL,
    note     TEXT NOT NULL,
    PRIMARY KEY (stage_id, seq)
);

CREATE TABLE IF NOT EXISTS splits (
    run_id  INTEGER NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    n       INTEGER NOT NULL,
    time_ms INTEGER NOT NULL,
    PRIMARY KEY (run_id, n)
);

CREATE TABLE IF NOT EXISTS shots (
    run_id   INTEGER NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    filename TEXT NOT NULL,
    PRIMARY KEY (run_id, filename)
);

CREATE TABLE IF NOT EXISTS skipped_images (
    path  TEXT NOT NULL,
    size  INTEGER NOT NULL,
    mtime INTEGER NOT NULL,
    PRIMARY KEY (path, size, mtime)
);

CREATE VIEW IF NOT EXISTS v_runs AS
SELECT
    r.id, r.run_key, r.taken_at, r.mode,
    ra.name AS rally, ra.country,
    s.name AS stage, s.name_ja AS stage_ja, r.weather,
    COALESCE(s.surface_detail, s.surface) AS surface,
    s.length_km AS distance_km, s.elevation_m,
    c.manufacturer, c.name AS car,
    (SELECT group_concat(name, ' / ') FROM (
        SELECT cl.name FROM car_classes cc JOIN classes cl ON cl.id = cc.class_id
        WHERE cc.car_id = c.id ORDER BY cl.sort_order)) AS car_class,
    c.year, c.drivetrain, c.power_bhp, c.weight_kg,
    r.pos,
    CASE WHEN r.time_ms IS NULL THEN 'DNF' ELSE {time} END AS time,
    CASE WHEN r.retired THEN NULL ELSE r.time_ms / 1000.0 END AS time_sec,
    r.retired,
    {penalty} AS penalty,
    {diff} AS diff, r.mark,
    {splits},
    {tb} AS theoretical_best,
    r.check_status AS \"check\", r.driver,
    (SELECT group_concat(filename, ' ') FROM (SELECT filename FROM shots WHERE run_id = r.id ORDER BY filename)) AS shots,
    r.tcs, r.abs, r.origin,
    r.memo, r.stale,
    r.stage_id, r.car_id, r.source
FROM runs r
JOIN stages s ON s.id = r.stage_id
LEFT JOIN rallies ra ON ra.id = s.rally_id
LEFT JOIN cars c ON c.id = r.car_id;
",
            time = fmt_sql("r.time_ms", false),
            penalty = fmt_sql("r.penalty_ms", false),
            diff = fmt_sql("r.diff_ms", true),
            splits = splits.join(",\n    "),
            tb = fmt_sql("r.theoretical_best_ms", false),
        )
    })
}

fn schema_hash() -> String {
    hex::encode(Sha1::digest(schema().as_bytes()))
}

/// DB を開く。v5 なら v6 に移す。表と View の定義を流すのは、版か定義のハッシュが変わったときだけ
/// (毎回流すと View の作り直しで書き込みが起き、画面が遅くなる。Python 版と同じ考え方)。
pub fn connect(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let con = Connection::open(path)?;
    migrate(&con)?;
    let ver: i64 = con.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let has_meta: bool = con
        .query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'meta'", [], |r| r.get::<_, i64>(0))?
        > 0;
    let stored: Option<String> = if has_meta {
        con.query_row("SELECT value FROM meta WHERE key = 'schema'", [], |r| r.get(0)).ok()
    } else {
        None
    };
    let hash = schema_hash();
    if ver != SCHEMA_VERSION || stored.as_deref() != Some(hash.as_str()) {
        con.execute_batch(&format!("DROP VIEW IF EXISTS v_runs;{}", schema()))?;
        con.execute_batch("CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT)")?;
        con.execute("INSERT OR REPLACE INTO meta VALUES ('schema', ?1)", [&hash])?;
        con.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))?;
    } else {
        con.execute_batch("PRAGMA foreign_keys = ON")?;
    }
    Ok(con)
}

/// v5 → v6: runs に source を足す(skipped_images は schema の CREATE TABLE IF NOT EXISTS で作られる)。
/// v5 より古い DB は扱わない。
fn migrate(con: &Connection) -> Result<()> {
    let ver: i64 = con.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let has_runs: bool = con
        .query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'runs'", [], |r| r.get::<_, i64>(0))?
        > 0;
    if !has_runs || ver >= SCHEMA_VERSION {
        return Ok(());
    }
    if ver < 5 {
        bail!("この DB は v{ver} です。Python 版で一度開いて v5 にしてから使ってください");
    }
    con.execute_batch(
        "DROP VIEW IF EXISTS v_runs;
         ALTER TABLE runs ADD COLUMN source TEXT NOT NULL DEFAULT 'ps5';",
    )?;
    Ok(())
}
```
注: v_runs の元のスクショの列名は、Python 版の `source` から `shots` に変える(v6 で `source` を 'ps5'/'pc' に使うため)。③ で画面を移すときは `shots` を読む。

- [ ] **Step 5: テストを通す**

Run: `cd app && cargo test -p titanokorys_core 2>&1 | tail -5`
Expected: すべて ok(text 2 件 + db 5 件)

- [ ] **Step 6: 作者の実物の DB(のコピー)で確かめる**

`app/core/tests/db.rs` の最後に、実物があるときだけ動くテストを足す:
```rust
/// 作者の実物の DB(private/wrc.db)のコピーを v6 にして、走行数と合計が変わらないことを確かめる。無ければ飛ばす。
#[test]
fn real_db_copy_migrates() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../private/wrc.db");
    if !src.exists() {
        eprintln!("private/wrc.db が無いので飛ばします");
        return;
    }
    let before = Connection::open(&src).unwrap();
    let count = |c: &Connection| -> (i64, i64) {
        c.query_row("SELECT COUNT(*), IFNULL(SUM(time_ms), 0) FROM runs", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
    };
    let expected = count(&before);
    drop(before);
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("wrc.db");
    std::fs::copy(&src, &copy).unwrap();
    let con = db::connect(&copy).unwrap();
    assert_eq!(count(&con), expected);
    let ps5: i64 = con.query_row("SELECT COUNT(*) FROM v_runs WHERE source = 'ps5'", [], |r| r.get(0)).unwrap();
    assert_eq!(ps5, expected.0);
}
```
Run: `cd app && cargo test -p titanokorys_core real_db 2>&1 | tail -3`
Expected: ok(元の `private/wrc.db` は書き換えない。コピーだけを開く)

- [ ] **Step 7: コミット**

```bash
cd <リポジトリ>
git add app/core
git commit -m "DB の表と View(v6)と、v5 からの移行を追加"
```
`schema_v5.sql` は表の定義だけで個人のデータは入っていないので、公開してよい(念のため `grep -c INSERT app/core/tests/fixtures/schema_v5.sql` が 0 であることを確かめる)。

---

### Task 6: マスタの同期(stages.csv / cars.csv / car_specs.csv)

**Files:**
- Create: `app/core/src/master.rs`, `app/core/tests/master.rs`
- Modify: `app/core/src/lib.rs`

**背景:** Python 版 `sync_master` と同じ動き(ペースノートは ④ で別に扱うのでここでは読まない)。追加: `car_specs.csv` で cars の諸元を埋める(Python の `update_car_specs` と同じく、値があるものだけ上書き。Builder Vehicle は飛ばす)。国は `country`(日本語)を rallies.country に入れ、`country_en` は rallies の新しい列… は作らず、③ の画面で使うまで扱わない(v6 の表を増やさないため。③ の計画で決める)。

- [ ] **Step 1: 失敗するテストを書く**

`app/core/tests/master.rs`:
```rust
use std::fs;
use titanokorys_core::{db, master};

fn write(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
    let p = dir.join(name);
    fs::write(&p, body).unwrap();
    p
}

fn files(dir: &std::path::Path) -> master::MasterFiles {
    master::MasterFiles {
        stages: write(dir, "stages.csv",
            "\u{feff}stage,stage_ja,ja_source,rally,country,country_en,length_km,surface,dlc,roadbook\n\
             Bergsøytjønn,ベルグソイチョン,推定,Rally Scandia,ノルウェー,Norway,10.5,Gravel,,x.html\n\
             Vellavere,ヴェッラヴェレ,推定,Rally Estonia,エストニア,Estonia,8.68,Gravel,,y.html\n"),
        cars: write(dir, "cars.csv",
            "class,car,content_pack\n\
             WRC2,Toyota GR Yaris Rally2,\n\
             Rally2,Toyota GR Yaris Rally2,\n\
             WRC,WRC Builder Vehicle,\n"),
        car_specs: write(dir, "car_specs.csv",
            "car,manufacturer,year,drivetrain,power_bhp,engine_cc,cylinders,weight_kg\n\
             Toyota GR Yaris Rally2,Toyota,2023,5-Speed Sequential | Turbocharged,286,1618,3,1230\n\
             WRC Builder Vehicle,,2024,,,,,\n"),
    }
}

#[test]
fn sync_fills_stages_cars_classes_and_specs() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    master::sync(&con, &files(dir.path())).unwrap();
    let (name, km, rally): (String, f64, String) = con
        .query_row("SELECT s.name, s.length_km, ra.name FROM stages s JOIN rallies ra ON ra.id = s.rally_id WHERE s.key = 'bergsoytjonn'",
                   [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap();
    assert_eq!((name.as_str(), km, rally.as_str()), ("Bergsøytjønn", 10.5, "Rally Scandia"));
    let classes: String = con
        .query_row("SELECT car_class FROM (SELECT (SELECT group_concat(name, ' / ') FROM (SELECT cl.name FROM car_classes cc JOIN classes cl ON cl.id = cc.class_id WHERE cc.car_id = c.id ORDER BY cl.sort_order)) AS car_class FROM cars c WHERE c.key = 'toyotagryarisrally2')",
                   [], |r| r.get(0))
        .unwrap();
    assert_eq!(classes, "WRC2 / Rally2");
    let (year, bhp): (i64, i64) = con
        .query_row("SELECT year, power_bhp FROM cars WHERE key = 'toyotagryarisrally2'", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!((year, bhp), (2023, 286));
    let builder_year: Option<i64> =
        con.query_row("SELECT year FROM cars WHERE key = 'wrcbuildervehicle'", [], |r| r.get(0)).unwrap();
    assert_eq!(builder_year, None);
}

#[test]
fn removed_stage_is_kept_only_if_driven() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    con.execute_batch(
        "INSERT INTO stages (id, key, name, in_master) VALUES (100, 'gone', 'Gone', 1), (101, 'driven', 'Driven', 1);
         INSERT INTO runs (run_key, taken_at, stage_id, time_ms) VALUES ('k', '2026-01-01 00:00:00', 101, 1000);",
    )
    .unwrap();
    master::sync(&con, &files(dir.path())).unwrap();
    let gone: i64 = con.query_row("SELECT COUNT(*) FROM stages WHERE key = 'gone'", [], |r| r.get(0)).unwrap();
    let driven: i64 = con.query_row("SELECT in_master FROM stages WHERE key = 'driven'", [], |r| r.get(0)).unwrap();
    assert_eq!((gone, driven), (0, 0));
}

#[test]
fn repo_master_files_load() {
    // リポジトリの実物の CSV がそのまま読めること(264 コース・cars.csv の全車)
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let f = master::MasterFiles {
        stages: root.join("stages.csv"),
        cars: root.join("cars.csv"),
        car_specs: root.join("car_specs.csv"),
    };
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    master::sync(&con, &f).unwrap();
    let stages: i64 = con.query_row("SELECT COUNT(*) FROM stages", [], |r| r.get(0)).unwrap();
    let with_specs: i64 = con.query_row("SELECT COUNT(*) FROM cars WHERE year IS NOT NULL", [], |r| r.get(0)).unwrap();
    assert_eq!(stages, 264);
    assert_eq!(with_specs, 93);
}
```
`lib.rs` に `pub mod master;` を足し、空の `master.rs` を作る。

- [ ] **Step 2: 失敗を確かめる**

Run: `cd app && cargo test -p titanokorys_core --test master 2>&1 | tail -5`
Expected: コンパイルエラー(`master::sync` が無い)

- [ ] **Step 3: 実装する**

`app/core/src/master.rs`:
```rust
//! マスタ(コース・車・車の諸元)の CSV を DB に同期する(Python 版 db.sync_master と同じ動き)。
//! スクショから分かった値(標高差・詳しい路面)は消さない。コース一覧から消えたコースは、
//! 走行が無ければ消し、あれば in_master = 0 で残す。車も同じ。

use crate::text::norm_key;
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct MasterFiles {
    pub stages: PathBuf,
    pub cars: PathBuf,
    pub car_specs: PathBuf,
}

impl MasterFiles {
    /// data フォルダ(リポジトリの data/、配布版では同梱の resources)から。
    pub fn in_dir(dir: &Path) -> Self {
        Self { stages: dir.join("stages.csv"), cars: dir.join("cars.csv"), car_specs: dir.join("car_specs.csv") }
    }
}

type Row = HashMap<String, String>;

fn read_csv(path: &Path) -> Result<Vec<Row>> {
    if !path.exists() {
        return Ok(vec![]);
    }
    let text = std::fs::read_to_string(path)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut rd = csv::Reader::from_reader(text.as_bytes());
    let headers = rd.headers()?.clone();
    let mut out = vec![];
    for rec in rd.records() {
        let rec = rec?;
        out.push(headers.iter().zip(rec.iter()).map(|(h, v)| (h.to_string(), v.to_string())).collect());
    }
    Ok(out)
}

fn get<'a>(r: &'a Row, k: &str) -> Option<&'a str> {
    r.get(k).map(|s| s.as_str()).filter(|s| !s.is_empty())
}

fn num<T: std::str::FromStr>(r: &Row, k: &str) -> Option<T> {
    get(r, k).and_then(|s| s.parse().ok())
}

/// WRC / WRC2 / Junior WRC の Builder Vehicle。組み立てる車なので、決まった諸元が無い。
pub fn is_builder(name: &str) -> bool {
    name.ends_with("Builder Vehicle")
}

fn rally_id(con: &Connection, name: Option<&str>, country: Option<&str>) -> Result<Option<i64>> {
    let Some(name) = name else { return Ok(None) };
    con.execute(
        "INSERT INTO rallies (name, country) VALUES (?1, ?2) ON CONFLICT(name) DO UPDATE \
         SET country = COALESCE(excluded.country, rallies.country)",
        params![name, country],
    )?;
    Ok(Some(con.query_row("SELECT id FROM rallies WHERE name = ?1", [name], |r| r.get(0))?))
}

fn class_id(con: &Connection, name: &str, order: i64) -> Result<i64> {
    con.execute(
        "INSERT INTO classes (name, sort_order) VALUES (?1, ?2) ON CONFLICT(name) DO UPDATE \
         SET sort_order = MIN(classes.sort_order, excluded.sort_order)",
        params![name, order],
    )?;
    Ok(con.query_row("SELECT id FROM classes WHERE name = ?1", [name], |r| r.get(0))?)
}

pub fn sync(con: &Connection, files: &MasterFiles) -> Result<()> {
    let tx = con.unchecked_transaction()?;
    let stages = read_csv(&files.stages)?;
    if !stages.is_empty() {
        tx.execute("UPDATE stages SET in_master = 0", [])?;
    }
    for r in &stages {
        let Some(name) = get(r, "stage") else { continue };
        let rid = rally_id(&tx, get(r, "rally"), get(r, "country"))?;
        tx.execute(
            "INSERT INTO stages (key, name, name_ja, name_ja_source, rally_id, length_km, surface, dlc, in_master)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1)
             ON CONFLICT(key) DO UPDATE SET name = excluded.name, name_ja = excluded.name_ja,
               name_ja_source = excluded.name_ja_source, rally_id = excluded.rally_id,
               length_km = excluded.length_km, surface = excluded.surface, dlc = excluded.dlc, in_master = 1",
            params![norm_key(name), name, get(r, "stage_ja"), get(r, "ja_source"), rid,
                    num::<f64>(r, "length_km"), get(r, "surface"), get(r, "dlc")],
        )?;
    }
    if !stages.is_empty() {
        tx.execute("DELETE FROM stages WHERE in_master = 0 AND id NOT IN (SELECT stage_id FROM runs)", [])?;
    }

    let cars = read_csv(&files.cars)?;
    if !cars.is_empty() {
        tx.execute("UPDATE cars SET in_master = 0", [])?;
    }
    for (order, r) in cars.iter().enumerate() {
        let (Some(name), Some(class)) = (get(r, "car"), get(r, "class")) else { continue };
        let maker = name.split_whitespace().next().unwrap_or("");
        tx.execute(
            "INSERT INTO cars (key, name, manufacturer, content_pack, in_master) VALUES (?1, ?2, ?3, ?4, 1)
             ON CONFLICT(key) DO UPDATE SET name = excluded.name, content_pack = excluded.content_pack,
               manufacturer = COALESCE(cars.manufacturer, excluded.manufacturer), in_master = 1",
            params![norm_key(name), name, maker, get(r, "content_pack")],
        )?;
        let car_id: i64 = tx.query_row("SELECT id FROM cars WHERE key = ?1", [norm_key(name)], |r| r.get(0))?;
        let cid = class_id(&tx, class, order as i64)?;
        tx.execute("INSERT OR IGNORE INTO car_classes VALUES (?1, ?2)", params![car_id, cid])?;
    }
    if !cars.is_empty() {
        tx.execute(
            "DELETE FROM cars WHERE in_master = 0 AND id NOT IN (SELECT car_id FROM runs WHERE car_id IS NOT NULL)",
            [],
        )?;
    }

    for r in read_csv(&files.car_specs)? {
        let Some(name) = get(&r, "car") else { continue };
        if is_builder(name) {
            continue;
        }
        let id: Option<i64> =
            tx.query_row("SELECT id FROM cars WHERE key = ?1", [norm_key(name)], |r| r.get(0)).optional()?;
        let Some(id) = id else { continue };
        // 値があるものだけ上書きする(空欄は今の値を残す)
        tx.execute(
            "UPDATE cars SET manufacturer = COALESCE(?2, manufacturer), year = COALESCE(?3, year),
               drivetrain = COALESCE(?4, drivetrain), power_bhp = COALESCE(?5, power_bhp),
               engine_cc = COALESCE(?6, engine_cc), cylinders = COALESCE(?7, cylinders),
               weight_kg = COALESCE(?8, weight_kg) WHERE id = ?1",
            params![id, get(&r, "manufacturer"), num::<i64>(&r, "year"), get(&r, "drivetrain"),
                    num::<i64>(&r, "power_bhp"), num::<i64>(&r, "engine_cc"), num::<i64>(&r, "cylinders"),
                    num::<i64>(&r, "weight_kg")],
        )?;
    }
    tx.commit()?;
    Ok(())
}
```

- [ ] **Step 4: テストを通す**

Run: `cd app && cargo test -p titanokorys_core 2>&1 | grep -E "test result|FAILED|panicked"`
Expected: すべて ok

- [ ] **Step 5: コミット**

```bash
cd <リポジトリ>
git add app/core
git commit -m "マスタ(コース・車・諸元)の同期を追加"
```

---

### Task 7: 設定(settings.json)

**Files:**
- Create: `app/core/src/settings.rs`
- Modify: `app/core/src/lib.rs`

- [ ] **Step 1: 失敗するテストを書く**

`app/core/src/settings.rs`:
```rust
//! settings.json(アプリのデータの場所)。前回取り込みに成功したフォルダ・自動検知のトグル・言語を覚える。

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_missing() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load(&dir.path().join("settings.json"));
        assert_eq!(s.last_import_dir, None);
        assert!(s.auto_detect);
        assert_eq!(s.lang, None);
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("settings.json");
        let s = Settings { last_import_dir: Some("/media/usb/PS5".into()), auto_detect: false, lang: Some(Lang::En) };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
    }

    #[test]
    fn broken_file_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"auto_detect": false, "future_option": 1}"#).unwrap();
        let s = Settings::load(&path);
        assert!(!s.auto_detect);
        assert_eq!(s.last_import_dir, None);
    }
}
```
`lib.rs` に `pub mod settings;` を足す。

- [ ] **Step 2: 失敗を確かめる**

Run: `cd app && cargo test -p titanokorys_core settings 2>&1 | tail -5`
Expected: コンパイルエラー

- [ ] **Step 3: 実装する**(テストの上に足す)

```rust
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Ja,
    En,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 前回取り込みに成功したフォルダ
    pub last_import_dir: Option<String>,
    /// 自動で新しい画像を探すか(前回の状態を保つ。初めての起動ではオン)
    pub auto_detect: bool,
    /// 選んだ言語。None なら OS の言語に合わせる
    pub lang: Option<Lang>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { last_import_dir: None, auto_detect: true, lang: None }
    }
}

impl Settings {
    /// 読めないとき(無い・壊れている)は既定値。設定が壊れてもアプリは起動できるようにする。
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}
```

- [ ] **Step 4: テストを通す**

Run: `cd app && cargo test -p titanokorys_core settings 2>&1 | grep "test result"`
Expected: `4 passed`

- [ ] **Step 5: コミット**

```bash
cd <リポジトリ>
git add app/core
git commit -m "設定(settings.json)を追加"
```

---

### Task 8: 翻訳(Fluent)

**Files:**
- Create: `app/core/src/i18n.rs`, `app/ui/locales/ja/main.ftl`, `app/ui/locales/en/main.ftl`
- Modify: `app/core/src/lib.rs`

- [ ] **Step 1: 翻訳ファイルを書く**(① で使う分だけ。③ 以降で足していく)

`app/ui/locales/ja/main.ftl`:
```ftl
app-name = Titanokorys
nav-import = 取り込み
nav-runs = 走行一覧
nav-stages = ステージ別
nav-insights = 練習の分析
nav-cars = 車種
home-runs = 記録した走行 { $count } 走
home-stages = 走ったステージ { $count }
home-coming = 画面はこれから移していきます(Tauri 版 ①)。
```

`app/ui/locales/en/main.ftl`:
```ftl
app-name = Titanokorys
nav-import = Import
nav-runs = Runs
nav-stages = Stages
nav-insights = Insights
nav-cars = Cars
home-runs = { $count ->
    [one] { $count } run recorded
   *[other] { $count } runs recorded
}
home-stages = { $count ->
    [one] { $count } stage driven
   *[other] { $count } stages driven
}
home-coming = The screens are being ported (Tauri build, phase 1).
```

- [ ] **Step 2: 失敗するテストを書く**

`app/core/src/i18n.rs`:
```rust
//! 画面の文言(Fluent)。翻訳ファイルはバイナリに埋め込む。

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Lang;

    #[test]
    fn japanese_and_english() {
        let i = I18n::new();
        assert_eq!(i.t(Lang::Ja, "nav-import", &[]), "取り込み");
        assert_eq!(i.t(Lang::En, "nav-import", &[]), "Import");
    }

    #[test]
    fn plurals_and_numbers() {
        let i = I18n::new();
        assert_eq!(i.t(Lang::Ja, "home-runs", &[("count", 524.into())]), "記録した走行 524 走");
        assert_eq!(i.t(Lang::En, "home-runs", &[("count", 1.into())]), "1 run recorded");
        assert_eq!(i.t(Lang::En, "home-runs", &[("count", 524.into())]), "524 runs recorded");
    }

    #[test]
    fn missing_key_shows_the_key() {
        assert_eq!(I18n::new().t(Lang::En, "no-such-key", &[]), "no-such-key");
    }

    #[test]
    fn every_key_exists_in_both_languages() {
        let keys = |src: &str| -> std::collections::BTreeSet<String> {
            src.lines()
                .filter(|l| !l.starts_with([' ', '#', '*', '[']) && l.contains(" ="))
                .map(|l| l.split(" =").next().unwrap().trim().to_string())
                .collect()
        };
        assert_eq!(keys(JA), keys(EN));
    }

    #[test]
    fn os_locale_decides_default() {
        assert_eq!(lang_from_locale(Some("ja-JP")), Lang::Ja);
        assert_eq!(lang_from_locale(Some("ja")), Lang::Ja);
        assert_eq!(lang_from_locale(Some("en-US")), Lang::En);
        assert_eq!(lang_from_locale(Some("de-DE")), Lang::En);
        assert_eq!(lang_from_locale(None), Lang::En);
    }
}
```
`lib.rs` に `pub mod i18n;` を足す。

- [ ] **Step 3: 失敗を確かめる**

Run: `cd app && cargo test -p titanokorys_core i18n 2>&1 | tail -5`
Expected: コンパイルエラー

- [ ] **Step 4: 実装する**(テストの上に足す)

```rust
use crate::settings::Lang;
use fluent_bundle::{concurrent::FluentBundle, FluentArgs, FluentResource, FluentValue};
use unic_langid::langid;

const JA: &str = include_str!("../../ui/locales/ja/main.ftl");
const EN: &str = include_str!("../../ui/locales/en/main.ftl");

pub struct I18n {
    ja: FluentBundle<FluentResource>,
    en: FluentBundle<FluentResource>,
}

fn bundle(lang: unic_langid::LanguageIdentifier, src: &str) -> FluentBundle<FluentResource> {
    let mut b = FluentBundle::new_concurrent(vec![lang]);
    // 数値の前後に方向制御の文字(U+2068/2069)を入れない(HTML にそのまま出すため)
    b.set_use_isolating(false);
    b.add_resource(FluentResource::try_new(src.to_string()).expect("翻訳ファイルの書式が正しい"))
        .expect("キーが重複していない");
    b
}

impl I18n {
    pub fn new() -> Self {
        Self { ja: bundle(langid!("ja"), JA), en: bundle(langid!("en"), EN) }
    }

    /// 文言を引く。キーが無ければキーそのものを返す(画面が壊れないように)。
    pub fn t(&self, lang: Lang, key: &str, args: &[(&str, FluentValue)]) -> String {
        let b = match lang {
            Lang::Ja => &self.ja,
            Lang::En => &self.en,
        };
        let Some(pattern) = b.get_message(key).and_then(|m| m.value()) else {
            return key.to_string();
        };
        let mut fa = FluentArgs::new();
        for (k, v) in args {
            fa.set(*k, v.clone());
        }
        let mut errors = vec![];
        b.format_pattern(pattern, Some(&fa), &mut errors).into_owned()
    }
}

impl Default for I18n {
    fn default() -> Self {
        Self::new()
    }
}

/// OS の言語が日本語なら日本語、それ以外は英語。
pub fn lang_from_locale(locale: Option<&str>) -> Lang {
    match locale {
        Some(l) if l.to_lowercase().starts_with("ja") => Lang::Ja,
        _ => Lang::En,
    }
}

/// 設定に言語が無いときの既定(OS の言語)。
pub fn default_lang() -> Lang {
    lang_from_locale(sys_locale::get_locale().as_deref())
}
```

- [ ] **Step 5: テストを通す**

Run: `cd app && cargo test -p titanokorys_core 2>&1 | grep -E "test result|FAILED"`
Expected: すべて ok

- [ ] **Step 6: コミット**

```bash
cd <リポジトリ>
git add app/core app/ui/locales
git commit -m "日本語と英語の翻訳(Fluent)を追加"
```

---

### Task 9: Tauri の殻と、最初の 1 画面

**前提:** 冒頭の「前提」の apt を作者が入れてあること。確かめる: `pkg-config --modversion webkit2gtk-4.1`(バージョンが出れば OK。出なければこのタスクを止めて作者に伝える)。

**Files:**
- Create: `app/src-tauri/Cargo.toml`, `app/src-tauri/build.rs`, `app/src-tauri/tauri.conf.json`, `app/src-tauri/capabilities/default.json`, `app/src-tauri/icons/`, `app/src-tauri/src/main.rs`, `app/ui/templates/home.html`
- Modify: `app/Cargo.toml`(members に `src-tauri`)、`app/core/Cargo.toml`(minijinja)、`app/core/src/lib.rs`、Create: `app/core/src/pages.rs`

- [ ] **Step 1: 画面を作る関数のテストを書く**(GUI 無しでテストできるよう、HTML を作る所は core に置く)

```bash
cd <リポジトリ>/app/core && cargo add minijinja
```

`app/ui/templates/home.html`:
```html
<!doctype html>
<html lang="{{ lang }}">
<head>
<meta charset="utf-8">
<title>{{ t("app-name") }}</title>
<style>
  body { font-family: system-ui, sans-serif; margin: 0; color: #222; }
  nav { display: flex; gap: 4px; padding: 8px 16px; border-bottom: 1px solid #ddd; align-items: center; }
  nav b { margin-right: 12px; }
  nav a { padding: 4px 10px; text-decoration: none; color: inherit; border-radius: 6px; }
  nav a.lang { font-size: 13px; color: #666; }
  nav a.lang strong { color: #222; }
  main { padding: 16px; }
</style>
</head>
<body>
<nav>
  <b>{{ t("app-name") }}</b>
  <a href="#">{{ t("nav-import") }}</a>
  <a href="#">{{ t("nav-runs") }}</a>
  <a href="#">{{ t("nav-stages") }}</a>
  <a href="#">{{ t("nav-insights") }}</a>
  <a href="#">{{ t("nav-cars") }}</a>
  <a class="lang" href="/lang/{{ other_lang }}">{% if lang == "ja" %}<strong>JA</strong>・EN{% else %}JA・<strong>EN</strong>{% endif %}</a>
</nav>
<main>
  <p id="runs">{{ t("home-runs", count=runs) }}</p>
  <p id="stages">{{ t("home-stages", count=stages) }}</p>
  <p>{{ t("home-coming") }}</p>
</main>
</body>
</html>
```

`app/core/src/pages.rs`:
```rust
//! 画面の HTML を作る(① では確認用の 1 画面だけ)。テンプレートはバイナリに埋め込む。

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db, settings::Lang};

    #[test]
    fn home_shows_counts_in_both_languages() {
        let dir = tempfile::tempdir().unwrap();
        let con = db::connect(&dir.path().join("p.db")).unwrap();
        con.execute_batch(
            "INSERT INTO stages (id, key, name) VALUES (1, 'a', 'A');
             INSERT INTO runs (run_key, taken_at, stage_id, time_ms) VALUES ('1', 't', 1, 1), ('2', 't', 1, 2);",
        )
        .unwrap();
        let p = Pages::new();
        let ja = p.home(&con, Lang::Ja).unwrap();
        assert!(ja.contains("記録した走行 2 走"), "{ja}");
        assert!(ja.contains("<strong>JA</strong>・EN"));
        assert!(ja.contains(r#"href="/lang/en""#));
        let en = p.home(&con, Lang::En).unwrap();
        assert!(en.contains("2 runs recorded"), "{en}");
        assert!(en.contains("1 stage driven"), "{en}");
    }

    #[test]
    fn stale_runs_are_not_counted() {
        let dir = tempfile::tempdir().unwrap();
        let con = db::connect(&dir.path().join("p.db")).unwrap();
        con.execute_batch(
            "INSERT INTO stages (id, key, name) VALUES (1, 'a', 'A');
             INSERT INTO runs (run_key, taken_at, stage_id, time_ms, stale) VALUES ('1', 't', 1, 1, 0), ('2', 't', 1, 2, 1);",
        )
        .unwrap();
        assert!(Pages::new().home(&con, Lang::Ja).unwrap().contains("記録した走行 1 走"));
    }
}
```
`lib.rs` に `pub mod pages;` を足す。

- [ ] **Step 2: 失敗を確かめる**

Run: `cd app && cargo test -p titanokorys_core pages 2>&1 | tail -5`
Expected: コンパイルエラー

- [ ] **Step 3: 実装する**(テストの上に足す)

```rust
use crate::i18n::I18n;
use crate::settings::Lang;
use anyhow::Result;
use fluent_bundle::FluentValue;
use minijinja::{context, Environment, Value};
use rusqlite::Connection;
use std::sync::Arc;

pub struct Pages {
    env: Environment<'static>,
    i18n: Arc<I18n>,
}

fn code(lang: Lang) -> &'static str {
    match lang {
        Lang::Ja => "ja",
        Lang::En => "en",
    }
}

impl Pages {
    pub fn new() -> Self {
        let mut env = Environment::new();
        env.add_template("home.html", include_str!("../../ui/templates/home.html")).expect("テンプレートの書式が正しい");
        Self { env, i18n: Arc::new(I18n::new()) }
    }

    /// テンプレートの中で t("キー", 名前=値) と書けるよう、言語を決めた関数を作る。
    fn t_fn(&self, lang: Lang) -> Value {
        let i18n = self.i18n.clone();
        Value::from_function(move |key: String, kwargs: minijinja::value::Kwargs| -> Result<String, minijinja::Error> {
            let mut args: Vec<(String, FluentValue)> = vec![];
            for name in kwargs.args() {
                let v: Value = kwargs.get(name)?;
                let fv = match v.as_i64() {
                    Some(n) => FluentValue::from(n),
                    None => FluentValue::from(v.to_string()),
                };
                args.push((name.to_string(), fv));
            }
            let refs: Vec<(&str, FluentValue)> = args.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
            Ok(i18n.t(lang, &key, &refs))
        })
    }

    pub fn home(&self, con: &Connection, lang: Lang) -> Result<String> {
        let (runs, stages): (i64, i64) = con.query_row(
            "SELECT COUNT(*), COUNT(DISTINCT stage_id) FROM runs WHERE stale = 0",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let other = match lang {
            Lang::Ja => Lang::En,
            Lang::En => Lang::Ja,
        };
        let tmpl = self.env.get_template("home.html")?;
        Ok(tmpl.render(context! {
            lang => code(lang), other_lang => code(other), runs, stages, t => self.t_fn(lang),
        })?)
    }
}

impl Default for Pages {
    fn default() -> Self {
        Self::new()
    }
}
```
注: minijinja の `Kwargs` は、受け取った引数をすべて読まないとエラーにする。上のように `kwargs.args()` の全部を `get` しているので問題ない。

- [ ] **Step 4: テストを通す**

Run: `cd app && cargo test -p titanokorys_core 2>&1 | grep -E "test result|FAILED"`
Expected: すべて ok

- [ ] **Step 5: Tauri の殻を作る**

`app/Cargo.toml` の members を `["core", "src-tauri"]` にする。

`app/src-tauri/Cargo.toml`:
```toml
[package]
name = "titanokorys"
version = "0.1.0"
edition.workspace = true
license.workspace = true

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
titanokorys_core = { path = "../core" }
tauri = { version = "2", features = [] }
anyhow = "1"
```
(`cd app/src-tauri && cargo add tauri@2 && cargo add --build tauri-build@2` で最新の 2.x にそろえる)

`app/src-tauri/build.rs`:
```rust
fn main() {
    tauri_build::build()
}
```

`app/src-tauri/tauri.conf.json`:
```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "Titanokorys",
  "version": "0.1.0",
  "identifier": "io.github.titanokorys",
  "build": {
    "frontendDist": "../ui/static"
  },
  "app": {
    "windows": [],
    "security": { "csp": null }
  },
  "bundle": {
    "active": true,
    "targets": ["deb", "appimage", "nsis"],
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/icon.png"],
    "resources": { "../../data/stages.csv": "data/stages.csv", "../../data/cars.csv": "data/cars.csv", "../../data/car_specs.csv": "data/car_specs.csv" }
  }
}
```
`app/ui/static/` を作り、空の `index.html`(`<!doctype html><title>Titanokorys</title>`)を置く(frontendDist が要るため。画面は app:// で返すので使わない)。

`app/src-tauri/capabilities/default.json`:
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "windows": ["main"],
  "permissions": ["core:default"]
}
```

アイコン: 仮のアイコンを作る(⑤ で差し替える)。
```bash
cd <リポジトリ>/app/src-tauri
<リポジトリ>/.venv/bin/python - <<'EOF'
from PIL import Image, ImageDraw
img = Image.new("RGBA", (512, 512), (255, 76, 2, 255))
d = ImageDraw.Draw(img)
d.ellipse((96, 96, 416, 416), fill=(255, 255, 255, 255))
img.save("app-icon.png")
EOF
cargo tauri icon app-icon.png
rm app-icon.png
ls icons | head
```
Expected: `icons/` に `32x32.png`、`128x128.png`、`icon.png`、`icon.ico` などができる。

`app/src-tauri/src/main.rs`:
```rust
// Windows のリリース版でコンソールの窓を出さない
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Mutex;
use tauri::http::{Request, Response};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
use titanokorys_core::{db, i18n, master, pages::Pages, settings::Settings};

struct AppState {
    con: Mutex<rusqlite::Connection>,
    pages: Pages,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
}

/// 同梱のマスタの場所: 開発中はリポジトリの data/、配布版は resources の data/。
fn master_dir(app: &tauri::App) -> PathBuf {
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    if cfg!(debug_assertions) && dev.exists() {
        return dev;
    }
    app.path().resource_dir().expect("resource dir").join("data")
}

fn html(body: String) -> Response<Vec<u8>> {
    Response::builder().header("Content-Type", "text/html; charset=utf-8").body(body.into_bytes()).unwrap()
}

fn handle(state: &AppState, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let path = req.uri().path();
    if let Some(code) = path.strip_prefix("/lang/") {
        let mut s = state.settings.lock().unwrap();
        s.lang = match code {
            "ja" => Some(titanokorys_core::settings::Lang::Ja),
            _ => Some(titanokorys_core::settings::Lang::En),
        };
        let _ = s.save(&state.settings_path);
        return Response::builder().status(302).header("Location", "/").body(vec![]).unwrap();
    }
    let lang = state.settings.lock().unwrap().lang.unwrap_or_else(i18n::default_lang);
    let con = state.con.lock().unwrap();
    match state.pages.home(&con, lang) {
        Ok(body) => html(body),
        Err(e) => Response::builder().status(500).body(format!("{e:#}").into_bytes()).unwrap(),
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let con = db::connect(&data_dir.join("wrc.db"))?;
            master::sync(&con, &master::MasterFiles::in_dir(&master_dir(app)))?;
            let settings_path = data_dir.join("settings.json");
            let settings = Settings::load(&settings_path);
            app.manage(AppState { con: Mutex::new(con), pages: Pages::new(), settings: Mutex::new(settings), settings_path });
            WebviewWindowBuilder::new(app, "main", WebviewUrl::CustomProtocol("app://localhost/".parse()?))
                .title("Titanokorys")
                .inner_size(1100.0, 800.0)
                .build()?;
            Ok(())
        })
        .register_uri_scheme_protocol("app", |ctx, req| {
            let state = ctx.app_handle().state::<AppState>();
            handle(&state, &req)
        })
        .run(tauri::generate_context!())
        .expect("Titanokorys の起動に失敗しました");
}
```
`app/src-tauri/Cargo.toml` の dependencies に `rusqlite = { version = "*", features = ["bundled"] }` を足す(core と同じ版に解決される。`cargo add rusqlite --features bundled` で)。

注(Windows): Windows の WebView2 では独自スキームの URL が `http://app.localhost/` になる。`WebviewUrl::CustomProtocol` に渡す URL は、`cfg!(windows)` なら `"http://app.localhost/"`、それ以外は `"app://localhost/"` にする:
```rust
let start = if cfg!(windows) { "http://app.localhost/" } else { "app://localhost/" };
WebviewWindowBuilder::new(app, "main", WebviewUrl::CustomProtocol(start.parse()?))
```
(上の main.rs の該当行をこの 2 行に置き換える)

- [ ] **Step 6: ビルドする**

Run: `cd app && cargo build -p titanokorys 2>&1 | tail -3`
Expected: `Finished`。Tauri の API がこの計画と違ってコンパイルが通らないときは、tauri 2 の docs.rs(`register_uri_scheme_protocol`、`WebviewUrl::CustomProtocol`、`UriSchemeContext`)を見て合わせる。

- [ ] **Step 7: 空の DB で起動を確かめる**

Run: `cd app && timeout 20 cargo run -p titanokorys 2>&1 | tail -5; ls ~/.local/share/io.github.titanokorys/`
Expected: 窓が開き「記録した走行 0 走」「走ったステージ 0」が出る(20 秒で閉じる)。データの場所に `wrc.db` ができる。
注: Tauri 2 の app_data_dir は identifier を使うので、Linux の場所は `~/.local/share/io.github.titanokorys/`(設計書の `~/.local/share/Titanokorys/` と違う)。設計書と migrate_to_tauri.py はこの実際の場所に合わせる(Task 10)。

- [ ] **Step 8: コミット**

```bash
cd <リポジトリ>
cat >> .gitignore <<'EOF'
app/src-tauri/gen/
EOF
git add .gitignore app
git commit -m "Tauri の殻と、走行数を出す最初の画面を追加"
```

---

### Task 10: 引き継ぎの道具(作者専用、private/)

**Files:**
- Create: `private/tools/migrate_to_tauri.py`(非公開。コミットしない)
- Modify: `docs/superpowers/specs/2026-12-15-tauri-app-design.md`(データの場所)

- [ ] **Step 1: スクリプトを書く**

`private/tools/migrate_to_tauri.py`:
```python
"""Python 版の記録を Tauri 版のデータの場所へコピーする(作者専用・1 回だけ)。

    .venv/bin/python private/tools/migrate_to_tauri.py           # コピーする
    .venv/bin/python private/tools/migrate_to_tauri.py --dry-run # 何をコピーするかだけ出す

コピー元(private/)は変えない。コピー先に wrc.db がすでにあるときは、上書きせずに止まる。
shots 表はファイル名だけを持つので、DB は書き換えない。DB は Tauri 版が最初に開いたときに v6 になる。
"""
import argparse
import os
import shutil
import sys
from pathlib import Path

PRIVATE = Path(__file__).resolve().parent.parent
IDENTIFIER = "io.github.titanokorys"


def app_data_dir() -> Path:
    if sys.platform.startswith("win"):
        return Path(os.environ["APPDATA"]) / IDENTIFIER
    return Path(os.environ.get("XDG_DATA_HOME", Path.home() / ".local/share")) / IDENTIFIER


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--dest", type=Path, default=app_data_dir())
    args = ap.parse_args()
    dest: Path = args.dest
    if (dest / "wrc.db").exists():
        print(f"{dest / 'wrc.db'} がすでにあります。上書きしないので止めます(消してからやり直してください)。")
        return 1
    plan = [(PRIVATE / "wrc.db", dest / "wrc.db"),
            (PRIVATE / "ocr_cache", dest / "ocr_cache"),
            (PRIVATE / "thumbs", dest / "thumbs"),
            (PRIVATE / "Screenshots", dest / "screenshots")]
    for src, dst in plan:
        if not src.exists():
            print(f"見つかりません(飛ばします): {src}")
            continue
        n = sum(1 for p in src.rglob("*") if p.is_file()) if src.is_dir() else 1
        print(f"{'(試し)' if args.dry_run else ''}{src} → {dst}({n} ファイル)")
        if args.dry_run:
            continue
        dst.parent.mkdir(parents=True, exist_ok=True)
        if src.is_dir():
            shutil.copytree(src, dst, dirs_exist_ok=True)
        else:
            shutil.copy2(src, dst)
    print("終わりました。" if not args.dry_run else "試しなので、何もコピーしていません。")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
```

- [ ] **Step 2: 試しに流す**

Run: `.venv/bin/python private/tools/migrate_to_tauri.py --dry-run`
Expected: 4 行の「(試し)… → …」。Task 9 の Step 7 で空の DB ができているので、まず「すでにあります」で止まるはず。その場合は空の DB を消す: `rm ~/.local/share/io.github.titanokorys/wrc.db`(Task 9 で作った空のものだけ。中身が 0 走であることを `sqlite3 ~/.local/share/io.github.titanokorys/wrc.db "select count(*) from runs"` で確かめてから)。

- [ ] **Step 3: 本当にコピーして、アプリで確かめる**

```bash
.venv/bin/python private/tools/migrate_to_tauri.py
cd app && timeout 20 cargo run -p titanokorys
```
Expected: 窓に「記録した走行 524 走」(作者の今の走行数。`sqlite3 private/wrc.db "select count(*) from runs where stale = 0"` と同じ数)。`JA・EN` を押すと英語(「524 runs recorded」)になり、もう一度起動しても英語のまま。

- [ ] **Step 4: 設計書のデータの場所を直してコミット**

`docs/superpowers/specs/2026-12-15-tauri-app-design.md` の「アプリのデータの置き場所」の行を次にする:
```
OS の決まった場所に置く(Tauri の app data dir。identifier は `io.github.titanokorys`)。Linux は `~/.local/share/io.github.titanokorys/`、Windows は `%APPDATA%\io.github.titanokorys\`。
```
```bash
git add docs/superpowers/specs/2026-12-15-tauri-app-design.md
git commit -m "設計書: アプリのデータの場所を実際の場所に直す"
```

---

## 完了の目安(① 全体)

- `cargo test -p titanokorys_core` がすべて通る。
- `.venv/bin/python -m unittest discover -s python/tests -t python/tests` が 96 件通る。
- Tauri 版を起動すると、引き継いだ DB の走行数(524)が日本語と英語で出る。
- `git ls-files` に `private/`・`python/`・`CLAUDE.md`・スクショ・DB が無い。
