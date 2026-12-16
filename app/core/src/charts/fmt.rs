//! Python 版(charts.py・webapp.py)の数値と文字の書き方を真似る。
//! Rust の `{:.1}` は Python の `f"{x:.1f}"` と同じ(どちらも正しく丸める)。それ以外は、ここで合わせる:
//! round(x, n)・str(float)(repr)・`{:g}` と `{:+g}`・html.escape(quote=True)・時間と差の表示。

use crate::i18n::Tr;

/// Python の round(x, n)。十進の表記で丸めてから double に戻す(偶数丸め)。
pub fn round_to(x: f64, n: usize) -> f64 {
    format!("{:.*}", n, x).parse().unwrap_or(x)
}

/// Python の str(float)(repr)。整数の値は「100.0」のように小数点を付ける。
/// 座標など、Python が小数のまま書き出す値に使う(Rust の Display は「100」になるため)。
pub fn py_float(x: f64) -> String {
    format!("{x:?}")
}

/// Python の `{:g}`(指定 +: 符号を必ず付ける)。有効桁 6 桁、指数は 1e-4 未満か 1e6 以上のとき。
pub fn fmt_g(x: f64, plus: bool) -> String {
    let body = if x == 0.0 {
        "0".to_string()
    } else {
        let sci = format!("{:.5e}", x.abs());
        let (mant, exp) = sci.split_once('e').expect("e 表記");
        let exp: i32 = exp.parse().expect("指数");
        if (-4..6).contains(&exp) {
            strip_zeros(&format!("{:.*}", (5 - exp) as usize, x.abs()))
        } else {
            let sign = if exp < 0 { '-' } else { '+' };
            format!("{}e{sign}{:02}", strip_zeros(mant), exp.abs())
        }
    };
    if x < 0.0 {
        format!("-{body}")
    } else if plus {
        format!("+{body}")
    } else {
        body
    }
}

/// 小数の後ろの 0 と、その後ろの . を取る(Python の %g の書き方)。
fn strip_zeros(s: &str) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s.to_string()
    }
}

/// html.escape(s, quote=True)(& < > " ' を &amp; &lt; &gt; &quot; &#x27; にする)。
/// 画面の中で Python が html.escape で組み立てた文字列(SVG の属性など)に使う。
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            c => out.push(c),
        }
    }
    out
}

/// 秒 → 'mm:ss.mmm'(charts.fmt_t)。short なら .000 を取る。
pub fn fmt_t(sec: f64, short: bool) -> String {
    let ms = (sec.abs() * 1000.0).round_ties_even() as i64;
    let s = format!(
        "{}{:02}:{:02}.{:03}",
        if sec < 0.0 { "-" } else { "" },
        ms / 60000,
        ms / 1000 % 60,
        ms % 1000
    );
    if short && s.ends_with(".000") {
        s[..s.len() - 4].to_string()
    } else {
        s
    }
}

/// 差の表示: +1.234 / −0.500 / ±0.000(charts.fmt_d)。
pub fn fmt_d(sec: f64) -> String {
    let sign = if sec > 0.0005 {
        "+"
    } else if sec < -0.0005 {
        "−"
    } else {
        "±"
    };
    format!("{sign}{:.3}", sec.abs())
}

/// 日時の短い表示(charts.when): 日付の無いものは「日時不明」、そうでなければ先頭 16 文字。
pub fn when(tr: Tr, taken_at: &str) -> String {
    crate::web::filters::when_text(tr, Some(taken_at))
}

/// 先頭 n 文字(Python の文字列スライス s[:n] と同じく文字単位)。
pub fn head(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// 百分率の表示(`_pct`): 0.25 → "25%"。
pub fn pct(x: f64) -> String {
    format!("{:.0}%", x * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Lang;

    #[test]
    fn round_and_repr_match_python() {
        assert_eq!(round_to(0.25, 1), 0.2); // 偶数丸め(Python の round(0.25, 1))
        assert_eq!(round_to(2.675, 2), 2.67);
        assert_eq!(py_float(100.0), "100.0");
        assert_eq!(py_float(64.3), "64.3");
        assert_eq!(py_float(-0.0), "-0.0");
        assert_eq!(py_float(round_to(57.2999999, 1)), "57.3");
    }

    #[test]
    fn g_format_matches_python() {
        assert_eq!(fmt_g(0.5, false), "0.5");
        assert_eq!(fmt_g(1.0, false), "1");
        assert_eq!(fmt_g(20.0, false), "20");
        assert_eq!(fmt_g(0.0, true), "+0");
        assert_eq!(fmt_g(0.4, true), "+0.4");
        assert_eq!(fmt_g(-1.5, true), "-1.5");
        assert_eq!(fmt_g(1234567.0, false), "1.23457e+06");
        assert_eq!(fmt_g(0.00001, false), "1e-05");
        assert_eq!(fmt_g(999999.5, false), "1e+06");
    }

    #[test]
    fn escape_and_times() {
        assert_eq!(esc("a&b<'\"\u{3042}"), "a&amp;b&lt;&#x27;&quot;あ");
        assert_eq!(fmt_t(325.566, false), "05:25.566");
        assert_eq!(fmt_t(300.0, true), "05:00");
        assert_eq!(fmt_t(300.5, true), "05:00.500");
        assert_eq!(fmt_d(0.0002), "±0.000");
        assert_eq!(fmt_d(-1.2345), "−1.234");
        assert_eq!(when(Tr(Lang::Ja), ""), "日時不明");
        assert_eq!(when(Tr(Lang::En), ""), "Unknown date");
        assert_eq!(when(Tr(Lang::Ja), "2026-12-12 20:01:00"), "2026-12-12 20:01");
        assert_eq!(pct(0.125), "12%");
    }
}

#[cfg(test)]
mod rounding_tests {
    /// Python の '%.0f' % x と同じ(exact な二進の値の中点は偶数へ)。Rust の {:.N} もこの規則。
    #[test]
    fn exact_ties_round_to_even_like_python() {
        assert_eq!(format!("{:.0}", 12.5), "12");
        assert_eq!(format!("{:.0}", 13.5), "14");
        assert_eq!(format!("{:.0}", 0.5), "0");
        assert_eq!(format!("{:.2}", 0.125), "0.12");
        assert_eq!(format!("{:.1}", 0.35), "0.3");
    }
}
