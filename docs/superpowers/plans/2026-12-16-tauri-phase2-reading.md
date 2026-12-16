# Tauri 版 ② 読み取り Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** スクショを OCR して画面を判定し、1 走 1 行の記録にまとめて DB に保存する処理を Rust(`app/core`)に移す。Python 版と同じ記録ができることを、作者の実データで確かめる。

**Architecture:** Python 版 `python/wrc_log.py` と `python/db.py`(save_runs / update_car_specs)を、GUI に依存しない `app/core` に移す。OCR は crate `rapidocr-core`(PP-OCRv6 small。Python 版の RapidOCR と同じモデル)を `load-dynamic` で使い、Microsoft 公式の ONNX Runtime ライブラリをパスを指定して読み込む。OCR の結果は Python 版と同じ形の JSON でキャッシュし、判定はそのキャッシュの上で行う(Python 版の `private/ocr_cache` をそのまま使える)。取り込み画面(Tauri)は ④ で作るので、この回は確認用のコマンド `titanokorys-cli` で動かす。

**Tech Stack:** Rust / rapidocr-core 0.3(load-dynamic)/ image 0.25 / regex(+ 後読みが要る所だけ fancy-regex か手書き)/ kamadak-exif / rusqlite。

**設計書:** `docs/superpowers/specs/2026-12-15-tauri-app-design.md`(2. Rust 側の分け方、3. 取り込み画面の「WRC の画像の選び分け」「撮影時刻」「PC 版」)

**事前に分かっていること(2026-12-16 の試作で確認):**
- 作者の PC の CPU(Core i7 950)は AVX が無い。`ort` が同梱する ONNX Runtime は AVX を前提にしていて起動直後に SIGILL で止まる。公式の `libonnxruntime.so`(`.venv/lib/python3.14/site-packages/onnxruntime/capi/libonnxruntime.so.1.32.0`)は動く。→ `rapidocr-core` は `default-features = false, features = ["load-dynamic"]` で使い、`OcrRuntime::load_from(パス)` で読み込む。
- `InferenceOptions::intra_threads` の既定は 1 で、1 枚 20 秒かかる。CPU のコア数にすると 7 秒(Python 版は 10 秒)。
- 225 枚を Rust の OCR で読み直して Python の判定にかけると、スクショ由来の 32 走は 32 走とも同じ組で作られ、違いは 2 走(コース名の ï、順位 1 件)と、車の諸元 8 台(気筒数 '4' の読み落とし 7、メーカー名 1)だけ。判定の移植の正しさは、OCR を挟まずキャッシュの上で確かめる(Task 6)。
- 試作は `/tmp/claude-1000/s/613239931831/scratchpad/ocrspike/`(使い終わったら消してよい)。モデルは同じ場所の `models/`(PP-OCRv6_det_small.onnx、PP-OCRv6_rec_small.onnx、ch_ppocr_mobile_v2.0_cls_mobile.onnx、ppocrv6_dict.txt)。

---

## ファイルの地図

```
app/core/src/
├─ shot.rs        (新) Box / Shot、キャッシュ JSON の読み書き、sha1、撮影時刻(taken_at)
├─ screens/
│  ├─ mod.rs      (新) 共通の部品(in_region, find_label, find_times, …)、header、classify
│  ├─ vehicle.rs  (新) 車両選択画面(parse_vehicle, name panel)
│  ├─ service.rs  (新) サービスエリア・ローディング画面
│  └─ results.rs  (新) 結果画面(STANDINGS / SPLITS)
├─ cars.rs        (新) 車の表(cars.csv)との照合: lookup_car, vehicle_car_name
├─ runs.rs        (新) build_runs、collect_vehicles、check_run(1 走 1 行にまとめる)
├─ store.rs       (新) save_runs、update_car_specs(DB に書く)
├─ ocr.rs         (新) OCR(rapidocr-core)。画像 → キャッシュ JSON。PC 版の切り出し
├─ images.rs      (新) フォルダから WRC の画像を選ぶ、アプリのデータの場所へコピー
├─ ingest.rs      (新) 取り込みの流れ(選ぶ → コピー → OCR → まとめる → 保存 → 報告)
└─ bin/titanokorys-cli.rs (新) 確認用のコマンド
app/core/tests/
├─ fixtures/ocr/*.json          (新・公開) 名前を置き換えた OCR 結果(41 件)
├─ fixtures/expected_fixture.json (新・公開) Python 版がそれから作る走行・車
├─ screens.rs / runs.rs / store.rs / ingest.rs (新)
└─ parity.rs      (新) 作者の実データ(private/)で Python 版と比べる。無ければ飛ばす
private/tools/
├─ anonymize_fixtures.py (新) private/fixtures → app/core/tests/fixtures/ocr(名前の置き換え)
└─ dump_expected.py      (新) Python 版の判定の結果を JSON に書き出す
app/scripts/fetch_ocr_models.sh (新) OCR のモデルを取ってきて SHA-256 を確かめる
```

