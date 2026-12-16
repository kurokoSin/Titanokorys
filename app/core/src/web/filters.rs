//! テンプレートのフィルタと、Python の文字列メソッドの代わり(Python 版 webapp.py の template_filter と同じ書式)。

use anyhow::Result;
use chrono::{Datelike, NaiveDate};
use minijinja::value::Value;
use minijinja::{Environment, Error, ErrorKind, State};

use crate::i18n::{int_arg, s, Tr};
use super::tr_of;

/// フィルタを登録する。
pub fn register(env: &mut Environment<'static>) {
    env.add_filter("laptime", laptime);
    env.add_filter("when", when);
    env.add_filter("day", day);
    env.add_filter("by_day", by_day);
    env.add_filter("hm", hm);
    env.add_filter("onoff", onoff);
    env.add_filter("duration", duration);
    env.add_filter("duration_units", duration_units);
    env.add_filter("delta", delta);
    env.add_filter("kmh", kmh);
    env.add_filter("thousands", thousands);
}

/// 秒 → 'mm:ss.mmm'(負の値は先頭に -)。None は ""。Python 版の fmt_time。
pub fn laptime(sec: Option<f64>) -> String {
    let Some(sec) = sec else { return String::new() };
    let ms = (sec.abs() * 1000.0).round_ties_even() as i64;
    format!("{}{:02}:{:02}.{:03}", if sec < 0.0 { "-" } else { "" }, ms / 60000, ms / 1000 % 60, ms % 1000)
}

/// 日時の表示。日付の無い過去の記録('0000-...')は「日時不明」。Python 版の fmt_when。
pub fn when_text(tr: Tr, taken_at: Option<&str>) -> String {
    match taken_at {
        None | Some("") => unknown_date(tr),
        Some(t) if t.starts_with("0000") => unknown_date(tr),
        Some(t) => t.chars().take(16).collect(),
    }
}

fn when(state: &State, taken_at: Option<String>) -> String {
    when_text(tr_of(state), taken_at.as_deref())
}

/// 日付が分からない走行の表示(「日時不明」)。
pub fn unknown_date(tr: Tr) -> String {
    tr.t("date-unknown", &[])
}

/// 日付の見出し: '2026-12-10(木)'。Python 版の fmt_day。
pub fn day_label(tr: Tr, taken_at: &str) -> String {
    if taken_at.is_empty() || taken_at.starts_with("0000") {
        return unknown_date(tr);
    }
    let date_part: String = taken_at.chars().take(10).collect();
    let Ok(d) = NaiveDate::parse_from_str(&date_part, "%Y-%m-%d") else {
        return unknown_date(tr);
    };
    const WEEK: [&str; 7] = ["weekday-mon", "weekday-tue", "weekday-wed", "weekday-thu", "weekday-fri", "weekday-sat", "weekday-sun"];
    let wd = tr.t(WEEK[d.weekday().num_days_from_monday() as usize], &[]);
    tr.t("day-label", &[("date", s(date_part)), ("weekday", s(wd))])
}

fn day(state: &State, taken_at: Option<String>) -> String {
    day_label(tr_of(state), taken_at.as_deref().unwrap_or(""))
}

/// 新しい順の走行を、並びを保ったまま日付ごとにまとめる: [['2026-12-10(木)', [run, ...]], ...]。Python 版の by_day。
fn by_day(state: &State, runs: Value) -> Result<Value, Error> {
    let tr = tr_of(state);
    let mut groups: Vec<(String, Vec<Value>)> = Vec::new();
    for run in runs.try_iter()? {
        let taken = run.get_attr("taken_at")?;
        let label = day_label(tr, taken.as_str().unwrap_or(""));
        match groups.last_mut() {
            Some((d, rows)) if *d == label => rows.push(run),
            _ => groups.push((label, vec![run])),
        }
    }
    let pairs: Vec<Value> = groups.into_iter().map(|(d, rows)| Value::from(vec![Value::from(d), Value::from(rows)])).collect();
    Ok(Value::from(pairs))
}

/// 'HH:MM'(日時の時刻の部分)。日付の無いものは ""。Python 版の fmt_hm。
pub fn hm(taken_at: Option<String>) -> String {
    match taken_at.as_deref() {
        None | Some("") => String::new(),
        Some(t) if t.starts_with("0000") => String::new(),
        Some(t) => t.chars().skip(11).take(5).collect(),
    }
}

pub fn onoff(v: Option<i64>) -> String {
    match v {
        Some(1) => "ON".to_string(),
        Some(0) => "OFF".to_string(),
        _ => "—".to_string(),
    }
}

/// 合計時間: '12時間34分' / '45分'。Python 版の fmt_duration。
pub fn duration_text(tr: Tr, sec: Option<f64>) -> String {
    let Some(sec) = sec.filter(|s| *s != 0.0) else { return tr.t("duration-zero", &[]) };
    let m = (sec / 60.0).round_ties_even() as i64;
    if m >= 60 {
        tr.t("duration-hours-minutes", &[("h", int_arg(m / 60)), ("m", int_arg(m % 60))])
    } else {
        tr.t("duration-minutes", &[("n", int_arg(m))])
    }
}

fn duration(state: &State, sec: Option<f64>) -> String {
    duration_text(tr_of(state), sec)
}

