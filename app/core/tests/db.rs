use rusqlite::Connection;
use titanokorys_core::db;

fn make_v5(path: &std::path::Path) {
    let con = Connection::open(path).unwrap();
    con.execute_batch(include_str!("fixtures/schema_v5.sql")).unwrap();
    con.execute_batch(
        "PRAGMA user_version = 5;
         INSERT INTO rallies (id, name, country) VALUES (1, 'Rally Estonia', 'エストニア');
         INSERT INTO stages (id, key, name, rally_id, length_km, in_master) VALUES (1, 'vellavere', 'Vellavere', 1, 8.68, 1);
         INSERT INTO runs (id, run_key, taken_at, stage_id, time_ms, penalty_ms, memo)
           VALUES (1, '2026-12-15 01:52:00|vellavere', '2026-12-15 01:52:00', 1, 228702, 0, 'メモ');
         INSERT INTO splits VALUES (1, 1, 100000), (1, 2, 128702);
         INSERT INTO shots VALUES (1, 'EA SPORTS™ WRC_20261215015200.png');",
    )
    .unwrap();
}

#[test]
fn new_db_is_v7() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("new.db")).unwrap();
    let ver: i64 = con.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(ver, db::SCHEMA_VERSION);
    assert_eq!(db::SCHEMA_VERSION, 7);
    con.execute("INSERT INTO skipped_images VALUES ('a.png', 10, 20)", []).unwrap();
    con.execute("INSERT INTO rallies (name, country, country_en) VALUES ('R', '日本', 'Japan')", []).unwrap();
}

/// v6 の DB(v5 に runs.source を足したもの。rallies に country_en は無い)を作る。
fn make_v6(path: &std::path::Path) {
    make_v5(path);
    let con = Connection::open(path).unwrap();
    con.execute_batch("ALTER TABLE runs ADD COLUMN source TEXT NOT NULL DEFAULT 'ps5'; PRAGMA user_version = 6;").unwrap();
}

#[test]
fn v6_is_migrated_to_v7_and_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v6.db");
    make_v6(&path);
    let con = db::connect(&path).unwrap();
    let ver: i64 = con.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(ver, 7);
    // 既存の行はそのまま。国の英語の名前は、まだ無い(NULL)
    let (country, country_en): (String, Option<String>) = con
        .query_row("SELECT country, country_en FROM rallies WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!((country.as_str(), country_en), ("エストニア", None));
    let (time, memo): (String, String) =
        con.query_row("SELECT time, memo FROM v_runs WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((time.as_str(), memo.as_str()), ("03:48.702", "メモ"));
    // 同期のあとは英語の国名が v_runs に出る
    let master_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    titanokorys_core::master::sync(&con, &titanokorys_core::master::MasterFiles::in_dir(&master_dir)).unwrap();
    let en: Option<String> = con
        .query_row("SELECT country_en FROM v_runs WHERE id = 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(en.as_deref(), Some("Estonia"));
}

#[test]
fn v7_connect_again_keeps_country_en() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("again.db");
    make_v6(&path);
    drop(db::connect(&path).unwrap());
    let con = db::connect(&path).unwrap();
    con.execute("UPDATE rallies SET country_en = 'Estonia' WHERE id = 1", []).unwrap();
    drop(con);
    let con = db::connect(&path).unwrap();
    let en: String = con.query_row("SELECT country_en FROM rallies WHERE id = 1", [], |r| r.get(0)).unwrap();
    assert_eq!(en, "Estonia");
}

#[test]
fn v5_is_migrated_and_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.db");
    make_v5(&path);
    let con = db::connect(&path).unwrap();
    let ver: i64 = con.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(ver, 7);
    let (time, source, memo, splits): (String, String, String, String) = con
        .query_row("SELECT time, source, memo, split1 || ' ' || split2 FROM v_runs WHERE id = 1", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .unwrap();
    assert_eq!(time, "03:48.702");
    assert_eq!(source, "ps5");
    assert_eq!(memo, "メモ");
    assert_eq!(splits, "01:40.000 02:08.702");
    let shots: i64 = con.query_row("SELECT COUNT(*) FROM shots", [], |r| r.get(0)).unwrap();
    assert_eq!(shots, 1);
}

fn schema_version(con: &Connection) -> i64 {
    con.query_row("PRAGMA schema_version", [], |r| r.get(0)).unwrap()
}

#[test]
fn second_connect_does_not_rewrite_schema() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.db");
    let first = schema_version(&db::connect(&path).unwrap());
    let con = db::connect(&path).unwrap();
    // 2 回目は定義を流さない: DDL が走れば schema_version が増える
    assert_eq!(schema_version(&con), first);
}