**移植の約束(全タスク共通):**
- Python 版の関数と同じ名前・同じ動きにする。Python の正規表現は Rust の `regex` に移す。違いに注意: `re.I`、`\w`(どちらも Unicode)、`re.fullmatch` は `^(?:…)$`、後読み `(?<=…)` は `regex` に無い(`_name_panel` の 1 か所。手で書き直すか `fancy-regex`)。`dict.fromkeys(...)` は「順序を保った重複除去」。
- 走行は Python と同じく `serde_json::Map<String, Value>` 相当ではなく、型を持つ構造体にしてよい。ただし Task 6 で Python の出力(JSON)と比べるので、比べる項目の名前(stage, car, time, split1…)で値を取り出せるようにする(`Run::field(&str) -> Option<String>` など)。
- 各タスクの完了の目安は、そのタスクのテストが通ること。最終的な答え合わせは Task 6(公開の fixture)と Task 10(作者の実データ)。

---

### Task 1: 公開してよいテスト用の OCR 結果と、Python 版の「正解」

**Files:**
- Create: `private/tools/anonymize_fixtures.py`, `private/tools/dump_expected.py`(どちらも非公開)
- Create: `app/core/tests/fixtures/ocr/*.json`, `app/core/tests/fixtures/expected_fixture.json`(公開)

- [ ] **Step 1: 名前を置き換えるスクリプトを書く**

`private/tools/anonymize_fixtures.py`:
```python
"""private/fixtures(実名入りの OCR 結果)から、名前を置き換えた公開用の fixture を作る。

    .venv/bin/python private/tools/anonymize_fixtures.py

結果画面の CREW 列の名前(ドライバー)を、出てきた順に 'Player 1', 'Player 2', … に置き換える。
同じ名前はすべての fixture で同じ仮名にする。車名は置き換えない(ゲームの車名なので公開してよい)。
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "python"))
import wrc_log as w  # noqa: E402

SRC = ROOT / "private" / "fixtures"
DST = ROOT / "app" / "core" / "tests" / "fixtures" / "ocr"


def shot_of(path: Path):
    data = json.loads(path.read_text())
    return w.Shot(path=path, taken_at=w.taken_at(Path(f"EA SPORTS™ WRC_{path.stem}.png")),
                  boxes=[w.Box(**b) for b in data["boxes"]], left_strip=data["left_strip"])


def main() -> int:
    names: dict[str, str] = {}
    files = sorted(SRC.glob("*.json"))
    for p in files:   # 1 周目: ドライバー名を集める
        shot = shot_of(p)
        if w.classify(shot) in ("standings", "splits"):
            for row in w.parse_results(shot)["rows"]:
                d = row.get("driver", "").strip()
                if d and d not in names:
                    names[d] = f"Player {len(names) + 1}"
    DST.mkdir(parents=True, exist_ok=True)
    pattern = re.compile("|".join(re.escape(n) for n in sorted(names, key=len, reverse=True))) if names else None
    for p in files:   # 2 周目: 書き換えて保存
        data = json.loads(p.read_text())
        for key in ("boxes", "spec_boxes", "name_boxes"):
            for b in data.get(key, []):
                if pattern:
                    b["text"] = pattern.sub(lambda m: names[m.group(0)], b["text"])
        (DST / p.name).write_text(json.dumps(data, ensure_ascii=False))
    print(f"{len(files)} 件 → {DST.relative_to(ROOT)}(名前 {len(names)} 人を置き換え)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
```

- [ ] **Step 2: 実行して、名前が残っていないか確かめる**

