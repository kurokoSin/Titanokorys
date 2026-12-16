# Tauri 版 ⑤ 公開の準備 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 画面を日本語と英語で切り替えられるようにし、Windows と Linux のインストーラーを GitHub Actions で作れる形にして、README・ライセンス表記をそろえ、公開してよい状態にする。

**Architecture:** 文言は ① で用意した Fluent(`app/ui/locales/{ja,en}/main.ftl`)に移す。テンプレートは `t("キー")`、Rust で組み立てる文(グラフのひとこと総評・分析・取り込みの注意)は「キー + 値」に分けて `I18n` で引く。日本語の文言は今の表示と 1 文字も変えない(③ の Python との答え合わせを日本語で保つため)。配布物には OCR のモデルと公式の ONNX Runtime を同梱し、ライセンス文を添える。

**Tech Stack:** fluent-bundle、Tauri 2 の bundle(deb / AppImage / NSIS)、GitHub Actions(`tauri-apps/tauri-action`)。

**設計書:** `docs/superpowers/specs/2026-12-15-tauri-app-design.md` の 1 節(公開範囲)・4 節(日本語と英語)・5 節(配布)。

**この回で変える約束(作者の指示、2026-12-16):** Python 版(`python/`)は消さずに残す。設計書の「⑤ で Python 版を消す」を直す。main へのマージと GitHub への push・リリースの作成は、作者の指示があるまでしない(ワークフローのファイルは作るが、動かすのは push 後)。

---

### Task 1: 設計書と計画の更新

- 設計書の「⑤ で Python 版を消す」「③ で同じ結果が出るまでは…⑤ で消す」を「Python 版は残す(公開はしない)」に直す。データの場所・DB v6・WAL・PC 版の扱いなど、① 〜 ④ で決まったことのうち設計書と違っている所を直す(`git log` と各計画書の「逸脱」を見る)。
- コミット「設計書を ① 〜 ④ の結果に合わせて直す」

### Task 2: 言語の切り替えと、テンプレートの文言を翻訳ファイルへ

- メニューの最後に `JA・EN`(今の言語を太字、押した方の言語へ。`data-tauri-only`)。`/lang/<code>` は ① のとおり設定に保存して元の画面へ戻す(今は `/` へ戻している。`Referer` が無いので、リンクに `?back=<今のパス>` を付けて戻す)。
- `router::Ctx.lang` を使い、テンプレート環境に `t(key, **args)` と `lang` を渡す。
- 全テンプレート(base, _finder, _chart, index, stages, cars, stage, run, insights, import)の日本語の文言を `ja/main.ftl` に移し、`en/main.ftl` に英訳を書く。キーの名前は `画面-場所-意味`(例 `stage-tab-trend`)。
- 日本語で描いた HTML が今と同じであること(③ の答え合わせ、公開・実データ、スナップショット)を保つ。
- 英語で描いた画面のスナップショットを公開 DB で追加(`tests/fixtures/pages_en/`)。英語の画面に日本語(ひらがな・カタカナ・漢字)が残っていないかを調べるテスト(ただしコース名の日本語の読みの列は英語では出さない、国名は英語)。
- コミット「画面の文言を翻訳ファイルに移し、英語に切り替えられるようにする」

### Task 3: Rust で組み立てる文の翻訳

- 対象: `charts/verdict.rs`・`consistency.rs`・`conditions.rs`・`sections.rs`・`course.rs`(区間の性格・注意する要素の名前)・`trend.rs`、`insights/*`(弱点・鍛える・優先度・学習曲線・時間帯のひとことと注)、`import_state::hint_for`、`ingest` の注意、`web/*` で作っている表示用の文字列(日付の書式「日時不明」など)、グラフのツールチップ(`tip_attr` の中身)、軸のラベル(「本目」「秒」など)。
- 文を「キー + 値」にし、`I18n` で引く。数値の書式は今のまま(日本語の出力が変わらないこと)。英語は単数・複数を Fluent で書き分ける。
- 国名: `stages.csv` の `country_en` を DB に入れる(rallies に `country_en` 列。DB v7 への移行: `ALTER TABLE rallies ADD COLUMN country_en TEXT`、master の同期で入れる。移行のテストを足す)。英語の画面では country_en を出す。検索欄は両方の国名で引ける。
- コースの日本語の読み(推定)は日本語の画面だけで出す。
- テスト: 日本語の答え合わせが一致したまま。英語のスナップショットを更新し、英語の画面に日本語が残っていないこと。
- コミット「グラフの総評・分析・取り込みの文を翻訳ファイルに移す」

