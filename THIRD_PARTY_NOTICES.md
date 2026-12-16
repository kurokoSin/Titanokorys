# サードパーティのライセンス表記

Titanokorys(EA SPORTS WRC の結果画面のタイムを記録するアプリ)が使う、ほかの人が作ったものの表記です。
配布版(インストーラー)には、下の「同梱するもの」を入れ、そのライセンスの文も一緒に入れます。

## 同梱するもの

| 名前 | 版 | ライセンス | 入る場所(配布版) | 取り方 |
|---|---|---|---|---|
| ONNX Runtime(Microsoft) | 1.32.0 | MIT | `resources/onnxruntime/`(`LICENSE`・`ThirdPartyNotices.txt` も入る) | `app/scripts/fetch_onnxruntime.sh` / `.ps1`(SHA-256 を確かめる) |
| OCR のモデル(PaddleOCR の PP-OCRv6 / PP-OCRv4 を ONNX に変換したもの。RapidOCR 経由) | PP-OCRv6 small・PP-OCRv4 cls・辞書 | Apache License 2.0 | `resources/models/`(`LICENSE` に Apache-2.0 の文と出典) | `app/scripts/fetch_ocr_models.sh`(SHA-256 を確かめる) |

- ONNX Runtime の著作権: Microsoft Corporation。全文は `LICENSE` を見てください。
- OCR のモデルの著作権: PaddlePaddle Authors(PaddleOCR)。変換と取り出しは RapidOCR(Apache License 2.0)。

## 同梱しないが、使うもの

- **WebKitGTK**(Linux)/ **WebView2**(Windows): 画面を描く Web の部品。Tauri が使う。Linux では、システムに入っている WebKitGTK を使い、アプリには入れません(WebKitGTK は LGPL 2.1 以降)。
- **ペースノート**(koenvh.nl): アプリの「取り込み」から、利用者が自分で取りに行くもの。配布には入れません。取得元のサイトにライセンスの記載はありません。

## Rust のクレート(主なもの)

配布版に入るクレートすべて(推移的な依存を含む)のライセンスと、そのライセンス文は [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) にあります。このファイルは `python3 app/scripts/gen_third_party_licenses.py` で作り直し、配布版(インストーラー)の resources にも入ります。下の表は主なものの抜粋です。

| クレート | 版 | ライセンス | 使う場所 |
|---|---|---|---|
| tauri | 2.13.1 | Apache-2.0 OR MIT | 殻(画面・ウィンドウ) |
| tauri-build | 2.8.1 | Apache-2.0 OR MIT | ビルド |
| tauri-plugin-dialog | 2.9.0 | Apache-2.0 OR MIT | 起動の失敗・フォルダを選ぶダイアログ |
| tauri-plugin-opener | 2.7.3 | Apache-2.0 OR MIT | フォルダを開く・案内の URL を開く |
| rapidocr-core | 0.3.1 | Apache-2.0 | OCR(ONNX Runtime を読む) |
| ort / ort-sys | 2.0.0-rc.15 | MIT OR Apache-2.0 | rapidocr-core の ONNX Runtime の呼び出し(load-dynamic で同梱のライブラリを読む) |
| rusqlite | 0.44.0 | MIT | データベース(SQLite を同梱して静的に組み込む。SQLite はパブリックドメイン) |
| minijinja | 3.1.0 | Apache-2.0 | 画面のテンプレート |
| fluent-bundle | 0.16.0 | Apache-2.0 OR MIT | 翻訳(日本語・英語) |
| unic-langid | 0.9.6 | MIT OR Apache-2.0 | 言語の識別子 |
| image | 0.25.10 | MIT OR Apache-2.0 | 画像の読み書き |
| notify | 9.0.0 | CC0-1.0 | フォルダの見張り |
| ureq | 3.6.0 | MIT OR Apache-2.0 | ペースノートの取得(https) |
| serde / serde_json | 1.0.230 / 1.0.157 | MIT OR Apache-2.0 | 設定・通信の形式 |
| regex | 1.13.2 | MIT OR Apache-2.0 | 文字の照合 |
| chrono | 0.4.46 | MIT OR Apache-2.0 | 日時 |
| csv | 1.4.0 | Unlicense OR MIT | マスタ・書き出し |
| anyhow | 1.0.105 | MIT OR Apache-2.0 | 失敗の扱い |
| sha1 / hex | 0.11.0 / 0.4.3 | MIT OR Apache-2.0 | 画像の中身の識別 |
| sys-locale | 0.3.2 | MIT OR Apache-2.0 | OS の言語 |
| unicode-normalization | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 | 探す欄の文字の照合 |
| kamadak-exif | 0.6.2 | BSD-2-Clause | 画像の撮影時刻 |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | テスト |