```bash
.venv/bin/python private/tools/anonymize_fixtures.py
grep -l -i "<自分の PSN 名>" app/core/tests/fixtures/ocr/*.json || echo "作者の名前なし"
```
Expected: 「41 件 → … (名前 N 人を置き換え)」、「作者の名前なし」。さらに、置き換え後の fixture を Python の判定にかけても行が取れることを確かめる(Step 3 の dump が走行を作る)。
注意: `<自分の PSN 名>` は自分の PSN 名に置き換えて使う。OCR が名前を少し違って読んだもの(末尾の数字が欠けた形など)が残ることがある。grep で PSN 名の前半(`<自分の PSN 名の前半>`)も探し、残っていたら `names` に足して再実行する(スクリプトに `EXTRA = {...}` を足してよい)。Club のリーダーボードの他人の名前も同じく置き換わっているかを、`grep -h '"text"' … | head` で目で確かめる。

- [ ] **Step 3: Python 版の「正解」を書き出すスクリプト**

`private/tools/dump_expected.py`:
```python
"""Python 版の判定の結果(走行・車の諸元・注意)を JSON に書き出す。Rust 版との答え合わせに使う。

    # 公開の fixture から(コミットする)
    .venv/bin/python private/tools/dump_expected.py fixture app/core/tests/fixtures/ocr app/core/tests/fixtures/expected_fixture.json
    # 作者の実データから(private に置く)
    .venv/bin/python private/tools/dump_expected.py real private/ocr_cache private/expected_real.json
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "python"))
import wrc_log as w  # noqa: E402


def shots_fixture(src: Path):
    out = []
    for p in sorted(src.glob("*.json")):
        data = json.loads(p.read_text())
        name = f"EA SPORTS™ WRC_{p.stem}.png"
        s = w.Shot(path=Path(name), taken_at=w.taken_at(Path(name)),
                   boxes=[w.Box(**b) for b in data["boxes"]], left_strip=data["left_strip"])
        s.spec_boxes = [w.Box(**b) for b in data.get("spec_boxes", [])]
        s.name_boxes = [w.Box(**b) for b in data.get("name_boxes", [])]
        out.append(s)
    return out


def shots_real(cache: Path):
    w.CACHE_DIR = cache
    return [w.load_shot(p) for p in w.find_images(w.SHOT_DIR)]


def main(kind: str, src: str, dst: str) -> int:
    shots = shots_fixture(Path(src)) if kind == "fixture" else shots_real(Path(src))
    runs, warnings = w.build_runs(shots)
    vehicles, vwarn = w.collect_vehicles(shots)
    out = {"runs": runs, "warnings": warnings, "vehicles": vehicles, "vehicle_warnings": vwarn,
           "classify": {s.path.name: w.classify(s) for s in shots}}
    Path(dst).write_text(json.dumps(out, ensure_ascii=False, indent=1, default=str))
    print(f"走行 {len(runs)} 件・車 {len(vehicles)} 台・注意 {len(warnings) + len(vwarn)} 件 → {dst}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(*sys.argv[1:4]))
```
注: `taken_at` は datetime なので `default=str` で `'2026-12-09 22:56:22'` の形になる。runs の中の taken_at はすでに文字列。

- [ ] **Step 4: 2 つとも実行する**

```bash
.venv/bin/python private/tools/dump_expected.py fixture app/core/tests/fixtures/ocr app/core/tests/fixtures/expected_fixture.json
.venv/bin/python private/tools/dump_expected.py real private/ocr_cache private/expected_real.json
grep -c -i "<自分の PSN 名の前半>" app/core/tests/fixtures/expected_fixture.json
```
Expected: 1 つ目は fixture から作った走行が 1 件以上。3 つ目は 0。

- [ ] **Step 5: コミット(公開する 2 つだけ)**

```bash
git add app/core/tests/fixtures/ocr app/core/tests/fixtures/expected_fixture.json
git commit -m "公開用のテストデータ(名前を置き換えた OCR 結果と、Python 版の判定結果)を追加"
```

---

### Task 2: Shot とキャッシュ、撮影時刻(shot.rs)

**Files:** Create `app/core/src/shot.rs`(lib.rs に `pub mod shot;`)。依存: `cargo add regex chrono kamadak-exif`(chrono は日時の扱い。使わずに済むなら入れなくてよい)。

