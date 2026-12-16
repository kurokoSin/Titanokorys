//! 作者の実データ(private/wrc.db)で、Python 版と Rust 版の画面を比べる。手で回す(#[ignore])。
//! private/ が無ければ飛ばす。実データは読むだけ: 一時フォルダに 2 つコピーし、片方を Python 版に、
//! もう片方を Rust 版に(v6 に移して)読ませる。private/ には書かない。
//!   cargo test -p titanokorys_core --test pages_parity_real -- --ignored --nocapture
#![cfg(unix)]

#[path = "common/pages.rs"]
mod pages;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use pages::{check_same, python_bin, render_python, render_rust, repo_dir};
use rusqlite::Connection;
use titanokorys_core::db;

/// 比べる組。画面を Rust に移したタスクが、ここに足していく。
const ENABLED: &[Group] = &[Group::Runs, Group::StagePages, Group::RunPages, Group::StageIndex, Group::Cars, Group::Insights];

/// 比べる URL の組。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    /// 走行一覧(全部 / ステージで絞る / 検索)
    Runs,
    /// ステージの画面(走行の多い 10 ステージ × 既定の車)
    StagePages,
    /// 1 走の詳細(全部の中から等間隔に 20 件)
    RunPages,
    /// ステージ別の一覧
    StageIndex,
    /// 車種の一覧
    Cars,
    /// 練習の分析
    Insights,
}

const ALL_GROUPS: [Group; 6] =
    [Group::Runs, Group::StagePages, Group::RunPages, Group::StageIndex, Group::Cars, Group::Insights];

fn private_dir() -> Option<PathBuf> {
    let p = repo_dir().join("private");
    let ready = p.join("wrc.db").exists() && p.join("Screenshots").exists() && p.join("tools/render_pages.py").exists();
    if ready {
        Some(p)
    } else {
        eprintln!("skip: private/ が無いので、作者の実データの答え合わせを飛ばします");
        None
    }
}

/// private/wrc.db(と WAL・共有メモリ)を dir にコピーする。元のファイルは開かない。
fn copy_db(private: &Path, dir: &Path) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    for name in ["wrc.db", "wrc.db-wal", "wrc.db-shm"] {
        let from = private.join(name);
        if from.exists() {
            fs::copy(&from, dir.join(name)).unwrap();
        }
    }
    dir.join("wrc.db")
}

/// URL の部品として書けるように %XX にする(英数字と -._~ だけは残す)。
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// 走行の多いステージ(記録のあるもの。上位 10)。
fn top_stages(con: &Connection) -> Vec<String> {
    let mut stmt = con
        .prepare("SELECT stage FROM v_runs WHERE stale = 0 GROUP BY stage ORDER BY COUNT(*) DESC, stage LIMIT 10")
        .unwrap();
    stmt.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
}

