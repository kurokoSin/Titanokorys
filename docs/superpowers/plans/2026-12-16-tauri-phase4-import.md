# Tauri 版 ④ 取り込み画面 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** アプリの中から、スクショの取り込みとペースノートの取り込みを指示できる「取り込み」画面を作る(設計書 3 節)。

**Architecture:** 画面の HTML は ③ と同じく core の router が返す(`/import`)。ボタンの操作は Tauri のコマンド(`invoke`)で受け、取り込みは別スレッドで動かして、進み具合を Tauri のイベントで画面に送る。取り込みの中身は ② の `ingest`(core)をそのまま使う。ペースノートの取得と読み取りは core の新しいモジュール `pacenotes.rs`。設定(前回のフォルダ・自動検知のトグル)は ① の `settings.rs`。

**Tech Stack:** Tauri 2(`tauri-plugin-dialog` でフォルダを選ぶ、`tauri-plugin-opener` でフォルダを開く)、`notify`(フォルダの変更の通知)、`ureq`(ペースノートの取得。同期でよい。rustls)、既存の core。

**設計書:** `docs/superpowers/specs/2026-12-15-tauri-app-design.md` の 3 節(取り込み画面)全体。メニューの順は `取り込み / 走行一覧 / ステージ別 / 練習の分析 / 車種`(言語の切り替えは ⑤ で足す)。

**共通の約束:**
- 画面の文言はこの回も日本語(英語化は ⑤)。設計書 3 節の文言をそのまま使う。
- ③ の答え合わせ(Python と同じ HTML)は崩さない。メニューに「取り込み」を足すと全画面の HTML が Python と変わるので、答え合わせの比較では「取り込み」のリンク 1 つと、ペースノートの案内の 1 行(下の Task 6)を取り除いてから比べる(`common/pages.rs` の normalize の前に、決めた目印の要素を消す処理を足す。目印: `data-tauri-only` 属性を付けた要素を丸ごと消す)。スナップショットは消した後の形で保存する。
- DB への書き込み: 取り込みは別スレッドで、DB に別の接続を開いて書く。画面側の接続と取り合わないよう、両方の接続で `PRAGMA busy_timeout = 5000` と `PRAGMA journal_mode = WAL` にする(db::connect で設定)。
- テストは GUI 無しで書ける所(core)を厚くし、Tauri のコマンドは薄くする。

---

### Task 1: 取り込みの状態を持つ部品(core `import_state.rs`)

- 取り込み画面に出す状態をまとめる: `ImportStatus { folder: Option<String>, folder_exists: bool, auto_detect: bool, counts: Option<Counts>, running: Option<RunningInfo>, last_report: Option<Report> }`、`Counts { new_wrc, known, other }`。
- 数える処理 `count_new(folder, data_dir, con, header_check, cancel) -> Counts`: ② の `images::scan` を「コピーしない」形で使う(scan に dry-run を足すか、scan の結果だけを使う)。WRC のフォルダがある場合は見出しの OCR をしない。無い場合は `skipped_images` に無い候補だけ見出しを OCR する(一度見たものは覚える)。
- 自己ベスト更新・新しい走行の一覧は ② の `Report` をそのまま使う。各走行の 1 走の詳細の URL を付ける。
- 注意の文に、直し方の一言を付ける関数 `hint_for(warning) -> Option<&str>`: スプリット欠け → 「SPLITS の『5-8』のページも撮ると埋まります」、表に無い車 → 「車両選択画面も撮ると、車名を照合できます」、撮影時刻を更新日時で補った → 「ダウンロードした画像だと時刻がずれます」、WRC でない・読めない比 → 「PS5 のスクショか確かめてください」。② の warnings の文言を見て、当てはまるものに付ける。
- テスト: 偽の header_check で数える(WRC フォルダあり・なし)、hint_for。

### Task 2: 取り込み画面の HTML(`/import`)

- `app/ui/templates/import.html`(base.html を継ぐ)。設計書 3 節と、会話で決めた形:
  - スクショの欄(主役・大きく上): フォルダのパスと小さめのリンク「別のフォルダを選ぶ」、トグル「自動で新しい画像を探す」、主ボタン「取り込む(新しい WRC の画像 N 枚)」と添え書き「取り込み済み M 枚・ほかの画像 K 枚は対象外」、オフのときのボタン「新しい画像を探す」、フォルダが無いときの文「前回のフォルダ(…)が見つかりません。つなぐと自動で探し直します ・ 別のフォルダを選ぶ」、WRC のフォルダが無いときのリンク「WRC 用のフォルダを作る」。
  - 進み具合の欄(取り込み中だけ): 棒と「7 / 12 枚 ・ 読み取り中: 結果画面(Vellavere)」、ボタン「止める」。押した瞬間にボタンを「取り込み中…」に変える。
  - 結果の欄(終わったあと): 1 行目に太く「新しい走行 3 件 ・ 自己ベスト更新 1 件」、各走行の行(ステージ・車・タイム・印、1 走の詳細へのリンク)、その下に注意(直し方の一言付き)。
  - ペースノートの欄: 取り込み済みなら 1 行「ペースノート: 264 コース取り込み済み ・ 取り込み直す」。まだなら説明付き(区間の帯と弱点の分析に使う・取得元 koenvh.nl/wrc へのリンク・ボタン「koenvh.nl から取り込む」と「ダウンロード済みのフォルダから読む」・途中で切れたときの「続きから取り込む」)。