**中身:**
- `pub struct OcrBox { text: String, x0: f64, y0: f64, x1: f64, y1: f64, score: f64 }` と `cx()`, `cy()`(Python の `Box`。Rust の `Box` と名前が重なるので `OcrBox`)。
- `pub struct Shot { pub name: String, pub taken_at: NaiveDateTime(または "YYYY-MM-DD HH:MM:SS" の文字列), pub boxes: Vec<OcrBox>, pub left_strip: Vec<[u8; 3]>, pub spec_boxes: Vec<OcrBox>, pub name_boxes: Vec<OcrBox>, pub source: Source }`、`pub enum Source { Ps5, Pc }`(既定 Ps5)。
- キャッシュ JSON(Python と同じ形): `{"version": 1, "boxes": [...], "left_strip": [[r,g,b],...], "spec_boxes": [...], "name_boxes": [...], "source": "pc"(PC 版のときだけ)}`。`pub fn load_cache(path) -> Option<CacheData>`、`pub fn save_cache(path, &CacheData)`。version が 1 でなければ None。
- `pub fn sha1_file(path) -> String`(1 MiB ずつ読む)。
- 撮影時刻 `pub fn taken_at(path: &Path) -> (NaiveDateTime, TimeSource)`、`TimeSource { FileName, Exif, Modified }`。設計書の「撮影時刻」の順:
  1. ファイル名の中の日付と時刻。正規表現の例: `(20\d{2})[-_ ]?(\d{2})[-_ ]?(\d{2})[-_ T]?(\d{2})[-_ :.]?(\d{2})[-_ :.]?(\d{2})`(年月日時分秒。区切り無しの 14 桁も読む)。値が日時として正しいもの(月 1〜12 など)だけを採る。
  2. JPEG なら EXIF の DateTimeOriginal(`kamadak-exif`)。
  3. ファイルの更新日時(ローカル時刻)。
  - `pub fn time_warning(t, source) -> Option<String>`: 未来、または 2023-11-01 より前なら注意文。`Modified` なら「撮影時刻をファイル名から読めず、ファイルの更新日時を使いました」。

- [ ] **Step 1: テスト(shot.rs の中の `#[cfg(test)]`)**
```rust
#[test]
fn taken_at_from_file_names() {
    let cases = [
        ("EA SPORTS™ WRC_20261209230323.png", "2026-12-09 23:03:23"),
        ("EA SPORTS™ WRC_20261209225647_1.png", "2026-12-09 22:56:47"),
        ("Screenshot 2026-12-09 230323.png", "2026-12-09 23:03:23"),
        ("スクリーンショット 2026-12-09 230323.png", "2026-12-09 23:03:23"),
        ("2026-12-09 23-03-23.png", "2026-12-09 23:03:23"),
        ("2026-12-09_23-03-23.png", "2026-12-09 23:03:23"),
    ];
    for (name, want) in cases {
        let (t, src) = taken_at_from_name(name).unwrap();
        assert_eq!(t.format("%Y-%m-%d %H:%M:%S").to_string(), want, "{name}");
        assert_eq!(src, TimeSource::FileName);
    }
    assert!(taken_at_from_name("IMG_0001.png").is_none());
    assert!(taken_at_from_name("20261399999999.png").is_none());   // 月が 13
}

#[test]
fn modified_time_is_used_and_warned() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("photo.png");
    std::fs::write(&p, b"x").unwrap();
    let (_, src) = taken_at(&p);
    assert_eq!(src, TimeSource::Modified);
    assert!(time_warning(&chrono::Local::now().naive_local(), src).unwrap().contains("更新日時"));
}

#[test]
fn too_old_or_future_is_warned() {
    let old = chrono::NaiveDate::from_ymd_opt(2020, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap();
    assert!(time_warning(&old, TimeSource::FileName).is_some());
    let ok = chrono::NaiveDate::from_ymd_opt(2026, 12, 9).unwrap().and_hms_opt(23, 3, 23).unwrap();
    assert!(time_warning(&ok, TimeSource::FileName).is_none());
}

#[test]
fn cache_round_trip_and_python_cache_reads() {
    // 公開 fixture(Python が書いた形)が読めること
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ocr/20261209230323.json");
    let c = load_cache(&p).unwrap();
    assert!(!c.boxes.is_empty());
    assert_eq!(c.left_strip.len(), 1080);
    let dir = tempfile::tempdir().unwrap();
    let q = dir.path().join("x.json");
    save_cache(&q, &c).unwrap();
    assert_eq!(load_cache(&q).unwrap(), c);
}
```
- [ ] **Step 2〜4:** 失敗を確かめ → 実装 → `cargo test -p titanokorys_core shot` が通る。
- [ ] **Step 5: コミット** 「スクショのキャッシュと撮影時刻を追加」

---

