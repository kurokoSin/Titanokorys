use std::fs;
use titanokorys_core::{db, master};

fn write(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
    let p = dir.join(name);
    fs::write(&p, body).unwrap();
    p
}

fn files(dir: &std::path::Path) -> master::MasterFiles {
    master::MasterFiles {
        stages: write(dir, "stages.csv",
            "\u{feff}stage,stage_ja,ja_source,rally,country,country_en,length_km,surface,dlc,roadbook\n\
             Bergsøytjønn,ベルグソイチョン,推定,Rally Scandia,ノルウェー,Norway,10.5,Gravel,,x.html\n\
             Vellavere,ヴェッラヴェレ,推定,Rally Estonia,エストニア,Estonia,8.68,Gravel,,y.html\n"),
        cars: write(dir, "cars.csv",
            "class,car,content_pack\n\
             WRC2,Toyota GR Yaris Rally2,\n\
             Rally2,Toyota GR Yaris Rally2,\n\
             WRC,WRC Builder Vehicle,\n"),
        car_specs: write(dir, "car_specs.csv",
            "car,manufacturer,year,drivetrain,power_bhp,engine_cc,cylinders,weight_kg\n\
             Toyota GR Yaris Rally2,Toyota,2023,5-Speed Sequential | Turbocharged,286,1618,3,1230\n\
             WRC Builder Vehicle,,2024,,,,,\n"),
    }
}

#[test]
fn sync_fills_stages_cars_classes_and_specs() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    master::sync(&con, &files(dir.path())).unwrap();
    let (name, km, rally): (String, f64, String) = con
        .query_row("SELECT s.name, s.length_km, ra.name FROM stages s JOIN rallies ra ON ra.id = s.rally_id WHERE s.key = 'bergsoytjonn'",
                   [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap();
    assert_eq!((name.as_str(), km, rally.as_str()), ("Bergsøytjønn", 10.5, "Rally Scandia"));
    let classes: String = con
        .query_row("SELECT car_class FROM (SELECT (SELECT group_concat(name, ' / ') FROM (SELECT cl.name FROM car_classes cc JOIN classes cl ON cl.id = cc.class_id WHERE cc.car_id = c.id ORDER BY cl.sort_order)) AS car_class FROM cars c WHERE c.key = 'toyotagryarisrally2')",
                   [], |r| r.get(0))
        .unwrap();
    assert_eq!(classes, "WRC2 / Rally2");
    let (year, bhp): (i64, i64) = con
        .query_row("SELECT year, power_bhp FROM cars WHERE key = 'toyotagryarisrally2'", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!((year, bhp), (2023, 286));
    let builder_year: Option<i64> =
        con.query_row("SELECT year FROM cars WHERE key = 'wrcbuildervehicle'", [], |r| r.get(0)).unwrap();
    assert_eq!(builder_year, None);
}

#[test]
fn removed_stage_is_kept_only_if_driven() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    con.execute_batch(
        "INSERT INTO stages (id, key, name, in_master) VALUES (100, 'gone', 'Gone', 1), (101, 'driven', 'Driven', 1);
         INSERT INTO runs (run_key, taken_at, stage_id, time_ms) VALUES ('k', '2026-01-01 00:00:00', 101, 1000);",
    )
    .unwrap();
    master::sync(&con, &files(dir.path())).unwrap();
    let gone: i64 = con.query_row("SELECT COUNT(*) FROM stages WHERE key = 'gone'", [], |r| r.get(0)).unwrap();
    let driven: i64 = con.query_row("SELECT in_master FROM stages WHERE key = 'driven'", [], |r| r.get(0)).unwrap();
    assert_eq!((gone, driven), (0, 0));
}

#[test]
fn specs_csv_does_not_overwrite_existing_values() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    con.execute_batch(
        "INSERT INTO cars (key, name, power_bhp, year, in_master) VALUES ('toyotagryarisrally2', 'Toyota GR Yaris Rally2', 300, NULL, 1);",
    )
    .unwrap();
    master::sync(&con, &files(dir.path())).unwrap();
    let (bhp, year, cc): (i64, i64, i64) = con
        .query_row("SELECT power_bhp, year, engine_cc FROM cars WHERE key = 'toyotagryarisrally2'", [],
                   |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap();
    // 既存の 300 は残り、NULL だった列は埋まる
    assert_eq!((bhp, year, cc), (300, 2023, 1618));
}

#[test]
fn empty_csv_cell_leaves_value_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    con.execute_batch(
        "INSERT INTO cars (key, name, weight_kg, in_master) VALUES ('toyotagryarisrally2', 'Toyota GR Yaris Rally2', 1300, 1);",
    )
    .unwrap();
    let mut f = files(dir.path());
    f.car_specs = write(dir.path(), "specs2.csv",
        "car,manufacturer,year,drivetrain,power_bhp,engine_cc,cylinders,weight_kg\n\
         Toyota GR Yaris Rally2,Toyota,,,,,,\n");
    master::sync(&con, &f).unwrap();
    let (w, year): (i64, Option<i64>) = con
        .query_row("SELECT weight_kg, year FROM cars WHERE key = 'toyotagryarisrally2'", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!((w, year), (1300, None));
}

#[test]
fn short_csv_row_does_not_abort_sync() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    let mut f = files(dir.path());
    f.stages = write(dir.path(), "stages_short.csv",
        "stage,stage_ja,ja_source,rally,country,country_en,length_km,surface,dlc,roadbook\n\
         Broken,x\n\
         Vellavere,ヴェッラヴェレ,推定,Rally Estonia,エストニア,Estonia,8.68,Gravel,,y.html\n");
    master::sync(&con, &f).unwrap();
    let n: i64 = con.query_row("SELECT COUNT(*) FROM stages WHERE key = 'vellavere'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
}

#[test]
fn removed_car_is_kept_only_if_driven() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    con.execute_batch(
        "INSERT INTO stages (id, key, name, in_master) VALUES (100, 's', 'S', 1);
         INSERT INTO cars (id, key, name, in_master) VALUES (200, 'gone', 'Gone', 1), (201, 'driven', 'Driven', 1);
         INSERT INTO runs (run_key, taken_at, stage_id, car_id, time_ms) VALUES ('k', '2026-01-01 00:00:00', 100, 201, 1000);",
    )
    .unwrap();
    master::sync(&con, &files(dir.path())).unwrap();
    let gone: i64 = con.query_row("SELECT COUNT(*) FROM cars WHERE key = 'gone'", [], |r| r.get(0)).unwrap();
    let driven: i64 = con.query_row("SELECT in_master FROM cars WHERE key = 'driven'", [], |r| r.get(0)).unwrap();
    assert_eq!((gone, driven), (0, 0));
}

