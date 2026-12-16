//! ペースノートの取り込み(設計書 3.)。ロードブック 1 枚(HTML)の見出しと表から、ステージごとのノートを読み、
//! DB の pacenotes を入れ替える。取得元は 2 つ: koenvh.nl(1 ページずつ間をあけて取り、取ったものは
//! data_dir/pacenotes_cache/ に残す)か、ダウンロード済みのフォルダ。読み方は Python 版
//! python/tools/import_courses.py の parse_roadbook と同じ。ステージとロードブックの対応は stages.csv の roadbook 列。
//! 文字参照は、実物で使われている名前付きの 6 つと数値の参照だけを戻す(Python の html.unescape の全部ではない)。
use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::Result;
use regex::{Captures, Regex};
use rusqlite::{params, Connection, OptionalExtension};

use crate::ingest::Cancelled;
use crate::notice::Notice;
use crate::master::{read_csv, MasterFiles};
use crate::text::norm_key;

/// koenvh.nl のロードブックの場所(末尾は / まで)。
pub const BASE_URL: &str = "https://koenvh.nl/wrc/roadbook/";
/// 取ったページを残すフォルダ(data_dir の下)。
pub const CACHE_DIR: &str = "pacenotes_cache";
/// 1 ページ取ってから次を取るまでの間隔(サイトに負担をかけない)。
pub const INTERVAL: Duration = Duration::from_millis(500);
/// 取りに行くときの名乗り。
pub const USER_AGENT: &str = "Titanokorys (pacenote import)";

/// ロードブック 1 枚の中身。
#[derive(Debug, Clone, PartialEq)]
pub struct Roadbook {
    /// 見出しのコース名(ゲームの表記)
    pub name: String,
    /// (スタートからの km, ノートの文)
    pub notes: Vec<(f64, String)>,
}

fn heading_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"<th colspan=2>(.*?)\s*<span class="distance">\(([\d.]+)&nbsp;km\)"#).expect("見出しの正規表現")
    })
}

fn note_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<td>\s*([\d.]+)\s*</td>\s*<td>(.*?)</td>").expect("ノートの正規表現"))
}

fn space_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s+").expect("空白の正規表現"))
}

fn entity_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"&(#[0-9]+|#[xX][0-9a-fA-F]+|[A-Za-z][A-Za-z0-9]*);").expect("文字参照の正規表現"))
}

/// HTML の文字参照を戻す(名前付きは実物で使われる 6 つ、数値は 10 進・16 進)。分からないものはそのまま残す。
fn unescape(s: &str) -> String {
    entity_re()
        .replace_all(s, |c: &Captures| {
            let body = &c[1];
            let decoded = if let Some(hex) = body.strip_prefix("#x").or_else(|| body.strip_prefix("#X")) {
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
            } else if let Some(dec) = body.strip_prefix('#') {
                dec.parse::<u32>().ok().and_then(char::from_u32)
            } else {
                match body {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some('\u{a0}'),
                    _ => None,
                }
            };
            match decoded {
                Some(ch) => ch.to_string(),
                None => c[0].to_string(),
            }
        })
        .into_owned()
}

/// ロードブック 1 枚(HTML)を読む。見出しか表が無ければ Err。Python 版 parse_roadbook と同じ読み方。
pub fn parse_roadbook(html: &str) -> Result<Roadbook> {
    let heading = heading_re().captures(html).ok_or_else(|| Notice::new("notice-pn-heading", &[]))?;
    let name = unescape(&heading[1]).trim().to_string();
    let start = html.find("<tbody>").ok_or_else(|| Notice::new("notice-pn-tbody", &[]))?;
    let rest = &html[start..];
    let end = rest.find("</tbody>").ok_or_else(|| Notice::new("notice-pn-tbody-end", &[]))?;
    let body = &rest[..end];
    let mut notes = Vec::new();
    for cap in note_re().captures_iter(body) {
        let km: f64 = cap[1].parse().map_err(|_| Notice::new("notice-pn-km", &[("km", &cap[1])]))?;
        // Python 版と同じ順: 空白をまとめ → 文字参照を戻す → 両端の空白を取る
        let text = unescape(&space_re().replace_all(&cap[2], " "));
        notes.push((km, text.trim().to_string()));
    }
    Ok(Roadbook { name, notes })
}

/// roadbook 列のパスを部品に分ける。空・`.`・`..`、\ や : や制御文字を含む部品は許さない(フォルダの外へ出さないため)。
pub fn segments(roadbook: &str) -> Result<Vec<&str>> {
    let segs: Vec<&str> = roadbook.split('/').collect();
    for s in &segs {
        let bad = s.is_empty()
            || *s == "."
            || *s == ".."
            || s.chars().any(|c| c.is_control() || matches!(c, '\\' | ':'));
        if bad {
            return Err(Notice::new("notice-pn-roadbook-path", &[("path", roadbook)]).into());
        }
    }
    Ok(segs)
}

