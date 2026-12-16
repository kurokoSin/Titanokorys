//! 画面の共通部品: テンプレート環境(minijinja)、URL の組み立て(Flask の url_for と同じ形)、
//! 名前で探す語の変換(webapp.search_text と同じ)、画面の DB の問い合わせで何度も使うもの。
//! 画面ごとの中身は index.rs(走行一覧)・stages.rs・cars.rs にある。

pub mod cars;
pub mod filters;
pub mod index;
pub mod import;
pub mod insights;
pub mod run;
pub mod shot;
pub mod stage;
pub mod stages;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::OnceLock;

use anyhow::Result;
use fluent_bundle::FluentValue;
use minijinja::value::{Kwargs, Serde, Value};
use minijinja::{AutoEscape, Environment, Error, ErrorKind, Output, State};
use rusqlite::Connection;
use serde::Serialize;
use unicode_normalization::char::canonical_combining_class;
use unicode_normalization::UnicodeNormalization;

use crate::i18n::{self, Tr};
use crate::router::{Ctx, Request};
use crate::settings::Lang;
use crate::text::translit;

/// テンプレートはバイナリに埋め込む(Python 版の templates/ と同じ文面)。
fn env() -> &'static Environment<'static> {
    static ENV: OnceLock<Environment<'static>> = OnceLock::new();
    ENV.get_or_init(|| {
        let mut env = Environment::new();
        // Flask(Jinja2)と同じく .html は HTML として自動エスケープする
        env.set_auto_escape_callback(|name| if name.ends_with(".html") { AutoEscape::Html } else { AutoEscape::None });
        env.set_formatter(formatter);
        env.set_unknown_method_callback(filters::python_method);
        for (name, src) in [
            ("base.html", include_str!("../../../ui/templates/base.html")),
            ("_finder.html", include_str!("../../../ui/templates/_finder.html")),
            ("index.html", include_str!("../../../ui/templates/index.html")),
            ("stages.html", include_str!("../../../ui/templates/stages.html")),
            ("cars.html", include_str!("../../../ui/templates/cars.html")),
            ("_chart.html", include_str!("../../../ui/templates/_chart.html")),
            ("stage.html", include_str!("../../../ui/templates/stage.html")),
            ("run.html", include_str!("../../../ui/templates/run.html")),
            ("insights.html", include_str!("../../../ui/templates/insights.html")),
            ("import.html", include_str!("../../../ui/templates/import.html")),
        ] {
            env.add_template(name, src).expect("テンプレートの書式が正しい");
        }
        env.add_function("url_for", url_for);
        env.add_function("t", t_fn);
        filters::register(&mut env);
        env
    })
}

/// Jinja2 と同じ出し方: 自動エスケープは markupsafe の規則(& < > " ')、None は "None" と出す。
/// minijinja の既定(" を &quot; と出す等)とは違うので、ここで合わせる。
fn formatter(out: &mut Output, state: &mut State, value: &Value) -> Result<(), Error> {
    if matches!(state.auto_escape(), AutoEscape::Html) && !value.is_safe() {
        let text = if value.is_none() { "None".to_string() } else { value.to_string() };
        return out.write_str(&escape_html(&text)).map_err(Error::from);
    }
    minijinja::escape_formatter(out, state, value)
}

