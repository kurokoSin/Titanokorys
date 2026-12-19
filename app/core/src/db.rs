//! 走行記録の SQLite(Python 版 python/db.py の v5 を v6 にしたもの)。
//!
//! 表の関係: rallies 1─* stages 1─* runs *─1 cars *─* classes(car_classes)、runs 1─* splits / shots、
//! stages 1─* pacenotes。時間はミリ秒の整数で持ち、表示用の文字列は v_runs で作る。
//! v6 = v5 + runs.source('ps5' / 'pc')+ skipped_images(WRC ではないと分かった画像)。
//! v7 = v6 + rallies.country_en(英語の画面に出す国名。マスタの country_en から入る)。

use anyhow::Result;

use crate::notice::Notice;
use rusqlite::Connection;
use sha1::{Digest, Sha1};
use std::path::Path;
use std::sync::OnceLock;

pub const SCHEMA_VERSION: i64 = 7;
/// v_runs に列として出す区間数(splits 表には何区間でも入る)
pub const MAX_SPLITS: usize = 16;

const RUNS_DDL: &str = "CREATE TABLE IF NOT EXISTS runs (
    id                  INTEGER PRIMARY KEY,
    run_key             TEXT NOT NULL UNIQUE,
    taken_at            TEXT NOT NULL,
    mode                TEXT,
    stage_id            INTEGER NOT NULL REFERENCES stages(id),
    car_id              INTEGER REFERENCES cars(id),
    driver              TEXT,
    weather             TEXT,
    pos                 INTEGER,
    time_ms             INTEGER,
    penalty_ms          INTEGER,
    diff_ms             INTEGER,
    mark                TEXT,
    theoretical_best_ms INTEGER,
    check_status        TEXT,
    retired             INTEGER NOT NULL DEFAULT 0,
    tcs                 INTEGER,
    abs                 INTEGER,
    origin              TEXT NOT NULL DEFAULT 'screenshot',
    memo                TEXT NOT NULL DEFAULT '',
    stale               INTEGER NOT NULL DEFAULT 0,
    source              TEXT NOT NULL DEFAULT 'ps5',
    surface_condition   TEXT,
    time_of_day         TEXT
);
";

/// ミリ秒の列を 'mm:ss.mmm' にする SQL 式(Python 版 _fmt_sql と同じ)。
fn fmt_sql(col: &str, signed: bool) -> String {
    let mut body = format!(
        "printf('%02d:%02d.%03d', abs({col}) / 60000, abs({col}) / 1000 % 60, abs({col}) % 1000)"
    );
    if signed {
        body = format!("(CASE WHEN {col} < 0 THEN '-' ELSE '+' END || {body})");
    }
    format!("(CASE WHEN {col} IS NULL THEN NULL ELSE {body} END)")
}

/// 表と View の定義。中身は python/db.py の SCHEMA と同じで、v6 の追加分だけが違う。
pub fn schema() -> &'static str {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| {
        let splits: Vec<String> = (1..=MAX_SPLITS)
            .map(|i| format!("(SELECT {} FROM splits WHERE run_id = r.id AND n = {i}) AS split{i}", fmt_sql("time_ms", false)))
            .collect();
        format!(
            "PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS rallies (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE,
    country    TEXT,
    country_en TEXT
);

