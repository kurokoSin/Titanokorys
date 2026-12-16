//! 翻訳ファイルとテンプレートの対応。テンプレートの t("キー") は、日本語と英語の両方にあること。
//! 逆に、翻訳ファイルのキーはどれかのテンプレートで使われていること(使われない文言を残さない)。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;

fn ui_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui")
}

/// 翻訳ファイルのキー(「キー = 値」の行。複数行の値の続きは含まない)。
fn keys_of(ftl: &str) -> BTreeSet<String> {
    let re = Regex::new(r"^([a-z][a-z0-9-]*) =").unwrap();
    ftl.lines().filter_map(|l| re.captures(l).map(|c| c[1].to_string())).collect()
}

/// テンプレートで t("キー") と書かれているキー。
fn keys_used_by_templates() -> BTreeSet<String> {
    let re = Regex::new(r#"\bt\(\s*["']([a-z][a-z0-9-]*)["']"#).unwrap();
    let mut keys = BTreeSet::new();
    for entry in fs::read_dir(ui_dir().join("templates")).unwrap() {
        let text = fs::read_to_string(entry.unwrap().path()).unwrap();
        for c in re.captures_iter(&text) {
            keys.insert(c[1].to_string());
        }
    }
    keys
}

fn read_ftl(lang: &str) -> String {
    fs::read_to_string(ui_dir().join("locales").join(lang).join("main.ftl")).unwrap()
}

#[test]
fn every_template_key_exists_in_both_languages() {
    let ja = keys_of(&read_ftl("ja"));
    let en = keys_of(&read_ftl("en"));
    let used = keys_used_by_templates();
    let missing_ja: Vec<_> = used.difference(&ja).collect();
    let missing_en: Vec<_> = used.difference(&en).collect();
    assert!(missing_ja.is_empty(), "日本語に無いキー: {missing_ja:?}");
    assert!(missing_en.is_empty(), "英語に無いキー: {missing_en:?}");
}

/// Rust のソース(core/src)に「キー」の形で書かれている文字列(文を組み立てるときのキー)。
fn keys_quoted_in_rust() -> BTreeSet<String> {
    fn walk(dir: &Path, out: &mut String) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push_str(&fs::read_to_string(&path).unwrap());
                out.push('\n');
            }
        }
    }
    let mut src = String::new();
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut src);
    // 殻(Tauri)が文を組み立てるキーも、ここで使われているとみなす
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../src-tauri/src"), &mut src);
    let re = Regex::new(r#""([a-z][a-z0-9-]*)""#).unwrap();
    re.captures_iter(&src).map(|c| c[1].to_string()).collect()
}

/// 組み立てのときに、キーの一部(接頭辞)から作るもの(surface-{路面}、dim-{条件} など)。
/// 中身の名前は Rust 側の一覧で決まり、ここでは接頭辞だけで使われているとみなす。
const DYNAMIC_PREFIXES: &[&str] = &["surface-", "dim-", "tod-band-", "weekday-"];

#[test]
fn every_translation_key_is_used_by_a_template_or_by_rust() {
    let used = keys_used_by_templates();
    let rust = keys_quoted_in_rust();
    for lang in ["ja", "en"] {
        let unused: Vec<_> = keys_of(&read_ftl(lang))
            .difference(&used)
            .filter(|k| !rust.contains(*k) && !DYNAMIC_PREFIXES.iter().any(|p| k.starts_with(p)))
            .cloned()
            .collect();
        assert!(unused.is_empty(), "{lang} に使われていないキー: {unused:?}");
    }
}