pub(crate) fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&#34;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// テンプレートの t("キー", 名前=値): 今の言語の文言を返す。出すときは {{ }} と同じく HTML にエスケープされる。
/// 名前付きの値は整数なら数として(複数形の判定と、3 桁区切りなし)、それ以外は文字として渡す。
/// 言語は描画の文脈の lang から読む(render が入れる)。キーが無いときは、キーをそのまま出す。
fn t_fn(state: &State, key: &str, kwargs: Kwargs) -> Result<String, Error> {
    let lang = tr_of(state).lang();
    let mut args: Vec<(String, FluentValue<'static>)> = Vec::new();
    for name in kwargs.args() {
        let v: Value = kwargs.get(name)?;
        let fv = match v.as_i64() {
            Some(n) => i18n::int_arg(n),
            None => FluentValue::from(v.to_string()),
        };
        args.push((name.to_string(), fv));
    }
    let refs: Vec<(&str, FluentValue)> = args.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    Ok(i18n::shared().t(lang, key, &refs))
}

/// 国の名前を表示の言語で選ぶ(英語なら英語の国名。無ければ日本語の名前)。
pub fn country_name(tr: Tr, ja: Option<String>, en: Option<String>) -> Option<String> {
    match tr.lang() {
        Lang::En => en.or(ja),
        Lang::Ja => ja,
    }
}

/// テンプレートの文脈の言語(フィルタや関数から文言を引くときに使う。無ければ日本語)。
pub fn tr_of(state: &State) -> Tr {
    Tr(state.lookup("lang").and_then(|v| v.as_str().and_then(i18n::from_code)).unwrap_or(Lang::Ja))
}

/// 画面の文脈に常に入る request(Flask の request。テンプレートでは endpoint と、言語を切り替えて戻る先の back を使う)。
#[derive(Serialize)]
struct RequestInfo {
    endpoint: &'static str,
    /// 今の画面の URL(パスと検索語)を、/lang/<code>?back= に入れられる形にしたもの
    back: String,
}

/// 画面の中身(page)に request と言語を足して、テンプレートを描く。
pub fn render<T: Serialize>(ctx: &Ctx, req: &Request, template: &str, endpoint: &'static str, page: &T) -> Result<String> {
    #[derive(Serialize)]
    struct Context<'a, T: Serialize> {
        lang: &'static str,
        request: RequestInfo,
        #[serde(flatten)]
        page: &'a T,
    }
    let tmpl = env().get_template(template)?;
    let request = RequestInfo { endpoint, back: back_param(req) };
    let page = Context { lang: i18n::code(ctx.lang), request, page };
    Ok(tmpl.render(Serde(page))?)
}

/// 今の URL を /lang/<code>?back= の値にする: パスと検索語を Werkzeug の書き方で作り、全体を %XX にする。
/// router::lang_switch は、これを戻した(%XX を戻した)文字列を Location に使う。
fn back_param(req: &Request) -> String {
    let path = quote(&req.path, PATH_SAFE, false);
    quote(&with_query(&path, &req.query), "", false)
}

/// 同じ名前の項目の最初の値(Flask の request.args.get(k))。無ければ ""。
pub fn arg(req: &Request, key: &str) -> String {
    req.query.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default()
}

/// Python 版の url_for(endpoint, **値) と同じ URL を返す(Werkzeug の書き方に合わせる)。
/// 値が None の項目は URL に載せず、"" の項目は「k=」で載せる。
fn url_for(endpoint: &str, kwargs: Kwargs) -> Result<String, Error> {
    let mut path_tail: Option<String> = None;
    let mut query: Vec<(String, String)> = Vec::new();
    for name in kwargs.args() {
        let value: Value = kwargs.get(name)?;
        if value.is_none() || value.is_undefined() {
            continue;
        }
        let text = value.to_string();
        match (endpoint, name) {
            ("stage_page", "stage") => path_tail = Some(quote(&text, PATH_SAFE, false)),
            ("run_page", "run_id") => path_tail = Some(text),
            ("shot", "name") => path_tail = Some(quote(&text, PATH_SAFE, false)),
            _ => query.push((name.to_string(), text)),
        }
    }
    let base = match endpoint {
        "index" => "/".to_string(),
        "stages_page" => "/stages".to_string(),
        "cars_page" => "/cars".to_string(),
        "insights_page" => "/insights".to_string(),
        "import_page" => "/import".to_string(),
        "stage_page" => format!("/stage/{}", path_tail.unwrap_or_default()),
        "run_page" => format!("/run/{}", path_tail.unwrap_or_default()),
        "shot" => format!("/shot/{}", path_tail.unwrap_or_default()),
        _ => return Err(Error::new(ErrorKind::InvalidOperation, format!("未知の画面: {endpoint}"))),
    };
    Ok(with_query(&base, &query))
}