/// ステージの画面が既定で選ぶ車(webapp.stage_page と同じ決まり): 走行の多い車、同じなら自己ベストの速い車、
/// それも同じなら先に走った車。走行は stale を含めて数える(Python 版と同じ)。
fn default_car(con: &Connection, stage: &str) -> Option<String> {
    let mut stmt = con
        .prepare(
            "SELECT car, COUNT(*), MIN(CASE WHEN stale = 0 THEN time_sec END), MIN(taken_at)
             FROM v_runs WHERE stage = ?1 AND car IS NOT NULL GROUP BY car",
        )
        .unwrap();
    let mut cars: Vec<(String, i64, Option<f64>, String)> = stmt
        .query_map([stage], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    cars.sort_by(|a, b| {
        let best = |c: &(String, i64, Option<f64>, String)| c.2.unwrap_or(f64::INFINITY);
        b.1.cmp(&a.1).then(best(a).total_cmp(&best(b))).then(a.3.cmp(&b.3))
    });
    cars.into_iter().next().map(|c| c.0)
}

/// 組ごとの URL を作る。ステージ・車・走行は DB から決める(同じ DB なら同じ URL になる)。
fn page_urls(con: &Connection) -> Vec<(Group, String)> {
    let mut out = Vec::new();
    let stages = top_stages(con);
    out.push((Group::Runs, "/".to_string()));
    if let Some(top) = stages.first() {
        out.push((Group::Runs, format!("/?stage={}", encode(top))));
        out.push((Group::Runs, format!("/?q={}", encode(top))));
        let rally: Option<String> = con
            .query_row("SELECT rally FROM v_runs WHERE stage = ?1 AND rally IS NOT NULL LIMIT 1", [top], |r| r.get(0))
            .ok();
        if let Some(rally) = rally {
            out.push((Group::Runs, format!("/?rally={}&limit=20", encode(&rally))));
        }
    }
    let class: Option<String> = con
        .query_row(
            "SELECT car_class FROM v_runs WHERE car_class IS NOT NULL GROUP BY car_class ORDER BY COUNT(*) DESC, car_class LIMIT 1",
            [],
            |r| r.get(0),
        )
        .ok();
    if let Some(class) = class {
        out.push((Group::Runs, format!("/?car_class={}&limit=200", encode(&class))));
    }
    out.push((Group::Runs, "/?q=%E5%AD%98%E5%9C%A8%E3%81%97%E3%81%AA%E3%81%84%E8%AA%9E".to_string()));
    for stage in &stages {
        if let Some(car) = default_car(con, stage) {
            out.push((Group::StagePages, format!("/stage/{}?car={}", encode(stage), encode(&car))));
        }
    }
    let ids: Vec<i64> = {
        let mut stmt = con.prepare("SELECT id FROM v_runs ORDER BY id").unwrap();
        stmt.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
    };
    let n = ids.len();
    let take = 20.min(n);
    for k in 0..take {
        out.push((Group::RunPages, format!("/run/{}", ids[k * n / take])));
    }
    out.push((Group::StageIndex, "/stages".to_string()));
    out.push((Group::Cars, "/cars".to_string()));
    out.push((Group::Insights, "/insights".to_string()));
    out
}

#[test]
#[ignore = "作者の実データで回す(private/ が必要)"]
fn real_pages_match_python() {
    let Some(private) = private_dir() else { return };
    let Some(py) = python_bin() else {
        eprintln!("skip: Python 版が無い");
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let py_db = copy_db(&private, &t.path().join("python"));
    let rust_db = copy_db(&private, &t.path().join("rust"));
    // Rust 版のデータ: 画像は private/Screenshots を symlink で見せる(読むだけ)
    let rust_data = t.path().join("rust_app");
    fs::create_dir_all(&rust_data).unwrap();
    symlink(private.join("Screenshots"), rust_data.join("screenshots")).unwrap();

    // Rust 版の DB を v6 にそろえて URL を作る(開くのはコピーだけ)
    let urls = {
        let con = db::connect(&rust_db).unwrap();
        page_urls(&con)
    };
    let picked: Vec<&str> = urls.iter().filter(|(g, _)| ENABLED.contains(g)).map(|(_, u)| u.as_str()).collect();
    eprintln!("URL {} 件のうち、比べるのは {} 件", urls.len(), picked.len());
    if picked.is_empty() {
        eprintln!("ENABLED が空なので比べない(URL の作り方だけ確かめた)");
        return;
    }

    let python = render_python(&py, &py_db, &private.join("Screenshots"), &picked, &t.path().join("work"));
    let rust = render_rust(&rust_db, &rust_data, &picked);
    let failures: Vec<String> = picked
        .iter()
        .zip(&python)
        .zip(&rust)
        .filter_map(|((url, want), got)| check_same(url, want, got).err())
        .collect();
    assert!(failures.is_empty(), "実データで画面が違う:\n{}", failures.join("\n\n"));
}

#[test]
#[ignore = "作者の実データで回す(private/ が必要)"]
fn page_url_list_covers_every_group_on_the_real_db() {
    let Some(private) = private_dir() else { return };
    let t = tempfile::tempdir().unwrap();
    let con = db::connect(&copy_db(&private, t.path())).unwrap();
    let urls = page_urls(&con);
    for g in ALL_GROUPS {
        assert!(urls.iter().any(|(x, _)| *x == g), "{g:?} の URL が無い");
    }
    eprintln!("URL の例: {:?}", urls.iter().take(3).collect::<Vec<_>>());
}