### Task 3: 画面の判定と、車両選択・サービスエリア・ローディング(screens/)

**Files:** Create `app/core/src/screens/{mod.rs, vehicle.rs, service.rs}`、`app/core/tests/screens.rs`。

**移植元(python/wrc_log.py):** 194〜270 行(in_region, texts, norm_time, find_times, is_dnf, time_to_sec, sec_to_time, find_label, header, classify)、129〜130 行(SPEC_REGION, NAME_REGION)、270〜353 行(_name_panel, parse_vehicle, parse_service, parse_loading)、44〜48 行(TIME_RE, KNOWN_WEATHER)。
- `classify` は `enum Kind { Vehicle, Service, Loading, Standings, Splits, ResultsOther, Other }`。
- `parse_vehicle` は `struct Vehicle { manufacturer, year, car, drivetrain, power_bhp, engine_cc, cylinders, weight_kg: Option<String>, car_names: Vec<String>, makers: Vec<String> }`(Python の dict のキーと同じ意味)。
- `parse_service` は `Service { stage, surface, distance_km, elevation_m, rally }`(rally は loading から来る。Python では同じ dict に入る)。

- [ ] **Step 1: テスト(`tests/screens.rs`)** — 公開 fixture を読み、Python の結果と比べる。
```rust
use std::collections::BTreeMap;
use titanokorys_core::{screens, shot};

fn fixtures() -> Vec<shot::Shot> { /* tests/fixtures/ocr/*.json を名前順に読み、
   name = "EA SPORTS™ WRC_<stem>.png"、taken_at は shot::taken_at_from_name で作る */ }

fn expected() -> serde_json::Value {
    serde_json::from_str(include_str!("fixtures/expected_fixture.json")).unwrap()
}

#[test]
fn classify_matches_python_on_every_fixture() {
    let exp = expected();
    for s in fixtures() {
        let want = exp["classify"][&s.name].as_str().unwrap();
        assert_eq!(screens::classify(&s).as_str(), want, "{}", s.name);   // as_str は Python と同じ名前("vehicle" など)
    }
}
```
加えて、車両選択画面・サービスエリア画面の fixture を 1 枚ずつ選び(classify の結果から探す)、Python で `parse_vehicle` / `parse_service` を実行した値をテストに直接書いて比べるテストを 1 つずつ書く(値は `.venv/bin/python -c "import sys,json;sys.path.insert(0,'python');import wrc_log as w;…"` で取り、`tests/fixtures/ocr` の同じファイルから作った Shot で出す)。
- [ ] **Step 2〜4:** 失敗 → 実装 → 通る。
- [ ] **Step 5: コミット** 「画面の判定と、車両選択・サービスエリア画面の読み取りを追加」

---

### Task 4: 結果画面(screens/results.rs)

**移植元:** python/wrc_log.py 355〜488 行(band_words, split_title, is_highlighted, parse_results)。`SPLIT_SEARCH = 40`。
- `parse_results(shot, known_stage: Option<&str>) -> Results { kind, mode, stage, weather, rows: Vec<ResultRow>, theoretical: BTreeMap<String,String> }`、`ResultRow { values: BTreeMap<String,String>(time, penalty, diff, split1…), driver, car, pos, mark, highlight: bool }`。
- 2 つの値がくっついた箱を按分する所(`fake` の Box)、`nearest_col` の 0.07、行の 0.025 / 0.022 / 0.035 などの数値はそのまま移す。

- [ ] **Step 1: テスト** — 結果画面の fixture すべてについて、Python の `parse_results(shot)`(known_stage なし)の rows(highlight を含む全項目)と stage・weather・mode・theoretical を一致させる。期待値は Task 1 の `dump_expected.py` に `"results": {name: parse_results の結果}` を足して書き出し直す(スクリプトを直して Step 4 を再実行し、expected_fixture.json もコミットし直す)。
- [ ] **Step 2〜4:** 失敗 → 実装 → 通る。
- [ ] **Step 5: コミット** 「結果画面(STANDINGS / SPLITS)の読み取りを追加」

---

### Task 5: 車の照合(cars.rs)