/// 走行の詳細の URL(Python 版 url_for('run_page', run_id=…))。
pub fn run_url(run_id: i64) -> String {
    format!("/run/{run_id}")
}

/// ステージの画面の URL(Python 版 url_for('stage_page', stage=…, car=…)。car が None なら付けない)。
pub fn stage_url(stage: &str, car: Option<&str>) -> String {
    let base = format!("/stage/{}", quote(stage, PATH_SAFE, false));
    match car {
        Some(car) => with_query(&base, &[("car".to_string(), car.to_string())]),
        None => base,
    }
}

/// 検索欄の URL 用。順番を保つ(Flask の to_dict と同じく、同じ名前は最初の値だけ)。
pub fn index_url(query: &[(String, String)]) -> String {
    with_query("/", query)
}

fn with_query(base: &str, query: &[(String, String)]) -> String {
    if query.is_empty() {
        return base.to_string();
    }
    let parts: Vec<String> = query.iter().map(|(k, v)| format!("{}={}", quote(k, QUERY_SAFE, true), quote(v, QUERY_SAFE, true))).collect();
    format!("{base}?{}", parts.join("&"))
}

/// Werkzeug が URL に残す記号(それ以外は %XX。空白は、クエリでは +、パスでは %20)。
/// ' は Werkzeug どおり残す(href は Flask と同じバイト列にする)。URL を JS の文字列に入れる場所は、
/// onclick="location.href='…'" ではなく data-href 属性に入れ、onclick は this.dataset.href を読む(テンプレート側で直す)。
const QUERY_SAFE: &str = "!$'()*,/:;?@";
const PATH_SAFE: &str = "!$&'()*+,/:;=@";

