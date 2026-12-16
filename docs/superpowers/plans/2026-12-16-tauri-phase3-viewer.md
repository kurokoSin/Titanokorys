# Tauri 版 ③ 閲覧画面 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Python 版の閲覧画面(走行一覧・ステージ別・ステージ・1 走の詳細・練習の分析・車種・スクショ)を Tauri 版に移し、同じ DB から同じ HTML を出す。

**Architecture:** 画面の HTML は `app/core` の中で作る(`minijinja` のテンプレート + Rust に移したグラフ・分析)。URL の振り分けも core の `router::handle(Request) -> Response` に置き、Tauri の殻(`app://`)はそれを呼ぶだけにする。こうすると、画面の答え合わせを GUI 無しでテストできる。答え合わせは「同じ DB のコピーに対して、Flask(Python 版)と Rust の両方で同じ URL を描き、HTML を比べる」で行う。この回の文言は日本語のまま(英語化は ⑤)。

**Tech Stack:** Rust / minijinja(Jinja 互換。Python 版のテンプレートをほぼそのまま使う)/ rusqlite / image(サムネイル)。Python 側は答え合わせのためだけに使う(`python/webapp.py` の Flask の test client)。

**設計書:** `docs/superpowers/specs/2026-12-15-tauri-app-design.md`(2. 画面の出し方、4. 日本語と英語)

**移植の約束(全タスク共通):**
- 移植元: `python/webapp.py`(548 行)、`python/charts.py`(1093 行)、`python/insights.py`(759 行)、`python/templates/*.html`(9 ファイル)。関数・計算・閾値・文言・SVG の組み立てを同じにする。HTML/SVG の文字列が Python と一致するのが完了の条件。
- テンプレートは `app/ui/templates/` に置き、Python 版からコピーして必要な所だけ直す。Flask 固有のもの: `url_for(...)` は Rust 側で同じ URL を返す関数 `url_for(endpoint, **kwargs)` をテンプレートに登録して置き換えずに使えるようにする。`request.args` は描画の文脈に `args` として渡す。Jinja と minijinja の違い(`loop` の属性、フィルタの名前、`|tojson`、`{% set %}` の範囲など)は minijinja の互換ドキュメントを見て合わせる。
- v6 の違い: `v_runs` の元スクショの列名は `source` → `shots`(`source` は 'ps5'/'pc')。テンプレートとコードで `source` を元スクショの意味で使っている所は `shots` にする。
- 数値の書式: Python の `f"{x:.1f}"`・`round()`・`statistics.median`・`quantile` と同じ結果にする(Rust の `{:.1}` は正しく丸めるので通常は一致。`round(x)` は偶数への丸め)。
- 乱数: `insights.py` は `random.Random(0)` / `random.Random(1)` と `rng.choices(seq, k=n)` を使う(弱点の幅のブートストラップ)。同じ数字を出すため、Python の `random` と同じ乱数(MT19937、`init_by_array`、`random()` = 53 ビット、`choices` = `floor(random() * n)`)を `app/core/src/pyrandom.rs` に作る。
- 答え合わせは各タスクで「そのタスクの画面の URL」を比べる(Task 1 の仕組みを使う)。公開のテスト用 DB と、作者の実データ(private があるときだけ)の両方で。
- 画面の振り分けは `router::handle(&Ctx, &Request) -> Response`。`Request { method, path, query: Vec<(String,String)>, body: Vec<u8> }`、`Response { status, content_type, headers, body }`。`Ctx { con: &Connection, data_dir, master_dir, … }`。

---

### Task 1: 答え合わせの仕組み

**Files:**
- Create: `private/tools/render_pages.py`(非公開)、`app/core/src/router.rs`(骨組み)、`app/core/tests/pages_parity.rs`
- Create: `app/core/tests/fixtures/pages_db.sql`(公開。テスト用の小さな DB の中身。Task 1 で作る)