- 画面の JS は `window.__TAURI__.core.invoke` と `window.__TAURI__.event.listen` を使う(tauri.conf.json の `app.withGlobalTauri: true`)。JS はこの画面のテンプレートの中に置く。色だけに頼らない(設計書・既存画面と同じく文字でも示す)。
- base.html のメニューの先頭に「取り込み」(`data-tauri-only`)と、新しい画像があるときの件数の印。
- テスト: 状態ごと(フォルダ未設定・フォルダ無し・数え済み・取り込み中・結果あり・ペースノートあり/なし)に HTML を描き、主な文言があることを確かめる。

### Task 3: Tauri のコマンドとイベント(src-tauri)

- `tauri-plugin-dialog`、`tauri-plugin-opener` を足す(capabilities に必要な権限)。
- コマンド: `import_status`、`choose_folder`(ダイアログで選び、数え直す。設定には「取り込みに成功したとき」だけ保存する)、`set_auto_detect(bool)`(設定に保存)、`count_now`、`start_import`(別スレッドで ingest。進み具合を `import-progress` イベントで送る。終わったら `import-done` に Report を載せる。成功したら last_import_dir を保存)、`cancel_import`、`create_wrc_folder`(作って opener で開き、以後その中を見る)。
- OCR の場所: モデルは `resource_dir/models`(開発中は `app/models`)、ONNX Runtime は `resource_dir/onnxruntime/<OS のライブラリ名>`(開発中は環境変数 `TITANOKORYS_ORT`。無ければ、取り込みを押したときに分かりやすい注意を出す)。配布物への同梱は ⑤。
- 取り込み中に画面を移っても処理は続く(状態は AppState に持ち、`/import` を開き直すと進み具合が出る)。
- テスト: コマンドの中身は core の関数を呼ぶだけにして、core 側でテストする。手で: 起動して取り込み画面が出て、エラーが無いこと(stderr)。

### Task 4: 自動検知(notify)

- トグルがオンのとき: 起動時と、取り込み画面を開いたときに数える。フォルダを `notify` で見張り、画像が増えたら数え直して `import-counts` イベントを送る(メニューの印も更新)。フォルダが見つからないときだけ 3 秒おきに存在を確かめ、見つかったら数え直す。オフのときは何も見張らない。
- 見張りは 1 つだけ(フォルダを変えたら付け替える)。数え直しは連続した変更をまとめる(1 秒待ってから)。
- テスト: core 側に「変更の通知 → 数え直し」の部分をまとめ、tempdir に画像を足して数が増えることを確かめる(偽の header_check)。

### Task 5: ペースノート(core `pacenotes.rs`)

- 読み取り: Python 版 `python/tools/import_courses.py` の `parse_roadbook`(115〜124 行)と同じ: 見出し `<th colspan=2>名前 <span class="distance">(距離&nbsp;km)`、`<tbody>` の中の `<td>km</td><td>ノート</td>` の組。HTML の文字参照を戻し、空白をまとめる。
- どのステージのページか: `data/stages.csv` の `roadbook` 列(例 `IndonesiaRally01/00 Talao.html`)。master の同期で stages に roadbook を持たせるか、取り込みのときに stages.csv を読む。
- 取得: `https://koenvh.nl/wrc/roadbook/<roadbook 列を URL エンコード>`。1 ページずつ 0.5 秒あける。User-Agent は `Titanokorys (pacenote import)`。取れたページは `data_dir/pacenotes_cache/<roadbook>` に保存し、途中で切れても、次は保存済みを飛ばして続きから取る。
- フォルダから: 選んだフォルダの中の `roadbook/<roadbook 列>`(または選んだフォルダが roadbook そのもの)を読む。
- DB: ステージごとに pacenotes を入れ替え(stage_id, seq, km, note)。取り込み済みのコース数を返す。meta に `pacenotes_source`(koenvh / folder)と日時を残す。
- 進み具合と中断は ingest と同じ形(Progress / cancel)。Tauri のコマンド `import_pacenotes_web`、`import_pacenotes_folder`、イベント `pacenotes-progress` / `pacenotes-done`。
- テスト: 公開してよい作り物のロードブック HTML(2 ページ、`tests/fixtures/roadbook/`)で読み取り、DB に入ること。取得は HTTP を差し替えられるようにして(trait)、偽の取得でキャッシュ・再開・待ち時間の呼び出しを確かめる。本物の koenvh.nl への接続はテストでしない。
- 手で(作者の環境): `~/Documents/EASportsWRC/Course` をフォルダから読んで 264 コース入ることを確かめる(本物のサイトからの取得は、作者が画面で押して確かめる)。

### Task 6: ペースノートが無いときの案内

- ステージ画面の区間分析のタブ(帯の図の上)と、練習の分析の「弱点の傾向」の欄の先頭に、ペースノートが 1 件も無いときだけ 1 行: 「ペースノートを取り込むと、区間の帯と弱点の分析が出ます → 取り込み」(`/import` へのリンク)。要素に `data-tauri-only` を付ける(答え合わせで除くため)。
- テスト: ペースノートを消した DB でステージ画面・練習の分析にその 1 行が出て、ある DB では出ないこと。③ の答え合わせが(目印を除いて)一致したままであること。

### Task 7: 仕上げ

- 作者のアプリのデータで手で確かめる(コントローラーは起動して stderr を見る): 取り込み画面が出る、トグル・フォルダ選び・取り込み・ペースノートのフォルダからの取り込みが動く。
- CLAUDE.md(非公開)に、取り込み画面とペースノートの取り込みの要点を 2〜3 行。

## 完了の目安(④ 全体)

- `cargo test --workspace` が通り、③ の答え合わせ(公開・実データ)が一致したまま。
- 取り込み画面から、任意のフォルダのスクショを取り込める。進み具合と中断、結果と注意が出る。
- ペースノートをフォルダから 264 コース取り込め、Web からの取り込みは偽の取得でテスト済み。
