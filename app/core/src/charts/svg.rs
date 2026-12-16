//! SVG の部品(Python 版 charts.py の Svg・point・path・end_labels・tip_attr)。
//! 座標は f64。Python の f"{x:.1f}" は {:.1} で書く。Python が小数のまま書き出す値は py_float で書く。

use super::fmt::esc;

/// すべてのグラフの viewBox の幅。
pub const W: f64 = 720.0;
/// 青の濃淡(ロスの小 → 大)。
pub const SEQ: [&str; 6] = ["#cce3fd", "#9dc8f7", "#6aabf1", "#338ced", "#2370cd", "#0f4a96"];
/// この段から上は白文字(4 段目 #338ced に白は 3.4:1 で足りない。黒なら 5.1:1)。
pub const SEQ_DARK_TEXT: usize = 4;

/// 余白(左・右・上・下)。
#[derive(Clone, Copy)]
pub struct Margin {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

impl Margin {
    pub const DEFAULT: Margin = Margin { left: 64.0, right: 16.0, top: 16.0, bottom: 36.0 };
}

/// SVG の作りかけ。部品を足していき、render で閉じる。
pub struct Svg {
    pub h: f64,
    label: String,
    pub l: f64,
    pub r: f64,
    pub t: f64,
    pub b: f64,
    parts: Vec<String>,
}

impl Svg {
    pub fn new(h: f64, label: &str, m: Margin) -> Svg {
        Svg { h, label: label.to_string(), l: m.left, r: W - m.right, t: m.top, b: h - m.bottom, parts: Vec::new() }
    }

    pub fn add(&mut self, s: String) {
        self.parts.push(s);
    }

    /// 横の目盛り線と、左の目盛りの文字。
    pub fn hgrid(&mut self, y: f64, text: &str) {
        self.add(format!(
            r#"<line class="gridline" x1="{l}" x2="{r}" y1="{y:.1}" y2="{y:.1}"/><text class="tick" x="{x}" y="{ty:.1}" text-anchor="end">{t}</text>"#,
            l = self.l,
            r = self.r,
            x = self.l - 8.0,
            ty = y + 4.0,
            t = esc(text)
        ));
    }

    /// 下の目盛りの文字(y を省けば、下の軸の下)。
    pub fn vtick(&mut self, x: f64, text: &str, y: Option<f64>) {
        let y = y.unwrap_or(self.b + 18.0);
        self.add(format!(r#"<text class="tick" x="{x:.1}" y="{y:.1}" text-anchor="middle">{}</text>"#, esc(text)));
    }

    /// 軸の線(y を省けば下の軸)。
    pub fn baseline(&mut self, y: Option<f64>) {
        let y = y.unwrap_or(self.b);
        self.add(format!(r#"<line class="axis" x1="{l}" x2="{r}" y1="{y:.1}" y2="{y:.1}"/>"#, l = self.l, r = self.r));
    }

    /// 閉じて、HTML として出せる文字列にする(テンプレートでは |safe で出す)。
    pub fn render(&self) -> String {
        format!(
            r#"<svg viewBox="0 0 {W} {h}" role="img" aria-label="{label}">{body}</svg>"#,
            h = self.h,
            label = esc(&self.label),
            body = self.parts.concat()
        )
    }
}

/// ツールチップの属性(data-tip)。
pub fn tip_attr(text: &str) -> String {
    format!(r#"data-tip="{}""#, esc(text))
}

/// 点(触れると tip、クリックで href)。ring は輪の印(ベストの点などに使う)。
pub fn point(x: f64, y: f64, slot: usize, tip: &str, href: Option<&str>, r: f64, ring: bool) -> String {
    let h = href.map(|h| format!(r#" data-href="{}""#, esc(h))).unwrap_or_default();
    let mut s = format!(
        r#"<g><circle class="hit" cx="{x:.1}" cy="{y:.1}" r="12" {tip}{h}/><circle class="dot" cx="{x:.1}" cy="{y:.1}" r="{r}" style="fill: var(--series-{slot})"/>"#,
        tip = tip_attr(tip)
    );
    if ring {
        s += &format!(
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{}" fill="none" style="stroke: var(--series-{slot})" stroke-width="2" pointer-events="none"/>"#,
            r + 4.0
        );
    }
    s + "</g>"
}

/// 線。ctx は比べるための背景の線(灰色・細め。slot の色は使わない)。step は階段状に結ぶ。
pub fn path(pts: &[(f64, f64)], slot: usize, dash: bool, step: bool, ctx: bool) -> String {
    let Some(first) = pts.first() else { return String::new() };
    let mut d = format!("M{:.1},{:.1}", first.0, first.1);
    for &(x, y) in &pts[1..] {
        if step {
            d += &format!(" H{x:.1} V{y:.1}");
        } else {
            d += &format!(" L{x:.1},{y:.1}");
        }
    }
    let da = if dash { r#" stroke-dasharray="5 4""# } else { "" };
    if ctx {
        format!(r#"<path class="series ctx" d="{d}"{da}/>"#)
    } else {
        format!(r#"<path class="series" d="{d}" style="stroke: var(--series-{slot})"{da}/>"#)
    }
}

/// 線の右端のラベルの y を、重ならないように上下にずらす(上下の余白に収める)。
/// items は (y, 付随する値)。並びは y の順になる。
pub fn end_labels<T: Clone>(mut items: Vec<(f64, T)>, top: f64, bottom: f64, gap: f64) -> Vec<(f64, T)> {
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut ys: Vec<f64> = Vec::with_capacity(items.len());
    for (y, _) in &items {
        let v = match ys.last() {
            Some(&prev) => y.max(prev + gap),
            None => y.max(top),
        };
        ys.push(v);
    }
    if let Some(&last) = ys.last() {
        let over = last - bottom;
        if over > 0.0 {
            ys = ys.iter().map(|y| top.max(y - over)).collect();
            for i in (0..ys.len().saturating_sub(1)).rev() {
                ys[i] = ys[i].min(ys[i + 1] - gap);
            }
        }
    }
    ys.into_iter().zip(items).map(|(ny, (_, t))| (ny, t)).collect()
}
