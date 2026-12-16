//! 画面の文言(Fluent)。翻訳ファイルはバイナリに埋め込む。

use crate::settings::Lang;
use fluent_bundle::types::{FluentNumber, FluentNumberOptions};
use fluent_bundle::{concurrent::FluentBundle, FluentArgs, FluentResource, FluentValue};
use std::sync::OnceLock;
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

/// 画面の全体で一つの文言の表(作るのに少し時間がかかるので、1 回だけ作る)。
pub fn shared() -> &'static I18n {
    static I18N: OnceLock<I18n> = OnceLock::new();
    I18N.get_or_init(I18n::new)
}

/// 言語を決めた文言の引き方。charts・insights・取り込みの文を組み立てるときに、
/// 描画の言語(Ctx の lang)を渡して使う。キーが無ければキーを返す。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tr(pub Lang);

impl Tr {
    pub fn t(self, key: &str, args: &[(&str, FluentValue<'static>)]) -> String {
        shared().t(self.0, key, args)
    }

    pub fn lang(self) -> Lang {
        self.0
    }
}

/// 文言に渡す文字列の値(所有する文字列を渡せるように 'static)。
pub fn s(v: impl Into<String>) -> FluentValue<'static> {
    FluentValue::String(std::borrow::Cow::Owned(v.into()))
}

/// 言語の短い名前(html の lang 属性、URL の /lang/<code>、テンプレートの lang)。
pub fn code(lang: Lang) -> &'static str {
    match lang {
        Lang::Ja => "ja",
        Lang::En => "en",
    }
}

/// 短い名前から言語へ。知らない名前は None。
pub fn from_code(code: &str) -> Option<Lang> {
    match code {
        "ja" => Some(Lang::Ja),
        "en" => Some(Lang::En),
        _ => None,
    }
}

/// 整数の値を文言に渡す。数の書式は今の画面と同じ(3 桁ごとの区切りを付けない)が、
/// 複数形(one / other)の判定に使えるよう数として渡す。
pub fn int_arg(n: i64) -> FluentValue<'static> {
    let options = FluentNumberOptions { use_grouping: false, ..FluentNumberOptions::default() };
    FluentValue::Number(FluentNumber::new(n as f64, options))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Lang;

    #[test]
    fn japanese_and_english() {
        let i = I18n::new();
        assert_eq!(i.t(Lang::Ja, "base-nav-import", &[]), "取り込み");
        assert_eq!(i.t(Lang::En, "base-nav-import", &[]), "Import");
    }

    #[test]
    fn plurals_and_numbers() {
        let i = I18n::new();
        assert_eq!(i.t(Lang::Ja, "index-count", &[("n", int_arg(524))]), "524 件");
        assert_eq!(i.t(Lang::En, "index-count", &[("n", int_arg(1))]), "1 run");
        assert_eq!(i.t(Lang::En, "index-count", &[("n", int_arg(524))]), "524 runs");
        // 3 桁ごとの区切りは付けない(今の画面は {{ n }} で数をそのまま出している)
        assert_eq!(i.t(Lang::Ja, "index-count", &[("n", int_arg(1234))]), "1234 件");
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
    fn language_codes_round_trip() {
        assert_eq!(from_code(code(Lang::Ja)), Some(Lang::Ja));
        assert_eq!(from_code(code(Lang::En)), Some(Lang::En));
        assert_eq!(from_code("fr"), None);
        assert_eq!(from_code(""), None);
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