fn quote(s: &str, safe: &str, space_as_plus: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        let c = char::from(b);
        if b.is_ascii_alphanumeric() || (b.is_ascii() && ("-._~".contains(c) || safe.contains(c))) {
            out.push(c);
        } else if b == b' ' && space_as_plus {
            out.push('+');
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// 文字の時間 "mm:ss.mmm"(+/- の付くことがある)を秒にする(webapp.to_sec)。
pub fn to_sec(t: Option<&str>) -> Option<f64> {
    let t = t.filter(|s| !s.is_empty())?;
    let sign = if t.starts_with('-') { -1.0 } else { 1.0 };
    let body = t.trim_start_matches(['+', '-']);
    let parts: Vec<&str> = body.split(':').collect();
    if parts.len() != 2 {
        return None;
    }
    let m: i64 = parts[0].parse().ok()?;
    let s: f64 = parts[1].parse().ok()?;
    Some(sign * (m as f64 * 60.0 + s))
}

/// 平均時速 = コースの距離 ÷ (タイム − ペナルティ)(webapp.avg_speed)。ペナルティは走った時間ではないので除く。
/// 距離かタイムが無い(0 を含む)ときは None。
pub fn avg_speed(distance_km: Option<f64>, time_sec: Option<f64>, penalty: Option<&str>) -> Option<f64> {
    let d = distance_km.filter(|d| *d != 0.0)?;
    let t = time_sec.filter(|t| *t != 0.0)?;
    let driven = t - to_sec(penalty).unwrap_or(0.0);
    (driven > 0.0).then(|| d / (driven / 3600.0))
}

/// 名前で探す語の変換(webapp.search_text と同じ)。小文字にし、ø などを置き換え、アクセント記号を外す。
/// 空の部品は無視する。日本語の濁点も(NFKD で分かれて)外れる。ブラウザ側の fold と対になる。
pub fn search_text(parts: &[&str]) -> String {
    let joined = parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" ");
    let translated: String = joined.to_lowercase().chars().map(translit).collect();
    translated.nfkd().filter(|&c| canonical_combining_class(c) == 0).collect()
}

/// (ステージ, 車)ごとの自己ベスト(秒)。リタイアは time_sec が NULL なので入らない。
/// 1 組が全部リタイアのときは None になる(Python 版の best_times と同じ)。
pub type StageCarKey = (String, Option<String>);

/// ペースノートが 1 件も無いか。無いときだけ、Tauri の殻では取り込みの案内を出す(data-tauri-only の行)。
pub fn no_pacenotes(con: &Connection) -> Result<bool> {
    Ok(!con.query_row("SELECT EXISTS (SELECT 1 FROM pacenotes)", [], |r| r.get::<_, bool>(0))?)
}

pub fn best_times(con: &Connection) -> Result<Vec<(StageCarKey, Option<f64>)>> {
    let mut stmt = con.prepare("SELECT stage, car, MIN(time_sec) AS best FROM v_runs WHERE stale = 0 GROUP BY stage, car")?;
    let rows = stmt.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// (ステージ, 車)ごとの走行回数(スクショ無しの行は数えない)。
pub fn run_counts(con: &Connection) -> Result<HashMap<StageCarKey, i64>> {
    let mut stmt = con.prepare("SELECT stage, car, COUNT(*) AS n FROM v_runs WHERE stale = 0 GROUP BY stage, car")?;
    let rows = stmt.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<HashMap<_, _>>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_text_lowers_drops_accents_and_keeps_japanese() {
        assert_eq!(search_text(&["Rouské", "ロウスケー", "Central Europe Rally"]), "rouske ロウスケー central europe rally");
        assert_eq!(search_text(&["Bergsøytjønn", "", "Rally Scandia"]), "bergsoytjonn rally scandia");
        // 日本語の濁点は NFKD で分かれて、ccc が 0 でないので外れる(Python の unicodedata.combining と同じ)
        assert_eq!(search_text(&["ガ"]), "カ");
        assert_eq!(search_text(&[]), "");
    }

    #[test]
    fn urls_match_werkzeug() {
        let q = vec![("car".to_string(), "Toyota GR Yaris Rally1 HYBRID '24".to_string())];
        assert_eq!(index_url(&q), "/?car=Toyota+GR+Yaris+Rally1+HYBRID+'24");
        let all: String = (0x21u8..0x7f).map(char::from).collect();
        assert_eq!(
            index_url(&[("car".to_string(), all)]),
            "/?car=!%22%23$%25%26'()*%2B,-./0123456789:;%3C%3D%3E?@ABCDEFGHIJKLMNOPQRSTUVWXYZ%5B%5C%5D%5E_%60abcdefghijklmnopqrstuvwxyz%7B%7C%7D~"
        );
        assert_eq!(index_url(&[("q".to_string(), String::new())]), "/?q=");
        assert_eq!(index_url(&[]), "/");
        assert_eq!(quote("Peïra Cava/x:y'(z)!*+&?#%", PATH_SAFE, false), "Pe%C3%AFra%20Cava/x:y'(z)!*+&%3F%23%25");
        assert_eq!(stage_url("O'x');alert(1);//", None), "/stage/O'x');alert(1);//");
        assert_eq!(quote("Toyota GR Yaris Rally1 HYBRID '24", QUERY_SAFE, true), "Toyota+GR+Yaris+Rally1+HYBRID+'24");
        assert_eq!(quote("ŠKODA Fabia", QUERY_SAFE, true), "%C5%A0KODA+Fabia");
    }

    #[test]
    fn html_escape_matches_markupsafe() {
        assert_eq!(escape_html("&<>\"'/"), "&amp;&lt;&gt;&#34;&#39;/");
    }
}
