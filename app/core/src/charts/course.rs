//! ペースノートから読む、コースの形と注意する要素(Python 版 charts.py の「ペースノート」「区間」の前半)。
//! コーナーの帯(_draw_strip・_draw_lane)と、高速区間・注意する要素の判定。

use std::sync::OnceLock;

use regex::Regex;
use serde::Serialize;

use super::fmt::{esc, py_float};
use super::svg::{tip_attr, Margin, Svg};
use crate::i18n::{int_arg, s as txt, Tr};

/// コーナーのきつさ → 曲がる角度(度)の目安。ペースノートの数字は段階で、角度そのものは書かれていない。
pub const CORNER_ANGLE: [(&str, i64); 10] =
    [("1", 100), ("2", 75), ("3", 55), ("4", 38), ("5", 24), ("6", 12), ("sq", 90), ("hp", 170), ("sl", 6), ("flt", 4)];
/// これ以上(4 かそれよりきつい)を「きついコーナー」とする。
pub const HARD: i64 = 38;
/// きついコーナーの無い区間がこれ(km)以上続けば「高速」。
pub const FAST_GAP: f64 = 0.3;
/// これ以上はヘアピン(印を付ける)。「1」(100°)まで印を付けると、つづら折りのコースが印だらけになる。
pub const HAIRPIN: i64 = 140;
/// クレストからこの距離(km)以内のきついコーナーも「見えないコーナー」とする。
pub const CREST_AFTER: f64 = 0.1;
/// 帯の下の、注意する要素の印(□ ⌒ J ! Y)の段の高さ。
pub const LANE: f64 = 13.0;
/// 印が重なるときに残す順。
const GLYPH_ORDER: [&str; 5] = ["caution", "jump", "sq", "blind", "jct"];

/// 注意する要素の種類: (種類, 名前の文言のキー, 帯の印, 見直すことの文言のキー)。印の無いものは帯に描かない(込み合うため)。
pub const HAZARDS: [(&str, &str, &str, &str); 8] = [
    ("sq", "hazard-sq", "□", "hazard-sq-todo"),
    ("hp", "hazard-hp", "", "hazard-hp-todo"),
    ("blind", "hazard-blind", "⌒", "hazard-blind-todo"),
    ("jump", "hazard-jump", "J", "hazard-jump-todo"),
    ("caution", "hazard-caution", "!", "hazard-caution-todo"),
    ("jct", "hazard-jct", "Y", "hazard-jct-todo"),
    ("tighten", "hazard-tighten", "", "hazard-tighten-todo"),
    ("surface", "hazard-surface", "", "hazard-surface-todo"),
];

/// 練習の分析(弱点の傾向・鍛えるステージ)だけで数える要素: (種類, 名前の文言のキー, 帯の印, 見直すことの文言のキー)。
/// ステージ画面の印・ひとことには使わない(込み合うため)。
pub const MARKS: [(&str, &str, &str, &str); 6] = [
    ("bridge", "mark-bridge", "", "mark-bridge-todo"),
    ("slw", "mark-slw", "", "mark-slw-todo"),
    ("sdn", "mark-sdn", "", "mark-sdn-todo"),
    ("long", "mark-long", "", "mark-long-todo"),
    ("short", "mark-short", "", "mark-short-todo"),
    ("gentle", "mark-gentle", "", "mark-gentle-todo"),
];

/// 種類 → HAZARDS(か MARKS)の行。
pub fn hazard_info(kind: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    HAZARDS.iter().chain(MARKS.iter()).copied().find(|h| h.0 == kind).expect("HAZARDS か MARKS にある種類")
}

/// 注意する要素の名前(言語に合わせて)。
pub fn hazard_name(tr: Tr, kind: &str) -> String {
    tr.t(hazard_info(kind).1, &[])
}

/// 注意する要素の見直すこと(言語に合わせて)。
pub fn hazard_todo(tr: Tr, kind: &str) -> String {
    tr.t(hazard_info(kind).3, &[])
}