#[test]
fn corrupted_schema_hash_triggers_rewrite() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("h.db");
    let con = db::connect(&path).unwrap();
    let real: String = con.query_row("SELECT value FROM meta WHERE key = 'schema'", [], |r| r.get(0)).unwrap();
    con.execute("UPDATE meta SET value = 'x' WHERE key = 'schema'", []).unwrap();
    let before = schema_version(&con);
    drop(con);
    let con = db::connect(&path).unwrap();
    assert_ne!(schema_version(&con), before);
    let stored: String = con.query_row("SELECT value FROM meta WHERE key = 'schema'", [], |r| r.get(0)).unwrap();
    assert_eq!(stored, real);
}

#[test]
fn v5_with_source_column_already_added_is_resumed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("half.db");
    make_v5(&path);
    let con = Connection::open(&path).unwrap();
    con.execute_batch("ALTER TABLE runs ADD COLUMN source TEXT NOT NULL DEFAULT 'ps5'").unwrap();
    drop(con);
    let con = db::connect(&path).unwrap();
    let ver: i64 = con.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(ver, 7);
    let (time, source, memo): (String, String, String) = con
        .query_row("SELECT time, source, memo FROM v_runs WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap();
    assert_eq!((time.as_str(), source.as_str(), memo.as_str()), ("03:48.702", "ps5", "メモ"));
}

#[test]
fn newer_than_v7_is_refused_and_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v8.db");
    let con = Connection::open(&path).unwrap();
    con.execute_batch("CREATE TABLE runs (id INTEGER PRIMARY KEY); PRAGMA user_version = 8;").unwrap();
    drop(con);
    let err = db::connect(&path).unwrap_err().to_string();
    assert!(err.contains("v8"), "{err}");
    let con = Connection::open(&path).unwrap();
    let ver: i64 = con.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(ver, 8);
}

#[test]
fn older_than_v5_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v4.db");
    let con = Connection::open(&path).unwrap();
    con.execute_batch("CREATE TABLE runs (id INTEGER PRIMARY KEY); PRAGMA user_version = 4;").unwrap();
    drop(con);
    let err = db::connect(&path).unwrap_err().to_string();
    assert!(err.contains("v4"), "{err}");
}

#[test]
fn retired_runs_have_no_time_sec_and_dnf_shows() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("r.db")).unwrap();
    con.execute_batch(
        "INSERT INTO stages (id, key, name) VALUES (1, 'pisia', 'Pisia');
         INSERT INTO runs (id, run_key, taken_at, stage_id, time_ms, penalty_ms, retired)
           VALUES (1, 'a', '2026-12-14 22:00:00', 1, 960000, 960000, 1),
                  (2, 'b', '2026-12-14 22:10:00', 1, NULL, NULL, 1);",
    )
    .unwrap();
    let a: (String, Option<f64>) =
        con.query_row("SELECT time, time_sec FROM v_runs WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(a, ("16:00.000".to_string(), None));
    let b: String = con.query_row("SELECT time FROM v_runs WHERE id = 2", [], |r| r.get(0)).unwrap();
    assert_eq!(b, "DNF");
}