/// 部品を URL 用にする。英数字と - . _ ~ 以外は UTF-8 の byte ごとに %XX(大文字)。
fn encode_segment(seg: &str) -> String {
    let mut out = String::with_capacity(seg.len());
    for b in seg.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// koenvh.nl 上のページの URL。部品ごとに %エンコードし、/ は残す。
pub fn page_url(roadbook: &str) -> Result<String> {
    let encoded: Vec<String> = segments(roadbook)?.into_iter().map(encode_segment).collect();
    Ok(format!("{BASE_URL}{}", encoded.join("/")))
}

/// キャッシュの場所: data_dir/pacenotes_cache/<roadbook>。
fn cache_path(data_dir: &Path, roadbook: &str) -> Result<PathBuf> {
    let mut path = data_dir.join(CACHE_DIR);
    for s in segments(roadbook)? {
        path.push(s);
    }
    Ok(path)
}

/// ページを取る。テストでは偽の取得に差し替える(本物の koenvh.nl には接続しない)。
pub trait Fetcher {
    /// URL の本文(テキスト)。取れなければ Err。
    fn get(&mut self, url: &str) -> Result<String>;
}

/// 本物の取得(ureq・rustls)。
pub struct WebFetcher {
    agent: ureq::Agent,
}

impl WebFetcher {
    pub fn new() -> Self {
        // https だけ(リダイレクトで http に落ちない)。1 回の取得は 60 秒まで
        let config = ureq::Agent::config_builder()
            .user_agent(USER_AGENT)
            .timeout_global(Some(Duration::from_secs(60)))
            .https_only(true)
            .build();
        WebFetcher { agent: ureq::Agent::new_with_config(config) }
    }
}

impl Default for WebFetcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Fetcher for WebFetcher {
    fn get(&mut self, url: &str) -> Result<String> {
        let mut res = self.agent.get(url).call()?;
        Ok(res.body_mut().read_to_string()?)
    }
}

/// 取り込みの 1 回分(DB・マスタ・キャッシュの場所と、止める合図)。
pub struct PacenoteJob<'a> {
    pub con: &'a Connection,
    /// アプリのデータ(キャッシュの pacenotes_cache/ を作る)
    pub data_dir: &'a Path,
    /// stages.csv のあるフォルダ(roadbook 列を読む)
    pub master_dir: &'a Path,
    /// 止める合図。立ったら、今のコースが終わったところで Cancelled で止まる(それまでの分は DB に残る)。
    pub cancel: &'a AtomicBool,
}

/// stages.csv の roadbook 列があり、DB にもあるステージ。
struct Target {
    stage_id: i64,
    roadbook: String,
}

fn non_empty<'a>(row: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    row.get(key).map(String::as_str).filter(|s| !s.is_empty())
}

/// 進み具合を (done, total) で知らせる。
pub type ProgressFn<'a> = &'a mut dyn FnMut(usize, usize);