/// 「名前 n」の並び(ツールチップ用)。区切りは言語に合わせる。
pub fn hazard_count_list(tr: Tr, cnt: &[(&str, usize)]) -> String {
    let parts: Vec<String> = cnt
        .iter()
        .map(|(k, n)| tr.t("hazard-count", &[("name", txt(hazard_name(tr, k))), ("n", int_arg(*n as i64))]))
        .collect();
    parts.join(tr.t("list-sep", &[]).as_str())
}

/// きついコーナー 1 つ(ペースノート 1 行から)。
#[derive(Debug, Clone)]
pub struct Corner {
    pub km: f64,
    /// 'L' か 'R'
    pub lr: char,
    pub angle: i64,
    pub note: String,
}

/// 注意する要素 1 つ。
#[derive(Debug, Clone)]
pub struct Hazard {
    pub km: f64,
    pub kind: &'static str,
    pub note: String,
}

/// 「L3」「R sq」などのコーナーの記号(前が英字でなく、後ろが小文字でないもの)。
fn corner_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Python の (?<![A-Za-z]) と (?![a-z]) を、直前の 1 文字と直後の 1 文字の取り方で書く
    RE.get_or_init(|| Regex::new(r"(^|[^A-Za-z])([LR])(sq|hp|sl|flt|[1-6])([^a-z]|$)").expect("正規表現"))
}

/// 最初のコーナーの記号: (L か R, 記号 "3" "sq" など)。
fn corner_match(note: &str) -> Option<(char, &str)> {
    let caps = corner_re().captures(note)?;
    let lr = caps.get(2)?.as_str().chars().next()?;
    Some((lr, caps.get(3)?.as_str()))
}

fn angle_of(kind: &str) -> i64 {
    CORNER_ANGLE.iter().find(|(k, _)| *k == kind).map(|(_, a)| *a).expect("CORNER_ANGLE にある記号")
}

fn crest_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(^|[^A-Za-z])(?:sm|b)?Cr\b").expect("正規表現"))
}

fn crest_corner_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"over (?:sm|b)?Cr\b|[LR]\w*/(?:sm|b)?Cr\b|\b(?:blind|unseen)\b").expect("正規表現"))
}

fn jump_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[Jj]mps?\b").expect("正規表現"))
}

fn jct_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b[Jj]ct\b").expect("正規表現"))
}

fn tight_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Python の (?<![<\-])>(?!⊕)
    RE.get_or_init(|| Regex::new(r"(^|[^<\-])>([^⊕]|$)").expect("正規表現"))
}

fn surface_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"/ ?(?:Gravel|Tarmac|Snow|Ice|Concrete|Cobbles)\b|\b(?:Ice|Snow|Dry|Patchy) Now\b|\bSlippy\b")
            .expect("正規表現")
    })
}

/// ペースノート → コーナーの一覧。1 つのノートに複数あれば最初の 1 つ。
pub fn corners(notes: &[(f64, String)]) -> Vec<Corner> {
    let mut out = Vec::new();
    for (km, note) in notes {
        let Some((lr, kind)) = corner_match(note) else { continue };
        let mut angle = angle_of(kind);
        if kind == "hp" && note.contains("aqt") {
            angle = 200;
        } else if kind == "hp" && note.contains("open") {
            angle = 140;
        }
        out.push(Corner { km: *km, lr, angle, note: note.clone() });
    }
    out
}