### Task 4: 起動の失敗を知らせる、画面の安全設定(CSP)

- 起動時(`setup`)の失敗(DB が開けない・マスタが読めない・データの場所が作れない)を、ダイアログ(`tauri-plugin-dialog` の message)で知らせてから終わる。Windows のリリース版はコンソールが無いため。データの場所に `titanokorys.log` も書く。
- `tauri.conf.json` の `csp` を設定: `default-src 'self' app: http://app.localhost; img-src 'self' app: http://app.localhost data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost`(Tauri 2 の ipc の書き方は docs を見て合わせる)。全画面がこの設定で動くこと(起動して stderr とコンソールにエラーが無いこと。WebKit のコンソールは見られないので、Rust 側で `on_page_load` かイベントで JS のエラーを拾う仕組みを入れてもよい)。
- コミット「起動の失敗を知らせ、画面の安全設定を入れる」

### Task 5: 配布物に OCR のモデルと ONNX Runtime を入れる

- `app/scripts/fetch_onnxruntime.sh`(Linux/macOS 用の sh と、Windows の CI 用の PowerShell `fetch_onnxruntime.ps1`): Microsoft の公式リリース(GitHub `microsoft/onnxruntime` の `onnxruntime-linux-x64-<版>.tgz` / `onnxruntime-win-x64-<版>.zip`)を取り、ライブラリと `LICENSE`・`ThirdPartyNotices.txt` を `app/src-tauri/resources/onnxruntime/` に置く。版は rapidocr-core / ort が求める API の版以上(1.2x 以上。`ort` の docs で確認)を定数で固定し、SHA-256 を確かめる。手元では作者の CPU(AVX 無し)で公式版が動くことは確認済み(.venv のもの)。
- モデル: `fetch_ocr_models.sh` を `app/src-tauri/resources/models/` にも置けるようにする(引数で出力先)。PaddleOCR のライセンス(Apache-2.0)の文を `resources/models/LICENSE` に。
- `tauri.conf.json` の `bundle.resources` に `resources/onnxruntime/*` と `resources/models/*` を足す。`.gitignore` に `app/src-tauri/resources/onnxruntime/` と `.../models/`(ダウンロードするもの)。
- 起動時の OCR の場所: リリース版は `resource_dir/models` と `resource_dir/onnxruntime/<ライブラリ名>`(④ で用意済み)をフルパスで読む(Windows の System32 の古い onnxruntime.dll を拾わないため)。
- Linux で `cargo tauri build --bundles deb,appimage` を手元で 1 回作り、作った AppImage(または deb を展開したもの)を起動して、OCR が resources から読めること(`titanokorys-cli` 相当の確認でよい: 1 枚だけ OCR。作者の指示により OCR は最終レビューでまとめて行うので、ここでは読み込みまで)を確かめる。
- `THIRD_PARTY_NOTICES.md`(リポジトリ直下): ONNX Runtime(MIT)、PaddleOCR のモデル(Apache-2.0)、rapidocr-core(Apache-2.0)、Tauri ほか主な crate(`cargo about` か `cargo license` で一覧を作る。入っていなければ手で主なものだけ)。
- コミット「配布物に OCR のモデルと ONNX Runtime を同梱する」

### Task 6: アイコン

- 仮のアイコン(橙の丸)を、Titanokorys(カンブリア紀の放射歯類。平たい頭部の甲皮)をもとにした簡単な図形のアイコンに替える。SVG を手で書き、`cargo tauri icon` で各サイズを作る。ゲームや実在のロゴに似せない。
- コミット「アイコンを作る」