#[test]
fn sync_twice_gives_same_counts() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    let counts = |con: &rusqlite::Connection| -> Vec<i64> {
        ["stages", "rallies", "cars", "classes", "car_classes"]
            .iter()
            .map(|t| con.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0)).unwrap())
            .collect()
    };
    let f = files(dir.path());
    master::sync(&con, &f).unwrap();
    let first = counts(&con);
    master::sync(&con, &f).unwrap();
    assert_eq!(first, counts(&con));
}

#[test]
fn repo_master_files_load() {
    // リポジトリの実物の CSV がそのまま読めること(264 コース・car_specs.csv の全車)
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let f = master::MasterFiles {
        stages: root.join("stages.csv"),
        cars: root.join("cars.csv"),
        car_specs: root.join("car_specs.csv"),
    };
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    master::sync(&con, &f).unwrap();
    let stages: i64 = con.query_row("SELECT COUNT(*) FROM stages", [], |r| r.get(0)).unwrap();
    let with_specs: i64 = con.query_row("SELECT COUNT(*) FROM cars WHERE year IS NOT NULL", [], |r| r.get(0)).unwrap();
    let expected = fs::read_to_string(&f.car_specs)
        .unwrap()
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .filter(|l| !l.split(',').next().unwrap_or("").ends_with("Builder Vehicle"))
        .count() as i64;
    assert_eq!(stages, 264);
    assert_eq!(with_specs, expected);
}

/// stages.csv の elevation_m 列(0.2.0 から)。あれば入れ、空欄や列の無い CSV(0.1.0 の形)では今の値を残す。
#[test]
fn elevation_column_fills_and_old_csv_keeps_values() {
    let dir = tempfile::tempdir().unwrap();
    let con = db::connect(&dir.path().join("m.db")).unwrap();
    let mut f = files(dir.path());
    // 0.1.0 の形(列なし)。スクショから読んだ標高差は残る
    master::sync(&con, &f).unwrap();
    con.execute("UPDATE stages SET elevation_m = 111 WHERE key IN ('bergsoytjonn', 'vellavere')", []).unwrap();
    master::sync(&con, &f).unwrap();
    let elev = |key: &str| -> Option<f64> {
        con.query_row("SELECT elevation_m FROM stages WHERE key = ?1", [key], |r| r.get(0)).unwrap()
    };
    assert_eq!((elev("bergsoytjonn"), elev("vellavere")), (Some(111.0), Some(111.0)));
    // 列あり。値のあるコースは CSV の値、空欄のコースは今の値のまま
    f.stages = write(dir.path(), "stages.csv",
        "\u{feff}stage,stage_ja,ja_source,rally,country,country_en,length_km,surface,elevation_m,dlc,roadbook\n\
         Bergsøytjønn,ベルグソイチョン,推定,Rally Scandia,ノルウェー,Norway,10.5,100% Snow,688,,x.html\n\
         Vellavere,ヴェッラヴェレ,推定,Rally Estonia,エストニア,Estonia,8.68,Gravel,,,y.html\n");
    master::sync(&con, &f).unwrap();
    assert_eq!((elev("bergsoytjonn"), elev("vellavere")), (Some(688.0), Some(111.0)));
    let dlc: Option<String> = con.query_row("SELECT dlc FROM stages WHERE key = 'bergsoytjonn'", [], |r| r.get(0)).unwrap();
    assert_eq!(dlc, None, "列が増えても、ほかの列は名前で読む");
}