/// ペースノート → 注意すべき要素の一覧。1 つのノートに複数の種類が付くことがある。
/// 「見えないコーナー」は、4 かそれよりきついコーナーがクレスト越え・クレストの直後・blind/unseen にあるもの。
pub fn hazards(notes: &[(f64, String)]) -> Vec<Hazard> {
    let mut out = Vec::new();
    let mut last_crest: Option<f64> = None;
    for (km, note) in notes {
        let km = *km;
        let m = corner_match(note);
        let angle = m.map_or(0, |(_, kind)| angle_of(kind));
        let mut kinds: Vec<&'static str> = Vec::new();
        if m.is_some_and(|(_, k)| k == "sq") || note.replace(' ', "").contains(">sq") {
            kinds.push("sq");
        }
        if m.is_some_and(|(_, k)| k == "hp") {
            kinds.push("hp");
        }
        if angle >= HARD
            && (crest_corner_re().is_match(note) || last_crest.is_some_and(|c| km - c <= CREST_AFTER))
        {
            kinds.push("blind");
        }
        if jump_re().is_match(note) {
            kinds.push("jump");
        }
        if note.contains('!') {
            kinds.push("caution");
        }
        if jct_re().is_match(note) {
            kinds.push("jct");
        }
        if angle >= HARD && tight_re().is_match(note) {
            kinds.push("tighten");
        }
        if surface_re().is_match(note) {
            kinds.push("surface");
        }
        out.extend(kinds.into_iter().map(|kind| Hazard { km, kind, note: note.clone() }));
        if crest_re().is_match(note) && m.is_none() {
            last_crest = Some(km);
        } else if m.is_some() {
            last_crest = None;
        }
    }
    out
}

fn word_re(word: &'static str) -> Regex {
    Regex::new(&format!(r"\b{word}\b")).expect("正規表現")
}

fn short_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(?:shrt|Vshrt)\b").expect("正規表現"))
}

fn long_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(?:lg|Vlg|Xlg|XXlg)\b").expect("正規表現"))
}

/// ペースノート → 練習の分析だけで数える要素(MARKS)の一覧。橋・減速(slw)・急に現れる(sdn)は記号があれば、
/// 長いコーナー(lg 以上。Hlg は含めない)・短いコーナー(shrt・Vshrt)・緩いカーブ(4 より緩い: 5・6・sl・flt)はコーナーの行だけ。
pub fn marks(notes: &[(f64, String)]) -> Vec<Hazard> {
    static WORDS: OnceLock<[(&str, Regex); 3]> = OnceLock::new();
    let words = WORDS.get_or_init(|| [("bridge", word_re("Bridge")), ("slw", word_re("slw")), ("sdn", word_re("sdn"))]);
    let mut out = Vec::new();
    for (km, note) in notes {
        let m = corner_match(note);
        let mut kinds: Vec<&'static str> = words.iter().filter(|(_, re)| re.is_match(note)).map(|(k, _)| *k).collect();
        if m.is_some() && long_re().is_match(note) {
            kinds.push("long");
        }
        if m.is_some() && short_re().is_match(note) {
            kinds.push("short");
        }
        if m.is_some_and(|(_, k)| angle_of(k) < HARD) {
            kinds.push("gentle");
        }
        out.extend(kinds.into_iter().map(|kind| Hazard { km: *km, kind, note: note.clone() }));
    }
    out
}

/// a〜b km にある注意する要素の数(HAZARDS の順、0 は除く)。
pub fn hazard_counts(hz: &[Hazard], a: f64, b: f64) -> Vec<(&'static str, usize)> {
    HAZARDS
        .iter()
        .filter_map(|(k, ..)| {
            let n = hz.iter().filter(|h| h.kind == *k && a <= h.km && h.km < b).count();
            (n > 0).then_some((*k, n))
        })
        .collect()
}

/// きついコーナーが FAST_GAP km 以上ない区間 = 高速区間。[(始まり km, 終わり km)]。
pub fn fast_zones(cs: &[Corner], total_km: f64) -> Vec<(f64, f64)> {
    let mut hard = vec![0.0];
    hard.extend(cs.iter().filter(|c| c.angle >= HARD).map(|c| c.km));
    hard.push(total_km);
    hard.windows(2).map(|w| (w[0], w[1])).filter(|(a, b)| b - a >= FAST_GAP).collect()
}