/// 大きく見せる合計時間(数字だけ目立たせ、単位は span.unit に入れる)。Python 版の fmt_duration_units。
fn duration_units(state: &State, sec: Option<f64>) -> Value {
    Value::from_safe_string(duration_units_text(tr_of(state), sec))
}

pub fn duration_units_text(tr: Tr, sec: Option<f64>) -> String {
    let m = (sec.unwrap_or(0.0) / 60.0).round_ties_even() as i64;
    if m >= 60 {
        tr.t("duration-units-hours-minutes", &[("h", int_arg(m / 60)), ("m", int_arg(m % 60))])
    } else {
        tr.t("duration-units-minutes", &[("n", int_arg(m))])
    }
}

/// 自己ベストとの差。0 は '—'、60 秒以上は '+2:33.529' のように分を付ける。Python 版の fmt_delta。
pub fn delta(sec: Option<f64>) -> String {
    let Some(sec) = sec else { return String::new() };
    if sec.abs() < 0.0005 {
        return "—".to_string();
    }
    let sign = if sec > 0.0 { "+" } else { "−" };
    let a = sec.abs();
    if a >= 60.0 {
        format!("{sign}{}:{:06.3}", (a / 60.0).floor() as i64, a % 60.0)
    } else {
        format!("{sign}{a:.3}")
    }
}

/// 平均時速: '123.4 km/h'。None は ""。Python 版の fmt_kmh。
pub fn kmh(v: Option<f64>) -> String {
    v.map_or_else(String::new, |v| format!("{v:.1} km/h"))
}

/// 3 桁ごとに , を入れる(Python の "{:,}".format)。
pub fn thousands(n: Option<i64>) -> String {
    let Some(n) = n else { return String::new() };
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// テンプレートで使う Python の文字列メソッド(startswith / endswith / split)。それ以外は未対応のまま。
pub fn python_method(_state: &mut State, value: &Value, method: &str, args: &[Value]) -> Result<Value, Error> {
    let Some(s) = value.as_str() else {
        return Err(Error::from(ErrorKind::UnknownMethod));
    };
    let arg = args.first().and_then(Value::as_str);
    match (method, arg) {
        ("startswith", Some(p)) => Ok(Value::from(s.starts_with(p))),
        ("endswith", Some(p)) => Ok(Value::from(s.ends_with(p))),
        ("split", Some(sep)) => Ok(Value::from(s.split(sep).map(Value::from).collect::<Vec<_>>())),
        _ => Err(Error::from(ErrorKind::UnknownMethod)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Lang;

    #[test]
    fn laptime_matches_python() {
        assert_eq!(laptime(Some(325.566)), "05:25.566");
        assert_eq!(laptime(Some(0.0)), "00:00.000");
        assert_eq!(laptime(Some(-28.906)), "-00:28.906");
        assert_eq!(laptime(Some(3600.0)), "60:00.000");
        assert_eq!(laptime(None), "");
    }

    #[test]
    fn when_hm_and_day() {
        let ja = Tr(Lang::Ja);
        assert_eq!(when_text(ja, Some("2026-12-10 22:36:08")), "2026-12-10 22:36");
        assert_eq!(when_text(ja, Some("0000-01-01 00:00")), "日時不明");
        assert_eq!(when_text(ja, None), "日時不明");
        assert_eq!(when_text(Tr(Lang::En), None), "Unknown date");
        assert_eq!(hm(Some("2026-12-10 22:36:08".into())), "22:36");
        assert_eq!(hm(Some("0000-01-01 00:00".into())), "");
        assert_eq!(day_label(ja, "2026-12-10 22:36"), "2026-12-10(木)");
        assert_eq!(day_label(ja, "2026-12-13 00:00"), "2026-12-13(日)");
        assert_eq!(day_label(Tr(Lang::En), "2026-12-13 00:00"), "2026-12-13 (Sun)");
    }

    #[test]
    fn duration_forms() {
        let ja = Tr(Lang::Ja);
        assert_eq!(duration_text(ja, None), "0分");
        assert_eq!(duration_text(ja, Some(0.0)), "0分");
        assert_eq!(duration_text(ja, Some(45.0 * 60.0)), "45分");
        assert_eq!(duration_text(ja, Some(12.0 * 3600.0 + 34.0 * 60.0)), "12時間34分");
        assert_eq!(duration_text(Tr(Lang::En), Some(12.0 * 3600.0 + 34.0 * 60.0)), "12 h 34 min");
        assert_eq!(duration_units_text(ja, Some(3600.0 + 60.0 * 5.0)), r#"1<span class="unit">時間</span>5<span class="unit">分</span>"#);
    }

    #[test]
    fn delta_forms() {
        assert_eq!(delta(Some(0.0)), "—");
        assert_eq!(delta(Some(0.0004)), "—");
        assert_eq!(delta(Some(1.2345)), "+1.234");
        assert_eq!(delta(Some(-1.2345)), "−1.234");
        assert_eq!(delta(Some(153.529)), "+2:33.529");
        assert_eq!(delta(None), "");
    }

    #[test]
    fn thousands_and_kmh() {
        assert_eq!(thousands(Some(1995)), "1,995");
        assert_eq!(thousands(Some(999)), "999");
        assert_eq!(thousands(Some(1_000_000)), "1,000,000");
        assert_eq!(kmh(Some(123.45)), "123.5 km/h");
    }
}
