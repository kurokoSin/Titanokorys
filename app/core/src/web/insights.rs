//! 練習の分析の画面(/insights)。Python 版 webapp.py の insights_page と templates/insights.html。
//! 計算に 0.1 秒ほどかかるので、元データ(insights::data_key)が変わらない間は前の結果を使い回す。

use std::sync::{Arc, Mutex, OnceLock};

use anyhow::Result;
use serde::Serialize;

use crate::i18n::Tr;
use crate::insights::{self, Insights};
use crate::router::{Ctx, Request};
use crate::settings::Lang;
use crate::web;

/// 覚えておく結果(元データの目印・言語と、計算した分析)。文言は言語で変わるので、言語も鍵にする。
type Cached = (String, Lang, Arc<Insights>);

fn cache() -> &'static Mutex<Option<Cached>> {
    static CACHE: OnceLock<Mutex<Option<Cached>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

/// テンプレートの文脈(Python 版の render_template("insights.html", d=…))。
#[derive(Serialize)]
struct Page<'a> {
    d: &'a Insights,
    /// ペースノートが DB に 1 件も無い(Tauri の殻で、弱点の傾向の上に取り込みの案内を出す)
    no_pacenotes: bool,
}

/// 練習の分析の画面を描く。ステージへの URL は「#sections」(区間分析の帯)を開く。
pub fn page(ctx: &Ctx, req: &Request) -> Result<String> {
    let key = insights::data_key(ctx.con)?;
    let lang = ctx.lang;
    let data = {
        let mut guard = cache().lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_ref() {
            Some((k, l, d)) if *k == key && *l == lang => d.clone(),
            _ => {
                let stage_url = |stage: &str, car: Option<&str>| format!("{}#sections", web::stage_url(stage, car));
                let d = Arc::new(insights::build(Tr(lang), ctx.con, &stage_url)?);
                *guard = Some((key, lang, d.clone()));
                d
            }
        }
    };
    let no_pacenotes = web::no_pacenotes(ctx.con)?;
    web::render(ctx, req, "insights.html", "insights_page", &Page { d: &data, no_pacenotes })
}