/// コースの長さ(km)。距離が分からなければペースノートの最後の km、それも無ければ 1。
pub fn course_km(notes: &[(f64, String)], length_km: Option<f64>) -> f64 {
    let len = length_km.unwrap_or(0.0);
    if len != 0.0 {
        return len;
    }
    match notes.last() {
        Some((km, _)) if *km != 0.0 => *km,
        _ => 1.0,
    }
}

/// 印が重ならないように間引く: (位置, 種類) → (位置, 印)。gap より近い同じ印は GLYPH_ORDER の先のものを残す。
fn pick_glyphs(items: &[(f64, &str)], gap: f64) -> Vec<(f64, &'static str)> {
    let mut sorted: Vec<(f64, &str, &'static str)> = items
        .iter()
        .filter_map(|(p, k)| {
            let g = hazard_info(k).2;
            (!g.is_empty()).then_some((*p, *k, g))
        })
        .collect();
    let order = |k: &str| GLYPH_ORDER.iter().position(|x| *x == k).expect("印のある種類");
    sorted.sort_by(|a, b| order(a.1).cmp(&order(b.1)).then(a.0.total_cmp(&b.0)));
    let mut kept: Vec<(f64, &'static str)> = Vec::new();
    for (p, _, g) in sorted {
        if kept.iter().all(|(q, _)| (p - q).abs() >= gap) {
            kept.push((p, g));
        }
    }
    kept.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(b.1)));
    kept
}