- [ ] **Step 1: テスト用の DB を作る(公開してよいもの)。** ② の公開 fixture(`tests/fixtures/ocr`)から Rust の ingest で DB を作る(core の関数を使う小さなテストかスクリプト)。それに、表示の幅を広げるため、作り物の走行(同じステージ・車で 12 走、別の車で 3 走、リタイア 1 走、メモ 1 件、区間 8 つそろった走行 6 走)を足す。走行のタイムは作り物の値。`sqlite3 … .dump` の結果を `pages_db.sql` に保存(実名が無いことを grep で確かめる)。ペースノートは公開しないので、作り物のペースノートを 2 ステージ分だけ入れる(`R4 ⊕ L3`、`jct Rhp`、`Cr`、`!` などを混ぜた 30 行程度)。
- [ ] **Step 2: Python で描くスクリプト** `private/tools/render_pages.py <db> <out_dir> <urls.txt>`: `python/webapp.py` の `app` を import し、`app.config["DB_PATH"]` と `SHOT_DIR` を差し替えて、test client で各 URL の HTML を `out_dir/<番号>.html` に書く(urls.txt の順)。DB はコピーしてから渡す(Python の connect が v6 の DB の表示用の定義を作り直すため)。
- [ ] **Step 3: Rust 側の骨組み** `router.rs`: `handle` は今は `/` だけを ① の home に振り分ける。
- [ ] **Step 4: 比べる仕組み** `tests/pages_parity.rs`: (1) `pages_db.sql` から一時 DB を 2 つ作る(Rust 用と Python 用)。(2) URL の一覧(下の各タスクが足していく。最初は空)を、Python は `render_pages.py` を `.venv/bin/python` で呼んで、Rust は `router::handle` で描く。(3) 比べる前に、空白の連続を 1 つにまとめ、`>` と `<` の間の空白を消す。(4) 一致しない URL は、最初に違う位置の前後 200 文字ずつを出して失敗する。Python や `.venv` が無い環境(GitHub の CI など)では、この比較は飛ばす(公開のテストとしては、Rust の出力を保存したスナップショット `tests/fixtures/pages/*.html` と比べる形にする。スナップショットは Python と一致したものだけを保存する: 一致したら書き出す `UPDATE_SNAPSHOTS=1` の仕組み)。
- [ ] **Step 5: 作者の実データ版** `tests/pages_parity_real.rs`(private があるときだけ、`#[ignore]` にして手で回す): `private/wrc.db` のコピーを Python 用、それを v6 にしたコピーを Rust 用にして、URL 一覧(全ステージ画面のうち走行の多い 10 ステージ × 既定の車、走行一覧の 3 パターン、全 1 走の詳細ページの 20 件、/stages、/cars、/insights)を比べる。
- [ ] **Step 6: コミット** 「画面の答え合わせの仕組みを追加」

---

### Task 2: 共通の部品と走行一覧(/)

**移植元:** webapp.py 1〜140 行(フィルタ: laptime, when, day, by_day, hm, onoff, duration, duration_units, delta)、141〜170 行(to_sec, avg_speed, kmh)、235〜335 行(pb_updates, split_potential, index, search_text)、templates/base.html、_finder.html、index.html。
- `app/core/src/web/`(新): `mod.rs`(テンプレート環境、フィルタ、url_for、共通の文脈)、`index.rs`。① の `pages.rs` の home は消し、`/` を走行一覧にする。
- 走行一覧の部分取得(検索欄で打つたびに結果の部分だけを取り直す)も同じ URL・同じ HTML で動くこと。
- URL(答え合わせに足す): `/`、`/?q=gravel`、`/?rally=<公開 DB のラリー>`、`/?car_class=<クラス>`、`/?limit=200`、`/?q=存在しない語`。
- [ ] テスト → 実装 → 答え合わせが一致 → コミット「走行一覧の画面を移植」

### Task 3: ステージ別一覧(/stages)と車種(/cars)

**移植元:** webapp.py 336〜387 行、templates/stages.html、cars.html。
- URL: `/stages`、`/stages?q=ja`、`/cars`、`/cars?q=toyota`。
- [ ] テスト → 実装 → 一致 → コミット「ステージ別一覧と車種の画面を移植」

### Task 4: グラフの土台と、ステージ画面の推移・区間分析

**移植元:** charts.py の前半(Svg, point, path, ticks, end_labels, tip_attr, fmt_*, quantile, Run / load_runs / load_all_runs, CORNER_ANGLE, HAZARDS, hazards, section_bounds, section_kind, section_brief, course_compare, heat_thresholds と区間分析のヒートマップ、推移・自己ベストの更新履歴、verdict_trend / verdict_sections)、webapp.py 171〜234 行(progress_chart, time_chart, speed_chart)と 400〜456 行(stage_page)、templates/stage.html、_chart.html。
- `app/core/src/charts/`(新、ファイルを役割ごとに分ける: `svg.rs`、`runs.rs`、`course.rs`(ペースノート・区間)、`trend.rs`、`sections.rs`)。
- この Task ではステージ画面の「推移」「区間分析」タブまでを一致させる(安定性・条件別・全走行・ペースノートのタブは Task 5)。比べるときは、Task 5 の分のタブの中身を一時的に除いて比べてよい(比べる関数に除く範囲を渡せるようにする)。
- URL: 公開 DB の各ステージ × 各車(`/stage/<name>?car=<car>`)、ペースノートのあるステージと無いステージの両方。
- [ ] テスト → 実装 → 一致 → コミット「グラフの土台と、ステージ画面の推移・区間分析を移植」

