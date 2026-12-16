//! 画面の答え合わせに使う、公開のテスト用 DB の中身(tests/fixtures/pages_db.sql)を作る。
//! 作り直すのは fixture を変えたときなどだけ、手で回す:
//!   cargo test -p titanokorys_core --test pages_fixture -- --ignored
//!
//! 公開の fixture(OCR の結果)を取り込み(キャッシュだけを使う)、作り物の走行・メモ・リタイア・
//! ペースノートを足して、SQL(BEGIN ... COMMIT と user_version)に書き出す。値はすべて作り物。
//! 普段のテストは SQL を読むだけで、このファイルの中身は動かさない。

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use anyhow::{bail, Result};
use rusqlite::{types::ValueRef, Connection};
use titanokorys_core::db::{self, SCHEMA_VERSION};
use titanokorys_core::ingest::{ingest, Paths, Progress, Readers};
use titanokorys_core::runs::{check_run, Run};
use titanokorys_core::shot;
use titanokorys_core::store::{run_key, save_runs};

/// 取り込み元の WRC のフォルダ名(ingest テストと同じ)。
const WRC_FOLDER: &str = "EA SPORTS WRC";

const TOYOTA: &str = "Toyota GR Yaris Rally1 HYBRID '24";
const NR4: &str = "SUBARU WRX STI NR4";

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ocr")
}

fn sql_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pages_db.sql")
}

fn master_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

/// 公開 fixture の名前(20261209230323 など。名前順)。
fn stems() -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(fixture_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

/// アプリのデータに、fixture の画像(中身はダミー)と、その sha1 で引けるキャッシュを置く。
fn app_data_with_caches(data: &Path) {
    let folder = data.join("screenshots").join(WRC_FOLDER);
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir_all(data.join("ocr_cache")).unwrap();
    for stem in stems() {
        let image = folder.join(format!("EA SPORTS™ WRC_{stem}.png"));
        fs::write(&image, format!("dummy image {stem}")).unwrap();
        let sha = shot::sha1_file(&image).unwrap();
        fs::copy(fixture_dir().join(format!("{stem}.json")), data.join("ocr_cache").join(format!("{sha}.json"))).unwrap();
    }
}

/// 1000 分の 1 秒を 'mm:ss.mmm' にする(取り込みの形式と同じ)。
fn fmt_ms(ms: i64) -> String {
    format!("{:02}:{:02}.{:03}", ms / 60000, ms / 1000 % 60, ms % 1000)
}

/// 区間の時間(ミリ秒)から作り物の走行を作る。ペナルティは最後の区間に含める(ゲームの画面どおり)。
/// 区間が無いとき(リタイア)は、タイムがペナルティと同じになる。
fn timed_run(taken_at: &str, stage: &str, car: &str, weather: &str, splits: &[i64], penalty_ms: i64) -> Run {
    let mut splits = splits.to_vec();
    if let Some(last) = splits.last_mut() {
        *last += penalty_ms;
    }
    let total: i64 = if splits.is_empty() { penalty_ms } else { splits.iter().sum() };
    let mut run = Run {
        taken_at: taken_at.to_string(),
        mode: "Time Trial".to_string(),
        stage: stage.to_string(),
        weather: weather.to_string(),
        car: car.to_string(),
        time: fmt_ms(total),
        penalty: fmt_ms(penalty_ms),
        ..Default::default()
    };
    for (i, ms) in splits.iter().enumerate() {
        run.splits.insert(i as u32 + 1, fmt_ms(*ms));
    }
    run.check = check_run(&run, false);
    run
}

/// 基準の区間に、番号ごとのずれを足した区間を作る(ずれは決まりで作る。乱数は使わない)。
fn varied(base: &[i64], i: i64, spread: &[i64]) -> Vec<i64> {
    base.iter()
        .zip(spread)
        .enumerate()
        .map(|(j, (b, s))| b + ((i * (37 + 16 * j as i64)) % (2 * s)) - s)
        .collect()
}

/// 作り物の走行・メモ・リタイア・ペースノートを足す。
fn add_synthetic(con: &Connection) -> Result<()> {
    let mut runs = Vec::new();

    // Vellavere の Toyota: 12 走になるよう 9 走足す(取り込み分の 3 走と合わせる)。雨の回が混ざる。
    let vellavere_toyota = [71868, 48201, 43421, 52053];
    for i in 1..=9 {
        let splits = varied(&vellavere_toyota, i, &[200, 150, 100, 50]);
        let penalty = if i == 4 { 5000 } else { 0 };
        let weather = if i % 3 == 0 { "Rain" } else { "Dry" };
        runs.push(timed_run(&format!("2026-12-12 20:{i:02}:00"), "Vellavere", TOYOTA, weather, &splits, penalty));
    }

    // Vellavere の NR4: 別の車で 3 走
    let vellavere_nr4 = [70512, 47230, 44105, 51350];
    for i in 1..=3 {
        let splits = varied(&vellavere_nr4, i, &[120, 100, 90, 60]);
        runs.push(timed_run(&format!("2026-12-12 21:{i:02}:00"), "Vellavere", NR4, "Dry", &splits, 0));
    }

    // Lake Mikawa の Toyota: 区間が 8 つそろった走行を 6 走
    let lake_mikawa = [41000, 38000, 45000, 40000, 39000, 42000, 37000, 44000];
    for i in 1..=6 {
        let splits = varied(&lake_mikawa, i, &[100, 100, 100, 100, 100, 100, 100, 100]);
        runs.push(timed_run(&format!("2026-12-12 22:{i:02}:00"), "Lake Mikawa", TOYOTA, "Dry", &splits, 0));
    }

    // リタイア 1 走(Club などと同じく、タイムの欄がペナルティと同じ打ち切りの時間)
    let retired = timed_run("2026-12-12 23:00:00", "Orewa", NR4, "Dry", &[], 960_000);
    runs.push(retired);

    // save_runs は、スクショ由来(origin = 'screenshot')で今回の一覧に無い行を消す。
    // 取り込んだ 11 走を消さないよう、保存の間だけ origin を 'csv' にして守り、後で戻す。
    con.execute("UPDATE runs SET origin = 'csv'", [])?;
    save_runs(con, &runs)?;
    con.execute("UPDATE runs SET origin = 'screenshot' WHERE origin = 'csv'", [])?;

    // メモ 1 件(Vellavere の NR4 の 2 走目)
    let memo_key = run_key(&runs[10]);
    con.execute("UPDATE runs SET memo = ?1 WHERE run_key = ?2", ["テスト用のメモ(作り物)", memo_key.as_str()])?;

    // ペースノート 2 ステージ分(30 行ずつ。作り物)
    let notes = [
        "R4 ⊕ L3", "jct Rhp", "Cr", "L2 !", "Hp", "R5", "L4 blind", "jct L3", "S", "R3 ⊖",
    ];
    for stage in ["Vellavere", "Lake Mikawa"] {
        let stage_id: i64 = con.query_row("SELECT id FROM stages WHERE name = ?1", [stage], |r| r.get(0))?;
        for seq in 1..=30i64 {
            let km = seq as f64 * 0.18;
            let note = notes[(seq as usize - 1) % notes.len()];
            con.execute(
                "INSERT INTO pacenotes (stage_id, seq, km, note) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![stage_id, seq, km, note],
            )?;
        }
    }
    Ok(())
}

/// 表と View と行を、SQL の文に書き出す(sqlite3 の .dump と同じ考え方。版も書く)。
fn dump(con: &Connection) -> Result<String> {
    let mut out = String::new();
    writeln!(out, "-- 画面の答え合わせ用のテスト DB(作り物の値だけ)。作り直し: cargo test -p titanokorys_core --test pages_fixture -- --ignored")?;
    writeln!(out, "BEGIN TRANSACTION;")?;
    let tables = schema_items(con, "table")?;
    for (_, sql) in &tables {
        writeln!(out, "{sql};")?;
    }
    for (name, _) in &tables {
        let mut stmt = con.prepare(&format!("SELECT * FROM \"{name}\" ORDER BY rowid"))?;
        let cols = stmt.column_count();
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let mut values = Vec::with_capacity(cols);
            for i in 0..cols {
                values.push(sql_literal(row.get_ref(i)?));
            }
            writeln!(out, "INSERT INTO \"{name}\" VALUES({});", values.join(", "))?;
        }
    }
    for (_, sql) in schema_items(con, "index")? {
        writeln!(out, "{sql};")?;
    }
    for (_, sql) in schema_items(con, "view")? {
        writeln!(out, "{sql};")?;
    }
    writeln!(out, "COMMIT;")?;
    writeln!(out, "PRAGMA user_version = {SCHEMA_VERSION};")?;
    Ok(out)
}