**移植元:** python/wrc_log.py 504〜565 行(load_car_table, strip_year, lookup_car, car_class, vehicle_car_name)。表は `data/cars.csv`(パスを引数で受け取る。テストではリポジトリの data/cars.csv)。
- [ ] **Step 1: テスト** — 次の入力で Python と同じ結果になること(期待値は Python で実行して書く):
  `lookup_car` に "Toyota GR Yaris Rally1 HYBRID '24"、"Toyota GR Yaris Rally1 HYBRID 24"、"Toyota GR Yaris Rally2"、"Fabia RS Rally2"、"Skoda Fabia RS Rally2"、"" 、"Unknown Car"。`vehicle_car_name` に、car_names=["WRX STI NR4"], makers=["SUBARU"], year="2021" / car_names=["A110 1600 S"], makers=["Alpine"] / car_names=["Rally1 HYBRID"], makers=["Toyota GR Yaris"], year="2023"(などを Python で確かめて 5 例)。
- [ ] **Step 2〜4, 5: コミット** 「車の表との照合を追加」

---

### Task 6: 1 走 1 行にまとめる(runs.rs)

**移植元:** python/wrc_log.py 567〜725 行(collect_vehicles, build_runs, fill, same_car, find_same_run, split_items, find_recent_run, check_run)と、python/db.py の is_retired。`SPLIT_ATTACH_MINUTES = 30`。
- `build_runs(shots: &[Shot], car_table) -> (Vec<Run>, Vec<String>)`。`Run` は taken_at, shots(ファイル名), mode, stage, weather, car, driver, time, pos, penalty, diff, mark, theoretical_best, splits: BTreeMap<u32,String>, surface, distance_km, elevation_m, rally, manufacturer, year, drivetrain, power_bhp, engine_cc, cylinders, weight_kg, car_class, retired, check, source(Ps5/Pc。その走行のスクショのどれかが PC なら Pc)。
- `Run::field(name) -> Option<String>` で Python のキー名("split3" など)の値を返す。
- [ ] **Step 1: テスト(`tests/runs.rs`)** — 公開 fixture の Shot から `build_runs` と `collect_vehicles` を作り、`expected_fixture.json` の runs・warnings・vehicles と比べる。比べる項目: runs は Python の各 run の全キー(`time_sec` は除く。値の空文字と None は同じとみなす)。vehicles は SPEC_KEYS と car。
- [ ] **Step 2〜4:** 失敗 → 実装 → 通る。
- [ ] **Step 5: コミット** 「スクショから 1 走 1 行にまとめる処理を追加」

---

### Task 7: DB に保存する(store.rs)

**移植元:** python/db.py 351〜481 行(run_key, _stage_id, _car_id, save_runs)と 396〜418 行(update_car_specs)。v6 の違い: runs.source に Run.source を入れる('ps5' / 'pc')。`pending_memos` は v1 からの移行用なので移さない。
- `save_runs(con, &[Run]) -> SaveReport { added, updated, removed, stale_kept, added_keys: Vec<String> }`(added_keys は ④ の「新しい走行」の表示に使う)。
- `update_car_specs(con, &[VehicleSpec]) -> usize`。
- [ ] **Step 1: テスト(`tests/store.rs`)** — (a) 公開 fixture の runs を空の DB(db::connect + master::sync)に保存 → v_runs の件数・タイム・区間・source が runs と一致。(b) もう一度保存しても件数が増えない(updated)。(c) メモを書いた走行が、次の保存で runs に無ければ stale = 1 で残り、メモの無い走行は消える。(d) origin = 'csv' の行は消えない。
- [ ] **Step 2〜4, 5: コミット** 「走行を DB に保存する処理を追加」

---

### Task 8: OCR(ocr.rs)とモデルの取得

**Files:** Create `app/core/src/ocr.rs`、`app/scripts/fetch_ocr_models.sh`。`app/core/Cargo.toml` に `rapidocr-core = { version = "0.3", default-features = false, features = ["load-dynamic"] }`、`image = "0.25"`。`.gitignore` に `app/models/` を足す。

