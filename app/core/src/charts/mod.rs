//! ステージ画面などのグラフと分析(Python 版 charts.py)。
//! 役割で分ける: fmt(数値と文字の書き方)・stats(統計と目盛り)・svg(SVG の部品)・runs(分析に使う走行)・
//! course(ペースノートから読むコースの形)・trend(推移)・sections(区間の分析)・verdict(ひとこと総評)。

pub mod conditions;
pub mod consistency;
pub mod course;
pub mod fmt;
pub mod runs;
pub mod sections;
pub mod stats;
pub mod svg;
pub mod trend;
pub mod verdict;