/// sqlite_master から、種類ごとの (名前, 定義)。内部の表(sqlite_ で始まるもの)と、定義の無いもの(自動の索引)は除く。
fn schema_items(con: &Connection, kind: &str) -> Result<Vec<(String, String)>> {
    let mut stmt = con.prepare(
        "SELECT name, sql FROM sqlite_master WHERE type = ?1 AND name NOT LIKE 'sqlite_%' AND sql IS NOT NULL ORDER BY rowid",
    )?;
    let items = stmt
        .query_map([kind], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(items)
}

/// SQL の値の書き方。実数は小数点を残す(REAL の列の型を変えないため)。
fn sql_literal(v: ValueRef) -> String {
    match v {
        ValueRef::Null => "NULL".to_string(),
        ValueRef::Integer(i) => i.to_string(),
        ValueRef::Real(f) => format!("{f:?}"),
        ValueRef::Text(t) => format!("'{}'", String::from_utf8_lossy(t).replace('\'', "''")),
        ValueRef::Blob(b) => format!("X'{}'", hex::encode(b)),
    }
}

/// 公開 fixture を取り込み、作り物を足して SQL の文字列を作る(DB は一時フォルダに作る)。
fn build_sql() -> Result<String> {
    let t = tempfile::tempdir()?;
    let data = t.path().join("app");
    app_data_with_caches(&data);
    let con = db::connect(&data.join("wrc.db"))?;
    let paths = Paths {
        data_dir: data.clone(),
        models_dir: data.join("no-models"),
        ort_lib: data.join("no-ort"),
        master_dir: master_dir(),
    };
    let mut readers = Readers::new(|| bail!("OCR を呼んではいけない(キャッシュが全部あるはず)"));
    let cancel = AtomicBool::new(false);
    ingest(&paths, &con, None, &mut readers, |_: Progress| {}, &cancel)?;
    add_synthetic(&con)?;
    dump(&con)
}

#[test]
#[ignore = "tests/fixtures/pages_db.sql を作り直すときだけ手で回す"]
fn regenerate_pages_db_sql() {
    let sql = build_sql().expect("テスト用 DB の SQL を作る");
    fs::write(sql_path(), sql).expect("pages_db.sql を書く");
    eprintln!("書きました: {}", sql_path().display());
}