/// 作者の実物の DB(private/wrc.db)のコピーを v6 にして、走行数と合計が変わらないことを確かめる。無ければ飛ばす。
#[test]
fn real_db_copy_migrates() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../private/wrc.db");
    if !src.exists() {
        eprintln!("private/wrc.db が無いので飛ばします");
        return;
    }
    let before = Connection::open(&src).unwrap();
    let count = |c: &Connection| -> (i64, i64) {
        c.query_row("SELECT COUNT(*), IFNULL(SUM(time_ms), 0) FROM runs", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
    };
    let expected = count(&before);
    drop(before);
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("wrc.db");
    std::fs::copy(&src, &copy).unwrap();
    let con = db::connect(&copy).unwrap();
    assert_eq!(count(&con), expected);
    let ps5: i64 = con.query_row("SELECT COUNT(*) FROM v_runs WHERE source = 'ps5'", [], |r| r.get(0)).unwrap();
    assert_eq!(ps5, expected.0);
}

#[test]
fn connections_are_wal_with_a_busy_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("wrc.db")).unwrap();
    let mode: String = con.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
    assert_eq!(mode, "wal");
    let timeout: i64 = con.query_row("PRAGMA busy_timeout", [], |r| r.get(0)).unwrap();
    assert_eq!(timeout, 5000);
}

#[test]
fn a_second_connection_can_write_while_the_first_holds_a_read() {
    // 取り込み(別の接続)が書いている間も、画面の接続は読めるし、画面が読んでいても取り込みは書ける(WAL)
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wrc.db");
    let reader = db::connect(&path).unwrap();
    reader.execute_batch("BEGIN").unwrap();
    let before: i64 = reader.query_row("SELECT COUNT(*) FROM meta", [], |r| r.get(0)).unwrap();

    let writer = db::connect(&path).unwrap();
    writer.execute("INSERT INTO meta (key, value) VALUES ('probe', 'written')", []).unwrap();

    // 読んでいる接続は、読み始めた時点の中身のまま(スナップショット)
    let during: i64 = reader.query_row("SELECT COUNT(*) FROM meta", [], |r| r.get(0)).unwrap();
    assert_eq!(during, before);
    reader.execute_batch("COMMIT").unwrap();
    let after: i64 = reader.query_row("SELECT COUNT(*) FROM meta WHERE key = 'probe'", [], |r| r.get(0)).unwrap();
    assert_eq!(after, 1);
}

/// 0.1.0 の DB(v7。runs に surface_condition / time_of_day が無い)を開くと、版は 7 のまま列が足され、
/// 走行は残り、v_runs から読める。0.1.0 が定義を流し直した DB(ハッシュが違う)も同じ。
#[test]
fn v7_db_of_0_1_0_gets_the_new_columns_without_a_version_bump() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v010.db");
    make_v6(&path);
    drop(db::connect(&path).unwrap());
    // 0.1.0 で作った形にする: 新しい列を落とし、定義のハッシュを 0.1.0 のもの(ここでは別の値)にする
    let con = Connection::open(&path).unwrap();
    con.execute_batch(
        "DROP VIEW v_runs;
         ALTER TABLE runs DROP COLUMN surface_condition;
         ALTER TABLE runs DROP COLUMN time_of_day;
         UPDATE meta SET value = 'schema of 0.1.0' WHERE key = 'schema';",
    )
    .unwrap();
    drop(con);

    let con = db::connect(&path).unwrap();
    let ver: i64 = con.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(ver, 7);
    con.execute("UPDATE runs SET surface_condition = 'Wet', time_of_day = 'Night' WHERE id = 1", []).unwrap();
    let (memo, cond, tod): (String, String, String) = con
        .query_row("SELECT memo, surface_condition, time_of_day FROM v_runs WHERE id = 1", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .unwrap();
    assert_eq!((memo.as_str(), cond.as_str(), tod.as_str()), ("メモ", "Wet", "Night"));
}