impl PacenoteJob<'_> {
    /// koenvh.nl から取り込む。resume が真なら、キャッシュのあるページは取らずに使う(途中で切れた続き)。
    /// 取りに行くのは 2 回目以降の取得の前に pause で 500 ms あける。戻り値は取り込んだコースの数。
    pub fn web(
        &self,
        fetcher: &mut dyn Fetcher,
        pause: &mut dyn FnMut(Duration),
        resume: bool,
        progress: ProgressFn<'_>,
    ) -> Result<usize> {
        let targets = self.targets()?;
        let total = targets.len();
        progress(0, total);
        let mut requests = 0usize;
        for (i, t) in targets.iter().enumerate() {
            self.check_cancel()?;
            let cache = cache_path(self.data_dir, &t.roadbook)?;
            let book = if resume && cache.is_file() {
                let html = fs::read_to_string(&cache)?;
                parse_roadbook(&html).map_err(|e| Notice::failed("notice-pn-cache-page", &[("path", t.roadbook.as_str())], &e))?
            } else {
                if requests > 0 {
                    pause(INTERVAL);
                }
                requests += 1;
                let url = page_url(&t.roadbook)?;
                let body = fetcher
                    .get(&url)
                    .map_err(|e| Notice::failed("notice-pn-fetch", &[("url", url.as_str())], &e))?;
                // 読めたものだけキャッシュする(読めない本文を残すと、続きから取るときも同じ失敗になるため)
                let book = parse_roadbook(&body).map_err(|e| Notice::failed("notice-pn-read", &[("path", t.roadbook.as_str())], &e))?;
                save_cache(&cache, &body)?;
                book
            };
            self.store(t.stage_id, &book.notes, "koenvh")?;
            progress(i + 1, total);
        }
        Ok(total)
    }

    /// ダウンロード済みのフォルダから読む。folder は roadbook/ を含むフォルダ(EASportsWRC/Course など)でも、
    /// roadbook/ そのものでもよい。ページが無ければ止める(それまでの分は DB に残る)。戻り値は取り込んだコースの数。
    pub fn folder(&self, folder: &Path, progress: ProgressFn<'_>) -> Result<usize> {
        let targets = self.targets()?;
        let total = targets.len();
        let base = roadbook_base(folder);
        progress(0, total);
        for (i, t) in targets.iter().enumerate() {
            self.check_cancel()?;
            let mut path = base.clone();
            for s in segments(&t.roadbook)? {
                path.push(s);
            }
            if !path.is_file() {
                return Err(Notice::new("notice-pn-not-found", &[("path", &path.display().to_string())]).into());
            }
            let html = fs::read_to_string(&path)?;
            let book = parse_roadbook(&html).map_err(|e| Notice::failed("notice-pn-read", &[("path", t.roadbook.as_str())], &e))?;
            self.store(t.stage_id, &book.notes, "folder")?;
            progress(i + 1, total);
        }
        Ok(total)
    }

    fn check_cancel(&self) -> Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(anyhow::Error::new(Cancelled));
        }
        Ok(())
    }

    /// stages.csv の roadbook 列を読み、DB にあるステージの組だけを返す。危ないパスは止める。
    fn targets(&self) -> Result<Vec<Target>> {
        let files = MasterFiles::in_dir(self.master_dir);
        if !files.stages.is_file() {
            return Err(Notice::new("notice-pn-stages-missing", &[("path", &files.stages.display().to_string())]).into());
        }
        let mut out = Vec::new();
        for row in read_csv(&files.stages)? {
            let (Some(name), Some(roadbook)) = (non_empty(&row, "stage"), non_empty(&row, "roadbook")) else {
                continue;
            };
            segments(roadbook)?;
            let stage_id: Option<i64> = self
                .con
                .query_row("SELECT id FROM stages WHERE key = ?1", [norm_key(name)], |r| r.get(0))
                .optional()?;
            if let Some(stage_id) = stage_id {
                out.push(Target { stage_id, roadbook: roadbook.to_string() });
            }
        }
        Ok(out)
    }

    /// 1 コースのノートを入れ替える(1 コースずつ commit する)。meta には取り込みの元と日時を残す。
    /// pacenotes(meta の 'pacenotes')は分析の結果を覚える目印なので、取り込みのたびに変える。
    fn store(&self, stage_id: i64, notes: &[(f64, String)], source: &str) -> Result<()> {
        let stamp = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.6f").to_string();
        let tx = self.con.unchecked_transaction()?;
        tx.execute("DELETE FROM pacenotes WHERE stage_id = ?1", [stage_id])?;
        for (i, (km, note)) in notes.iter().enumerate() {
            tx.execute(
                "INSERT INTO pacenotes (stage_id, seq, km, note) VALUES (?1, ?2, ?3, ?4)",
                params![stage_id, (i + 1) as i64, km, note],
            )?;
        }
        for (key, value) in [("pacenotes_source", source), ("pacenotes_at", stamp.as_str()), ("pacenotes", stamp.as_str())] {
            tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)", params![key, value])?;
        }
        tx.commit()?;
        Ok(())
    }
}

/// 選んだフォルダの中に roadbook/ があればそれ、無ければ選んだフォルダそのもの。
fn roadbook_base(folder: &Path) -> PathBuf {
    let inner = folder.join("roadbook");
    if inner.is_dir() {
        inner
    } else {
        folder.to_path_buf()
    }
}

/// キャッシュに保存する。途中で切れても壊れたファイルが残らないよう、一時ファイルを書いてから置き換える。
fn save_cache(path: &Path, body: &str) -> Result<()> {
    let parent = path.parent().ok_or_else(|| Notice::new("notice-pn-cache-path", &[("path", &path.display().to_string())]))?;
    fs::create_dir_all(parent)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = path.with_file_name(format!("{name}.part"));
    fs::write(&tmp, body)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_spaces_and_non_ascii_per_segment_and_keeps_the_slash() {
        assert_eq!(
            page_url("IndonesiaRally01/00 Talao.html").unwrap(),
            "https://koenvh.nl/wrc/roadbook/IndonesiaRally01/00%20Talao.html"
        );
        assert_eq!(
            page_url("NorwayRally01/03 Bergs\u{f8}ytj\u{f8}nn.html").unwrap(),
            "https://koenvh.nl/wrc/roadbook/NorwayRally01/03%20Bergs%C3%B8ytj%C3%B8nn.html"
        );
    }

    #[test]
    fn refuses_paths_that_leave_the_folder() {
        for bad in ["../x.html", "a/../b.html", "/abs.html", "a//b.html", "a\\b.html", "C:x.html", ""] {
            assert!(segments(bad).is_err(), "{bad} を通した");
        }
    }

    #[test]
    fn the_web_fetcher_only_talks_https() {
        // 取得は https だけ(リダイレクトで http に落ちない)。60 秒の時間制限は ureq の設定に任せる
        let fetcher = WebFetcher::new();
        assert!(fetcher.agent.config().https_only());
    }

    #[test]
    fn unescapes_the_named_and_numeric_references() {
        assert_eq!(unescape("&#8853; a &gt; b &amp; &lt;c&gt; &quot;d&quot; &#x2295; &nbsp;"), "⊕ a > b & <c> \"d\" ⊕ \u{a0}");
        assert_eq!(unescape("&unknown; &#xZZ;"), "&unknown; &#xZZ;");
    }
}