- `fetch_ocr_models.sh`: `app/models/` に 4 つのファイルを curl で取り、SHA-256 を確かめる。URL と SHA-256 は `~/.cargo/registry/src/*/rapidocr-core-0.3*/src/model.rs` の PPOCRV6_SMALL と cls の定義から写す(試作の `scratchpad/ocrspike/models/` にあるものと同じ。手元ではそこから cp してもよいが、スクリプトは URL から取る形にする)。
- `pub struct OcrEngine`:`OcrEngine::new(models_dir: &Path, ort_lib: &Path) -> Result<Self>`(`OcrRuntime::load_from(ort_lib)` を 1 回だけ呼ぶ。2 回目以降は既存の runtime を使う。`intra_threads = available_parallelism()`)。
- `pub fn read_image(&mut self, path: &Path) -> Result<CacheData>` — Python の run_ocr + ocr_region(SPEC_REGION, NAME_REGION) と同じ。
  1. 画像を開いて RGB に。16:9(±1%)なら 1920×1080 に縮める(Lanczos3)。
  2. 16:9 でなければ PC 版(試験的): 中央の最大の 16:9 を切り出して 1920×1080 にする。その画像で見出し(`header` の範囲)に文字が無ければ、左上に寄せた 16:9 で試す。どちらも見出しが無ければ `Err(NotWrcAspect)`。`source = Pc`。16:9 でも解像度が 1920×1080 / 3840×2160 以外なら `source = Pc`。
  3. 全体を OCR → boxes(座標は 0〜1、小数 4 桁、score 3 桁に丸める)。
  4. left_strip: 縮めた画像の x = 幅の 5.0〜5.8% の帯の、行ごとの RGB 平均(整数に切り捨て)。
  5. spec_boxes / name_boxes: classify が Vehicle のときだけ、元の解像度(PC 版は切り出した後の元の解像度)から各範囲を切り出して OCR。
- `pub fn quick_header(&mut self, path) -> Result<Option<Kind>>` — 画像の左上(横 0〜40%・縦 0〜12%)だけを OCR して、WRC の見出し(VEHICLE SELECT / SERVICE AREA / RESULT / LEADERBOARD / 'RALLY' のロゴ)があれば Some。images.rs のふるい分けで使う。
- **テスト:** OCR はモデルと ONNX Runtime が要るので、環境変数 `TITANOKORYS_ORT`(ライブラリのパス)と `app/models/` が揃っているときだけ動かし、無ければ飛ばす(`#[test]` の中で early return し、eprintln で理由を出す)。(a) 作り物の画像: 白地に黒で "STAGE RESULTS" を左上に描いた 1920×1080 の PNG(`imageproc::drawing::draw_text_mut` が要るなら、代わりに公開 fixture に対応するスクショは無いので、`ab_glyph` などを足さずに済むよう、黒い四角だけの画像で「箱 0 個でも落ちない」ことを確かめる)。(b) PC 版の切り出し: 1920×1080 の画像を 2560×1080(21:9)の中央に貼った画像と、元の画像で、`crop_16_9` が同じ 1920×1080 を返す(OCR なしでテストできる関数に分ける)。(c) 作者の実データ(private があるとき): スクショ 3 枚を読ませ、`scratchpad/ocrspike/rscache` の同じ sha の JSON と boxes が一致する(試作と同じ設定なので同じになるはず。無ければ飛ばす)。
- [ ] **コミット** 「OCR(rapidocr-core、公式の ONNX Runtime を読み込む)を追加」

---

### Task 9: WRC の画像を選ぶ(images.rs)

**中身(設計書 3.「WRC の画像の選び分け」):**
- `pub fn wrc_folder(dir) -> Option<PathBuf>`: dir の中(dir 自身を含め 3 階層まで)に、名前を `norm_key` で比べて `easportswrc` になるフォルダがあればそれ。
- `pub fn candidates(dir) -> Vec<PathBuf>`: wrc_folder があればその中、無ければ dir の中を再帰的に。拡張子 png / jpg / jpeg(大小無視)。隠しフォルダは見ない。
- `pub fn is_16_9(w, h) -> bool`(±1%)。
- `pub struct Scan { new: Vec<PathBuf>, known: usize, skipped: usize }`、`pub fn scan(dir, data_dir, con, header_check: impl FnMut(&Path) -> Option<bool>) -> Scan`:
  - 既にアプリの screenshots にあるもの(sha1 が同じ)は known。sha1 の計算を毎回しないよう、DB の `skipped_images` と同じ形の表 … は増やさず、アプリの screenshots のファイル名 + 大きさで先に照らし、一致しないものだけ sha1 を比べる。
  - wrc_folder が無いときだけ、`skipped_images`(path, size, mtime)にあるものは飛ばし、それ以外は `header_check`(= OcrEngine::quick_header)で WRC かを確かめる。WRC でなければ skipped_images に足す。