### Task 5: ステージ画面の残り(安定性・条件別・全走行・ペースノート)

**移植元:** charts.py の後半(安定性の箱ひげ・分布・verdict_stability と見直す点、条件別・verdict_conditions、全走行の表、ペースノートのタブと帯)。
- URL: Task 4 と同じ(タブを除かずに全体を比べる)。
- [ ] テスト → 実装 → 一致 → コミット「ステージ画面の安定性・条件別・全走行・ペースノートを移植」

### Task 6: 1 走の詳細(/run/<id>)とスクショ(/shot/<name>)

**移植元:** webapp.py 457〜545 行、templates/run.html、charts.section_strip。
- POST でメモを保存し、`/run/<id>?saved=1` に 302 で戻す(Python と同じ)。Request の body はフォームの urlencoded。
- `/shot/<name>`: アプリのデータの `screenshots/` から同じ名前のファイルを探す(Python と同じく最初に見つかったもの)。既定は縮小 JPEG(1280×720 に収める、品質 85、`thumbs/<stem>.jpg` にキャッシュ。元画像より古ければ作り直す)、`?full=1` で元画像。見つからなければ 404。サムネイルのバイト列は Python と一致しなくてよい(大きさと形式だけテストする)。
- URL: 公開 DB の全走行の `/run/<id>`、リタイアの走行、メモ付きの走行。POST のテスト(メモが保存され、302 で戻る)。
- [ ] テスト → 実装 → 一致 → コミット「1 走の詳細とスクショの画面を移植」

### Task 7: 練習の分析(/insights)

**移植元:** insights.py 全体、webapp.py 388〜399 行(結果を data_key で覚えておく)、templates/insights.html。乱数は `pyrandom.rs`(Python の random と同じ)。
- [ ] Step 1: `pyrandom.rs` のテスト: `random.Random(0)` と `random.Random(1)` の最初の 10 個の `random()` の値、`choices(range(10), k=20)` の結果を Python で出して、テストに書く。
- [ ] Step 2 以降: insights の移植。URL: `/insights`。公開 DB では組が少なく「数が足りない」の表示になる部分が多いので、作者の実データ(Task 1 Step 5)でも必ず一致を確かめる(弱点の傾向・路面ごと・鍛えるステージ・優先度マップ・学習曲線・時間帯)。
- [ ] コミット「練習の分析の画面を移植」

### Task 8: Tauri の殻につなぐ

- `app/src-tauri/src/main.rs`: `app://` の要求をすべて `router::handle` に渡す(GET と POST、クエリ、本文)。302 の `Location`、画像の `Content-Type` をそのまま返す。
- メニューの `取り込み` は ④ で作るので、今は `/import` を「準備中」の 1 行の画面にする。
- `JA・EN` は ① のまま(画面の文言は日本語のまま。⑤ で英語化)。
- DB の接続は 1 本を Mutex で持つ(① のまま)。insights の結果の覚え方(data_key)は AppState に持つ。
- [ ] 手で確かめる: `cd app && cargo run -p titanokorys` で走行一覧が出て、各画面へ移れること(作者が窓で見る。コントローラーは起動時にエラーが無いことを確かめる)。
- [ ] コミット「閲覧画面を Tauri の殻につなぐ」

### Task 9: 作者の実データでの答え合わせ

- [ ] `cargo test --release -p titanokorys_core --test pages_parity_real -- --ignored` が全 URL で一致すること。一致しないものは原因を直す(Python 側の不具合に見えるものは、直さずに報告する)。
- [ ] CLAUDE.md(非公開)に Tauri 版の閲覧画面の確かめ方を 2〜3 行足す。

---

## 完了の目安(③ 全体)

- 公開 DB の全 URL で Rust と Python の HTML が一致し、スナップショットのテストが通る。
- 作者の実データの URL 一覧(Task 1 Step 5)で一致する。
- Tauri 版の窓で、全画面に移れてメモを保存できる。