CREATE TABLE IF NOT EXISTS stages (
    id             INTEGER PRIMARY KEY,
    key            TEXT NOT NULL UNIQUE,
    name           TEXT NOT NULL,
    name_ja        TEXT,
    name_ja_source TEXT,
    rally_id       INTEGER REFERENCES rallies(id),
    length_km      REAL,
    surface        TEXT,
    surface_detail TEXT,
    elevation_m    REAL,
    dlc            TEXT,
    in_master      INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS classes (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE,
    sort_order INTEGER NOT NULL DEFAULT 999
);

CREATE TABLE IF NOT EXISTS cars (
    id           INTEGER PRIMARY KEY,
    key          TEXT NOT NULL UNIQUE,
    name         TEXT NOT NULL,
    manufacturer TEXT,
    year         INTEGER,
    drivetrain   TEXT,
    power_bhp    INTEGER,
    engine_cc    INTEGER,
    cylinders    INTEGER,
    weight_kg    INTEGER,
    content_pack TEXT,
    in_master    INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS car_classes (
    car_id   INTEGER NOT NULL REFERENCES cars(id) ON DELETE CASCADE,
    class_id INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    PRIMARY KEY (car_id, class_id)
);

{RUNS_DDL}
CREATE INDEX IF NOT EXISTS runs_stage_car ON runs(stage_id, car_id);

CREATE TABLE IF NOT EXISTS pacenotes (
    stage_id INTEGER NOT NULL REFERENCES stages(id) ON DELETE CASCADE,
    seq      INTEGER NOT NULL,
    km       REAL NOT NULL,
    note     TEXT NOT NULL,
    PRIMARY KEY (stage_id, seq)
);

CREATE TABLE IF NOT EXISTS splits (
    run_id  INTEGER NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    n       INTEGER NOT NULL,
    time_ms INTEGER NOT NULL,
    PRIMARY KEY (run_id, n)
);

CREATE TABLE IF NOT EXISTS shots (
    run_id   INTEGER NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    filename TEXT NOT NULL,
    PRIMARY KEY (run_id, filename)
);

CREATE TABLE IF NOT EXISTS skipped_images (
    path  TEXT NOT NULL,
    size  INTEGER NOT NULL,
    mtime INTEGER NOT NULL,
    PRIMARY KEY (path, size, mtime)
);

CREATE VIEW IF NOT EXISTS v_runs AS
SELECT
    r.id, r.run_key, r.taken_at, r.mode,
    ra.name AS rally, ra.country, ra.country_en,
    s.name AS stage, s.name_ja AS stage_ja, r.weather, r.surface_condition, r.time_of_day,
    COALESCE(s.surface_detail, s.surface) AS surface,
    s.length_km AS distance_km, s.elevation_m,
    c.manufacturer, c.name AS car,
    (SELECT group_concat(name, ' / ') FROM (
        SELECT cl.name FROM car_classes cc JOIN classes cl ON cl.id = cc.class_id
        WHERE cc.car_id = c.id ORDER BY cl.sort_order)) AS car_class,
    c.year, c.drivetrain, c.power_bhp, c.weight_kg,
    r.pos,
    CASE WHEN r.time_ms IS NULL THEN 'DNF' ELSE {time} END AS time,
    CASE WHEN r.retired THEN NULL ELSE r.time_ms / 1000.0 END AS time_sec,
    r.retired,
    {penalty} AS penalty,
    {diff} AS diff, r.mark,
    {splits},
    {tb} AS theoretical_best,
    r.check_status AS \"check\", r.driver,
    (SELECT group_concat(filename, ' ') FROM (SELECT filename FROM shots WHERE run_id = r.id ORDER BY filename)) AS shots,
    r.tcs, r.abs, r.origin,
    r.memo, r.stale,
    r.stage_id, r.car_id, r.source
FROM runs r
JOIN stages s ON s.id = r.stage_id
LEFT JOIN rallies ra ON ra.id = s.rally_id
LEFT JOIN cars c ON c.id = r.car_id;
",
            time = fmt_sql("r.time_ms", false),
            penalty = fmt_sql("r.penalty_ms", false),
            diff = fmt_sql("r.diff_ms", true),
            splits = splits.join(",\n    "),
            tb = fmt_sql("r.theoretical_best_ms", false),
        )
    })
}

fn schema_hash() -> String {
    hex::encode(Sha1::digest(schema().as_bytes()))
}