- `pub fn copy_into(paths, data_dir) -> Vec<PathBuf>`: `data_dir/screenshots/<元の親フォルダ名>/<ファイル名>` にコピー。同じ名前で中身が違うときは `_2` などを付ける。
- `pub fn create_wrc_folder(dir) -> PathBuf`: `dir/EA SPORTS WRC` を作って返す。
- **テスト:** tempdir に「EA SPORTS™ WRC」フォルダのある構成・無い構成・21:9 の画像・テキストファイル・隠しフォルダを作り、選ばれるものを確かめる。header_check はクロージャで差し替え、2 回目の scan では呼ばれない(skipped_images が効く)ことを確かめる。
- [ ] **コミット** 「フォルダから WRC の画像を選ぶ処理を追加」

---

### Task 10: 取り込みの流れ(ingest.rs)と確認用のコマンド、作者の実データでの答え合わせ

**中身:**
- `pub struct Paths { data_dir, models_dir, ort_lib, master_dir }`。
- `pub fn ingest(paths, con, src_dir: Option<&Path>, progress: impl FnMut(Progress), cancel: &AtomicBool) -> Result<Report>`:
  1. src_dir があれば `images::scan` → `copy_into`。
  2. `data_dir/screenshots` の全画像について、キャッシュ(`data_dir/ocr_cache/<sha1>.json`)を読み、無ければ OCR して書く(progress に「n / N 枚 ・ 読み取り中: <画面の種類>(<ステージ名>)」の材料を渡す。cancel が立ったら、そこまでのキャッシュを残して止める)。
  3. `runs::build_runs` → `store::save_runs`、`runs::collect_vehicles` → `store::update_car_specs`。
  4. `Report { added_runs: Vec<RunSummary>, pb_updates: usize, warnings: Vec<String>, time_warnings, skipped_non_wrc, unsupported_aspect, known }`。自己ベスト更新は、追加された走行のうち、その (stage, car) で最速になったもの。
- `app/core/src/bin/titanokorys-cli.rs`: `titanokorys-cli ingest --data <dir> --models <dir> --ort <lib> [--from <dir>]`。結果の Report を人が読める形で出す。
- **テスト(`tests/ingest.rs`):** OCR 無しで流れを確かめる。data_dir に公開 fixture の JSON を ocr_cache として置き(sha1 の代わりに、テスト用に「画像の sha1 → キャッシュ」の対応を作れるよう、ingest の OCR 部分を trait で差し替えられるようにする)、ダミーの画像ファイルを screenshots に置いて ingest → DB の走行数が expected_fixture.json の runs の数と同じ。
- **作者の実データでの答え合わせ(`tests/parity.rs`、private があるときだけ):** tempdir を data_dir にし、`private/Screenshots` を screenshots に、`private/ocr_cache` を ocr_cache にコピー(または symlink)。ingest(OCR は呼ばれない。キャッシュが全部ある)→ build_runs の結果を `private/expected_real.json`(Task 1)の runs と項目ごとに比べる(Task 6 と同じ比べ方)。さらに、DB の v_runs(origin = 'screenshot')を、`private/wrc.db` の v_runs(origin = 'screenshot')と run_key・time・split1〜16・car・stage で比べる。
- **作者のアプリのデータで実行(手で):**
  ```bash
  cd app && cargo run -q -p titanokorys_core --bin titanokorys-cli -- ingest --data ~/.local/share/io.github.titanokorys --models models --ort ~/work/myProject/Titanokorys/.venv/lib/python3.14/site-packages/onnxruntime/capi/libonnxruntime.so.1.32.0 --from ~/work/myProject/Titanokorys/private/Screenshots
  ```
  Expected: Python 版の取り込みで増えた分(2026-12-16 時点で screenshots が 207 → 226 枚)が新しい走行として入り、走行数が `private/wrc.db` と同じになる(`sqlite3 … "select count(*) from runs where stale=0"` を両方で比べる)。キャッシュの無い新しい画像は Rust の OCR で読まれる(1 枚 7 秒前後)。
- [ ] **コミット** 「取り込みの流れと確認用のコマンドを追加」

---

## 完了の目安(② 全体)

- `cargo test --workspace` が通る(OCR の実物のテストは、モデルと ONNX Runtime があるときだけ)。
- 公開 fixture で、画面の判定・結果画面の読み取り・走行のまとめ・車の諸元が Python 版と一致する。
- 作者の実データで、キャッシュから作り直した走行が Python 版と一致する(parity)。
- `titanokorys-cli ingest` で、作者のアプリのデータに新しいスクショの走行が入る。
- `git ls-files` に実名・スクショ・個人の DB が無い。