/// 帯の上の段に、注意する要素の印を並べる(色ではなく記号の形で見分ける)。
fn draw_lane(tr: Tr, svg: &mut Svg, hz: &[Hazard], x_of: &dyn Fn(f64) -> f64, y: f64) {
    svg.add(format!(
        r#"<text class="tick" x="{x}" y="{y:.1}" text-anchor="end" style="font-size: 10px">{}</text>"#,
        tr.t("strip-caution", &[]),
        x = svg.l - 8.0,
        y = y + 10.0
    ));
    let items: Vec<(f64, &str)> = hz.iter().map(|h| (x_of(h.km), h.kind)).collect();
    for (x, g) in pick_glyphs(&items, 9.0) {
        svg.add(format!(r#"<text class="glyph" x="{x:.1}" y="{y:.1}" text-anchor="middle">{g}</text>"#, y = y + 10.0));
    }
}

/// コーナーの帯。上が左・下が右、棒の長さ = きつさ。ヘアピンは ▲▼ も付ける。高速区間は地を塗り「高速」と書く。
/// hz を渡すと、帯の下の段(LANE)に注意する要素の印を並べる(h には LANE を含む)。距離の目盛りは出さない(ユーザーの希望)。
pub fn draw_strip(tr: Tr, svg: &mut Svg, cs: &[Corner], y0: f64, h: f64, total_km: f64, hz: Option<&[Hazard]>) {
    // 横の位置は、グラフの左右の端から距離で決まる(呼び出し側と同じ式)
    let (sl, sr) = (svg.l, svg.r);
    let x_of = move |km: f64| sl + (sr - sl) * km / total_km;
    let x_of: &dyn Fn(f64) -> f64 = &x_of;
    let mut h = h;
    if let Some(hz) = hz {
        h -= LANE;
        draw_lane(tr, svg, hz, x_of, y0 + h + 1.0);
    }
    let mid = y0 + h / 2.0;
    for (a, b) in fast_zones(cs, total_km) {
        svg.add(format!(
            r#"<rect x="{x:.1}" y="{y0:.1}" width="{w:.1}" height="{h}" style="fill: var(--series-3); opacity: .13"/>"#,
            x = x_of(a),
            w = x_of(b) - x_of(a)
        ));
        if x_of(b) - x_of(a) > 34.0 {
            svg.add(format!(r#"<text class="tick" x="{x:.1}" y="{y:.1}">{}</text>"#, tr.t("strip-fast", &[]), x = x_of(a) + 3.0, y = y0 + h - 3.0));
        }
    }
    svg.add(format!(
        r#"<line class="axis" x1="{l}" x2="{r}" y1="{mid:.1}" y2="{mid:.1}"/>"#,
        l = svg.l,
        r = svg.r
    ));
    svg.add(format!(
        r#"<text class="tick" x="{x}" y="{y1:.1}" text-anchor="end">{left}</text><text class="tick" x="{x}" y="{y2:.1}" text-anchor="end">{right}</text>"#,
        left = tr.t("strip-left", &[]),
        right = tr.t("strip-right", &[]),
        x = svg.l - 8.0,
        y1 = y0 + 12.0,
        y2 = y0 + h - 4.0
    ));
    let half = h / 2.0 - 6.0;
    for c in cs {
        let x = x_of(c.km);
        let ln = (half * c.angle.min(180) as f64 / 180.0).max(2.0);
        let y2 = if c.lr == 'L' { mid - ln } else { mid + ln };
        let hp = c.angle >= HAIRPIN;
        let color = if hp { "--text-primary" } else { "--text-secondary" };
        svg.add(format!(
            r#"<line x1="{x:.1}" x2="{x:.1}" y1="{mid:.1}" y2="{y2:.1}" stroke-width="{w}" style="stroke: var({color})" pointer-events="none"/>"#,
            w = if hp { "2" } else { "1.4" }
        ));
        if hp {
            let d = if c.lr == 'L' { -1.0 } else { 1.0 };
            svg.add(format!(
                r#"<path d="M{a:.1},{y2:.1} L{b:.1},{y2:.1} L{x:.1},{tip:.1} Z" style="fill: var(--text-primary)" pointer-events="none"/>"#,
                a = x - 4.0,
                b = x + 4.0,
                tip = y2 + 6.0 * d
            ));
        }
    }
}

/// 区間 → (始まり km, 終わり km) の推定(Python の section_bounds)。区間タイムの比で距離を割る。
/// ゲームの区切り位置はデータに無いので、この推定を使う。times は区間の番号の順に並べて渡す。
pub fn section_bounds(times: &[(i64, f64)], total_km: f64) -> Vec<(i64, (f64, f64))> {
    let tot = super::stats::py_sum(times.iter().map(|(_, t)| *t));
    let tot = if tot == 0.0 { 1.0 } else { tot };
    let mut out = Vec::with_capacity(times.len());
    let mut acc = 0.0;
    for (k, t) in times {
        let a = total_km * acc / tot;
        acc += t;
        out.push((*k, (a, total_km * acc / tot)));
    }
    out
}

/// 1 区間ぶんのコーナーの帯を縦向きに(Python の section_strip)。上が区間の始まり、左コーナーは中心線の左。
/// 高さは区間の長さに合わせる(44〜130 px)。注意する要素の印は付けず、数だけ触れたときに出す。
pub fn section_strip(tr: Tr, cs: &[Corner], a: f64, b: f64, total_km: f64, hz: &[Hazard]) -> String {
    const WIDTH: f64 = 120.0;
    let h = ((b - a) * 30.0).clamp(44.0, 130.0);
    let mid = WIDTH / 2.0;
    let half = WIDTH / 2.0 - 8.0;
    let y_of = |km: f64| 4.0 + (h - 8.0) * (km - a) / (b - a).max(1e-9);
    let mut parts: Vec<String> = Vec::new();
    for (z0, z1) in fast_zones(cs, total_km) {
        let (y0, y1) = (z0.max(a), z1.min(b));
        if y1 > y0 {
            parts.push(format!(
                r#"<rect x="0" y="{:.1}" width="120" height="{:.1}" style="fill: var(--series-3); opacity: .13"/>"#,
                y_of(y0),
                y_of(y1) - y_of(y0)
            ));
        }
    }
    parts.push(format!(
        r#"<line x1="{m}" x2="{m}" y1="2" y2="{:.1}" style="stroke: var(--line)"/>"#,
        h - 2.0,
        m = py_float(mid)
    ));
    let inside: Vec<&Corner> = cs.iter().filter(|c| a <= c.km && c.km < b).collect();
    for c in &inside {
        let y = y_of(c.km);
        let ln = (half * c.angle.min(180) as f64 / 180.0).max(2.0);
        let x2 = if c.lr == 'L' { mid - ln } else { mid + ln };
        let hp = c.angle >= HAIRPIN;
        let (w, color) = if hp { ("2", "--text-primary") } else { ("1.3", "--text-secondary") };
        parts.push(format!(
            r#"<line x1="{m}" x2="{x2:.1}" y1="{y:.1}" y2="{y:.1}" stroke-width="{w}" style="stroke: var({color})"/>"#,
            m = py_float(mid)
        ));
        if hp {
            let d = if c.lr == 'L' { -1.0 } else { 1.0 };
            parts.push(format!(
                r#"<path d="M{x2:.1},{:.1} L{x2:.1},{:.1} L{:.1},{y:.1} Z" style="fill: var(--text-primary)"/>"#,
                y - 4.0,
                y + 4.0,
                x2 + 6.0 * d
            ));
        }
    }
    // 注意する要素の数はツールチップに出す(印は小さくて位置が読めないため付けない)
    let cnt = hazard_counts(hz, a, b);
    let hairpins = inside.iter().filter(|c| c.angle >= HAIRPIN).count();
    let mut tip = tr.t(
        "strip-section-tip",
        &[
            ("a", txt(format!("{a:.1}"))),
            ("b", txt(format!("{b:.1}"))),
            ("n", int_arg(inside.len() as i64)),
            ("h", int_arg(hairpins as i64)),
        ],
    ) + "\n";
    if !cnt.is_empty() {
        tip += &format!("{}\n", hazard_count_list(tr, &cnt));
    }
    let lines: Vec<String> = inside.iter().take(14).map(|c| format!("{:.2}  {}", c.km, c.note)).collect();
    tip += &lines.join("\n");
    if inside.len() > 14 {
        tip += &format!("\n{}", tr.t("strip-more", &[("n", int_arg((inside.len() - 14) as i64))]));
    }
    parts.push(format!(
        r#"<rect class="hit" x="0" y="0" width="120" height="{h:.1}"><title>{}</title></rect>"#,
        esc(&tip)
    ));
    format!(
        r#"<svg class="vstrip" viewBox="0 0 120 {h:.0}" width="120" height="{h:.0}" role="img" aria-label="{}">{}</svg>"#,
        esc(&tr.t("strip-aria", &[])),
        parts.concat()
    )
}

/// ペースノートのタブ用の帯(0.5 km ごとにノートを触れると出す)と、注意する要素の数。
#[derive(Serialize)]
pub struct CourseChart {
    pub svg: String,
    pub with_notes: bool,
    pub n_corners: usize,
    pub n_hairpin: usize,
    /// (名前, 印, 数)。HAZARDS の順(数が 0 のものも入る)
    pub hazard_counts: Vec<(String, String, usize)>,
}

pub fn course_chart(tr: Tr, notes: &[(f64, String)], length_km: Option<f64>) -> CourseChart {
    let cs = corners(notes);
    let total_km = course_km(notes, length_km);
    let hz = hazards(notes);
    let strip_h = 96.0 + LANE;
    let mut svg = Svg::new(8.0 + strip_h + 6.0, &tr.t("strip-label", &[]), Margin { left: 56.0, right: 30.0, top: 8.0, bottom: 6.0 });
    let (sl, sr, st) = (svg.l, svg.r, svg.t);
    let x_of = |km: f64| sl + (sr - sl) * km / total_km;
    draw_strip(tr, &mut svg, &cs, st, strip_h, total_km, Some(&hz));
    for k in 0..=((total_km / 0.5) as usize) {
        let (a, b) = (k as f64 * 0.5, (k + 1) as f64 * 0.5);
        let inside: Vec<&Corner> = cs.iter().filter(|c| a <= c.km && c.km < b).collect();
        if inside.is_empty() {
            continue;
        }
        let mut tip = format!("{}\n", tr.t("strip-range", &[("a", txt(format!("{a:.1}"))), ("b", txt(format!("{b:.1}")))]));
        tip += &inside.iter().take(12).map(|c| format!("{:.2}  {}", c.km, c.note)).collect::<Vec<_>>().join("\n");
        if inside.len() > 12 {
            tip += &format!("\n{}", tr.t("strip-more", &[("n", int_arg((inside.len() - 12) as i64))]));
        }
        svg.add(format!(
            r#"<rect class="hit" x="{:.1}" y="{st:.1}" width="{:.1}" height="{strip_h}" {}/>"#,
            x_of(a),
            x_of(b) - x_of(a),
            tip_attr(&tip)
        ));
    }
    CourseChart {
        svg: svg.render(),
        with_notes: !cs.is_empty(),
        n_corners: cs.len(),
        n_hairpin: cs.iter().filter(|c| c.angle >= HAIRPIN).count(),
        hazard_counts: HAZARDS
            .iter()
            .map(|(k, _, g, _)| (hazard_name(tr, k), g.to_string(), hz.iter().filter(|h| h.kind == *k).count()))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(list: &[(f64, &str)]) -> Vec<(f64, String)> {
        list.iter().map(|(k, n)| (*k, n.to_string())).collect()
    }

    #[test]
    fn corner_symbols_follow_the_python_patterns() {
        let cs = corners(&notes(&[(0.1, "R4 ⊕ L3"), (0.2, "LR3"), (0.3, "L3a"), (0.4, "Lhp aqt"), (0.5, "Rhp open")]));
        assert_eq!(cs.iter().map(|c| (c.lr, c.angle)).collect::<Vec<_>>(), vec![('R', 38), ('L', 200), ('R', 140)]);
    }

    #[test]
    fn marks_for_the_insights() {
        let m = marks(&notes(&[(1.0, "Bridge slw 100"), (2.0, "sdn R2 lg"), (3.0, "L6 Hlg"), (4.0, "Rsl Vlg"), (5.0, "L3"), (6.0, "R3 Vshrt"), (7.0, "shrt")]));
        let got: Vec<(f64, &str)> = m.iter().map(|h| (h.km, h.kind)).collect();
        assert_eq!(got, [(1.0, "bridge"), (1.0, "slw"), (2.0, "sdn"), (2.0, "long"), (3.0, "gentle"), (4.0, "long"), (4.0, "gentle"), (6.0, "short")]);
    }

    #[test]
    fn hazards_and_fast_zones() {
        let hz = hazards(&notes(&[(1.0, "Rsq"), (2.0, "jct L3"), (3.0, "L3 >")]));
        let kinds: Vec<(f64, &str)> = hz.iter().map(|h| (h.km, h.kind)).collect();
        assert_eq!(kinds, vec![(1.0, "sq"), (2.0, "jct"), (3.0, "tighten")]);
        // 4 かそれよりきついコーナー(L4 の 1.0 km と R1 の 1.2 km)で区切る。0.2 km の区間は高速と言えない
        let cs = corners(&notes(&[(1.0, "L4"), (1.2, "R1")]));
        assert_eq!(fast_zones(&cs, 2.0), vec![(0.0, 1.0), (1.2, 2.0)]);
        assert_eq!(course_km(&[], None), 1.0);
        assert_eq!(course_km(&notes(&[(4.5, "L3")]), None), 4.5);
    }
}