### Task 7: GitHub Actions

- `.github/workflows/build.yml`: `workflow_dispatch` と、タグ `v*` の push で動く。ubuntu-22.04 と windows-latest の matrix。手順: checkout → Rust → (ubuntu) apt で Tauri の依存 → モデルと ONNX Runtime を取得するスクリプト → `cargo test --workspace`(Python の答え合わせは無い環境なのでスナップショットで比べる)→ `tauri-apps/tauri-action` でビルドし、成果物(artifact)として上げる。タグのときだけ下書きのリリース(draft)を作る。
- `.github/workflows/test.yml`: push / pull_request で `cargo test --workspace` と `cargo clippy`(ubuntu のみ)。
- ローカルでは動かせないので、YAML の書式だけ確かめる(`actionlint` があれば使う。無ければ Python の yaml で読めることだけ)。
- コミット「GitHub Actions でテストとビルドをする」

### Task 8: README とライセンス表記

- `README.md`(英語)と `README.ja.md`(日本語)。中身(設計書 4 節):
  - 何をするアプリか(PS5 版 EA SPORTS WRC の結果画面のスクショから走行を記録し、グラフと練習の分析を見る)。画面の説明は文で(スクショの画像はゲーム画面を含むので載せない)。
  - 非公認・無関係: EA・Codemasters・WRC・各自動車メーカーとは無関係の非公式ツール。名前は説明のためだけに使う。
  - MIT・自己責任・無保証。
  - 対応範囲: PS5 版の英語表示の画面。PC 版は試験的(未検証)。
  - 使い方: PS5 でスクショ → USB にコピー → 取り込み画面でフォルダを選ぶ → 取り込む。撮る画面(結果の STANDINGS / SPLITS、車両選択、サービスエリア)。SPLITS は区間が多いとページが分かれるので全ページ撮ること。
  - ペースノート: 取得元 https://koenvh.nl/wrc/(作者の名前は書かない。サイトに記載が無いため)。リポジトリには含めない。取り込み画面から取得するか、ダウンロードしたフォルダを読む。
  - `stages.csv` の出典: EA 公式のロケーション一覧を元に手で作成・一部修正。日本語の読みは推定。`car_specs.csv`: ゲームの車両選択画面から読み取った値。
  - データの置き場所(Linux `~/.local/share/io.github.titanokorys/`、Windows `%APPDATA%\io.github.titanokorys\`)とバックアップの仕方(フォルダごとコピー)。
  - Windows の SmartScreen の警告(署名していないため。「詳細情報」→「実行」)。
  - ソースからのビルド: Rust、Linux の依存(apt の行)、`app/scripts/fetch_ocr_models.sh`・`fetch_onnxruntime.sh`、`cargo tauri build`。
  - 同梱する第三者のソフトウェア: `THIRD_PARTY_NOTICES.md` へ。
- コミット「README を書く」

### Task 9: 公開前の確認

- `git ls-files` の全ファイルを対象に: 作者の PSN 名・本名・メールアドレス・ホームのパス(`/home/`)・`private/` の中身・スクショ・DB・OCR キャッシュが無いこと。`tests/fixtures` に実名が無いこと(Player N だけ)。ペースノートの本物のページの写しが無いこと(テスト用は作った文)。
- `cargo test --workspace`・clippy、③ の答え合わせ(日本語・公開・実データ)、英語の画面のスナップショット。
- 起動の確認(`timeout 20`、stderr)。
- 結果を作者に報告する文をまとめる(push・リリースは指示待ち)。

## 完了の目安(⑤ 全体)

- 画面を JA・EN で切り替えられ、英語の画面に日本語が残っていない。日本語の画面は Python と一致したまま。
- リポジトリに公開してはいけないものが無い。README・LICENSE・THIRD_PARTY_NOTICES がそろう。
- Linux のインストーラーを手元で作れ、OCR のモデルと ONNX Runtime が同梱される。Windows は CI で作る準備ができている(push 後に確かめる)。
