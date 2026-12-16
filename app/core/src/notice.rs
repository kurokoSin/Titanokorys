//! 取り込みの注意と失敗(画面に出す文の材料)。注意は「キー + 値」で持ち、文は表示の言語で作る(Tr)。
//! 値には文字列のほかに、原因になった別の注意を入れられる(「OCR を準備できませんでした: ONNX Runtime が…」など)。
//! 日本語の文は Python 版の注意と 1 文字も変えない(答え合わせは日本語で行う)。

use std::fmt;

use anyhow::Error;
use serde::Serialize;

use crate::i18n::{s, Tr};
use crate::ingest::Cancelled;
use crate::settings::Lang;

/// 注意の値。文字列(名前・パスなど)か、原因になった別の注意(表示の言語で文にしてから入る)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Arg {
    Text(String),
    Notice(Box<Notice>),
}

/// 注意 1 件。key は翻訳ファイルのキー、args は文に入る値。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    pub key: &'static str,
    pub args: Vec<(&'static str, Arg)>,
}

impl Notice {
    /// 文字列の値だけの注意。
    pub fn new(key: &'static str, args: &[(&'static str, &str)]) -> Notice {
        Notice { key, args: args.iter().map(|(k, v)| (*k, Arg::Text(v.to_string()))).collect() }
    }

    /// 文字列の値に、別の注意の値を 1 つ足す(原因の失敗を文に入れるとき)。
    pub fn with(mut self, name: &'static str, value: Notice) -> Notice {
        self.args.push((name, Arg::Notice(Box::new(value))));
        self
    }

    /// 原因の失敗を「error」の値として入れた注意。原因がもともと注意なら、その文をそのまま使う。
    pub fn failed(key: &'static str, args: &[(&'static str, &str)], cause: &Error) -> Notice {
        Notice::new(key, args).with("error", Notice::of(cause))
    }

    /// 失敗を注意にする。もとが注意(キーと値で持つもの)ならそのまま、それ以外は文をそのまま出す注意にする。
    pub fn of(err: &Error) -> Notice {
        if let Some(n) = err.downcast_ref::<Notice>() {
            return n.clone();
        }
        if err.downcast_ref::<Cancelled>().is_some() {
            return Notice::new("notice-cancelled", &[]);
        }
        Notice::new("notice-raw", &[("error", &format!("{err:#}"))])
    }

    /// 値を 1 つ前に足す(取り込みで、どの画像の注意かを後から付けるとき)。
    pub fn with_name(mut self, name: &str) -> Notice {
        self.args.insert(0, ("name", Arg::Text(name.to_string())));
        self
    }

    /// 表示の言語で文にする。
    pub fn text(&self, tr: Tr) -> String {
        let args: Vec<(&str, _)> = self
            .args
            .iter()
            .map(|(k, v)| {
                let value = match v {
                    Arg::Text(t) => s(t.clone()),
                    Arg::Notice(n) => s(n.text(tr)),
                };
                (*k, value)
            })
            .collect();
        tr.t(self.key, &args)
    }
}

/// ログや CLI の出力の文(日本語)。画面の文は text(tr) を使う。
impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text(Tr(Lang::Ja)))
    }
}

impl std::error::Error for Notice {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Lang;

    #[test]
    fn notice_text_follows_the_language() {
        let n = Notice::new("notice-read", &[("name", "a.png"), ("error", "broken")]);
        assert_eq!(n.text(Tr(Lang::Ja)), "a.png: 読めませんでした(broken)");
        assert_eq!(n.text(Tr(Lang::En)), "a.png: could not read this image (broken)");
    }

    #[test]
    fn a_cause_notice_is_rendered_in_the_same_language() {
        let inner = Notice::new("notice-raw", &[("error", "file not found")]);
        let outer = Notice::new("notice-ocr-not-ready", &[]).with("error", inner);
        assert_eq!(outer.text(Tr(Lang::En)), "OCR could not start: file not found");
        assert_eq!(outer.text(Tr(Lang::Ja)), "OCR を準備できませんでした: file not found");
    }

    #[test]
    fn of_keeps_a_notice_and_turns_other_errors_into_raw_text() {
        let n = Notice::new("notice-cancelled", &[]);
        let err = Error::new(n.clone());
        assert_eq!(Notice::of(&err), n);
        let raw = Notice::of(&Error::msg("disk full"));
        assert_eq!(raw.text(Tr(Lang::En)), "disk full");
        assert_eq!(Notice::of(&Error::new(Cancelled)).text(Tr(Lang::En)), "Import stopped.");
    }

    #[test]
    fn display_is_japanese_for_logs() {
        assert_eq!(Notice::new("notice-cancelled", &[]).to_string(), "取り込みを中止しました");
    }
}