/// DB を開く。v5 なら v6 に移す。表と View の定義を流すのは、版か定義のハッシュが変わったときだけ
/// (毎回流すと View の作り直しで書き込みが起き、画面が遅くなる。Python 版と同じ考え方)。
/// 移行・定義・ハッシュ・版の書き込みは 1 つのトランザクションなので、途中で止まっても元の状態に戻り、開き直せる。
pub fn connect(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let con = Connection::open(path)?;
    // 取り込み(別スレッドの接続)と画面の接続が同じ DB を使う。ロックの待ちと、読みと書きの並びをここで決める。
    // busy_timeout は版の更新(BEGIN IMMEDIATE)より前に入れる。WAL なら読んでいる間も書ける。
    con.execute_batch("PRAGMA busy_timeout = 5000")?;
    con.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    if needs_update(&con)? {
        con.execute_batch("BEGIN IMMEDIATE")?;
        // 待っている間に別のプロセスが済ませたかもしれないので、ロックを取ってからもう一度見る
        let result = needs_update(&con).and_then(|need| if need { update(&con) } else { Ok(()) });
        match result {
            Ok(()) => con.execute_batch("COMMIT")?,
            Err(e) => {
                let _ = con.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
    }
    con.execute_batch("PRAGMA foreign_keys = ON")?;
    Ok(con)
}

fn user_version(con: &Connection) -> Result<i64> {
    Ok(con.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// 版かハッシュが違うか。新しい版の DB はここで断る。
fn needs_update(con: &Connection) -> Result<bool> {
    let ver = user_version(con)?;
    if ver > SCHEMA_VERSION {
        return Err(Notice::new("db-version-new", &[("v", &ver.to_string())]).into());
    }
    if ver != SCHEMA_VERSION {
        return Ok(true);
    }
    let has_meta: bool = con
        .query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'meta'", [], |r| r.get::<_, i64>(0))?
        > 0;
    let stored: Option<String> = if has_meta {
        con.query_row("SELECT value FROM meta WHERE key = 'schema'", [], |r| r.get(0)).ok()
    } else {
        None
    };
    Ok(stored.as_deref() != Some(schema_hash().as_str()))
}

/// トランザクションの中で呼ぶ: 移行 → 定義 → ハッシュ → 版。
fn update(con: &Connection) -> Result<()> {
    migrate(con)?;
    con.execute_batch(&format!("DROP VIEW IF EXISTS v_runs;{}", schema()))?;
    con.execute_batch("CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT)")?;
    con.execute("INSERT OR REPLACE INTO meta VALUES ('schema', ?1)", [&schema_hash()])?;
    con.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))?;
    Ok(())
}

/// 版を順に上げる: v5 → v6(runs に source を足す。skipped_images は schema の CREATE TABLE IF NOT EXISTS で作られる)、
/// v6 → v7(rallies に country_en を足す)。v5 より古い DB は扱わない。列が既にあれば足さない。
/// v7 のまま足す列: runs.surface_condition / runs.time_of_day(0.2.0)。版を上げると 0.1.0 が DB を開けなくなるので、
/// 定義が変わったとき(ハッシュが違うとき)に、無ければ足す。0.1.0 で開いても、知らない列が増えているだけで動く。
fn migrate(con: &Connection) -> Result<()> {
    let ver = user_version(con)?;
    let has_runs: bool = con
        .query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'runs'", [], |r| r.get::<_, i64>(0))?
        > 0;
    if !has_runs {
        return Ok(());
    }
    if ver >= SCHEMA_VERSION {
        con.execute_batch("DROP VIEW IF EXISTS v_runs")?;
        add_v7_columns(con)?;
        return Ok(());
    }
    if ver < 5 {
        return Err(Notice::new("db-version-old", &[("v", &ver.to_string())]).into());
    }
    con.execute_batch("DROP VIEW IF EXISTS v_runs")?;
    if !has_column(con, "runs", "source")? {
        con.execute_batch("ALTER TABLE runs ADD COLUMN source TEXT NOT NULL DEFAULT 'ps5'")?;
    }
    if !has_column(con, "rallies", "country_en")? {
        con.execute_batch("ALTER TABLE rallies ADD COLUMN country_en TEXT")?;
    }
    add_v7_columns(con)
}

/// 版を上げずに足した列(migrate の説明)。
fn add_v7_columns(con: &Connection) -> Result<()> {
    for col in ["surface_condition", "time_of_day"] {
        if !has_column(con, "runs", col)? {
            con.execute_batch(&format!("ALTER TABLE runs ADD COLUMN {col} TEXT"))?;
        }
    }
    Ok(())
}

fn has_column(con: &Connection, table: &str, column: &str) -> Result<bool> {
    let n: i64 = con.query_row(
        "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2",
        [table, column],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}
