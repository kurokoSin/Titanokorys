CREATE TABLE pending_memos (run_key TEXT PRIMARY KEY, memo TEXT);
CREATE TABLE rallies (
    id      INTEGER PRIMARY KEY,
    name    TEXT NOT NULL UNIQUE,
    country TEXT
);
CREATE TABLE stages (
    id             INTEGER PRIMARY KEY,
    key            TEXT NOT NULL UNIQUE,          -- norm_key(name)。OCR の表記ゆれをここで吸収する
    name           TEXT NOT NULL,
    name_ja        TEXT,
    name_ja_source TEXT,                          -- 推定 / 手入力
    rally_id       INTEGER REFERENCES rallies(id),
    length_km      REAL,                          -- コース一覧の公式値
    surface        TEXT,                          -- コース一覧の路面
    surface_detail TEXT,                          -- サービスエリア画面の路面(Medium Gravel など詳しい)
    elevation_m    REAL,                          -- サービスエリア画面の標高差
    dlc            TEXT,
    in_master      INTEGER NOT NULL DEFAULT 0     -- stages.csv にあるか
);
CREATE TABLE classes (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE,
    sort_order INTEGER NOT NULL DEFAULT 999
);
CREATE TABLE cars (
    id           INTEGER PRIMARY KEY,
    key          TEXT NOT NULL UNIQUE,            -- norm_key(name)
    name         TEXT NOT NULL,
    manufacturer TEXT,
    year         INTEGER,
    drivetrain   TEXT,                            -- '5-Speed H-Pattern | Turbocharged' など
    power_bhp    INTEGER,
    engine_cc    INTEGER,
    cylinders    INTEGER,
    weight_kg    INTEGER,
    content_pack TEXT,
    in_master    INTEGER NOT NULL DEFAULT 0       -- cars.csv にあるか
);
CREATE TABLE car_classes (
    car_id   INTEGER NOT NULL REFERENCES cars(id) ON DELETE CASCADE,
    class_id INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    PRIMARY KEY (car_id, class_id)
);
CREATE TABLE splits (
    run_id  INTEGER NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    n       INTEGER NOT NULL,
    time_ms INTEGER NOT NULL,
    PRIMARY KEY (run_id, n)
);
CREATE TABLE shots (
    run_id   INTEGER NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    filename TEXT NOT NULL,
    PRIMARY KEY (run_id, filename)
);
CREATE TABLE pacenotes (
    stage_id INTEGER NOT NULL REFERENCES stages(id) ON DELETE CASCADE,
    seq      INTEGER NOT NULL,                     -- 1 から順に
    km       REAL NOT NULL,                        -- スタートからの距離
    note     TEXT NOT NULL,                        -- 'jct Rhp 90' など。記号の読み方は Course/roadbook/README.md
    PRIMARY KEY (stage_id, seq)
);
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);
CREATE TABLE IF NOT EXISTS "runs" (
    id                  INTEGER PRIMARY KEY,
    run_key             TEXT NOT NULL UNIQUE,
    taken_at            TEXT NOT NULL,            -- 最初のスクショの撮影時刻
    mode                TEXT,
    stage_id            INTEGER NOT NULL REFERENCES stages(id),
    car_id              INTEGER REFERENCES cars(id),
    driver              TEXT,
    weather             TEXT,
    pos                 INTEGER,
    time_ms             INTEGER,                  -- NULL = タイムが無い(DNF)
    penalty_ms          INTEGER,
    diff_ms             INTEGER,
    mark                TEXT,                     -- PB / SB
    theoretical_best_ms INTEGER,
    check_status        TEXT,                     -- スプリット合計とタイムの一致
    retired             INTEGER NOT NULL DEFAULT 0,  -- 1 = リタイア(DNF、またはペナルティ = タイム)。合計・ベスト・グラフから外す
    tcs                 INTEGER,                  -- アシスト: 1=ON 0=OFF NULL=不明(スクショからは未対応)
    abs                 INTEGER,
    origin              TEXT NOT NULL DEFAULT 'screenshot',  -- screenshot / csv(過去の手入力記録)
    memo                TEXT NOT NULL DEFAULT '',
    stale               INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX runs_stage_car ON runs(stage_id, car_id);
CREATE VIEW v_runs AS
SELECT
    r.id, r.run_key, r.taken_at, r.mode,
    ra.name AS rally, ra.country,
    s.name AS stage, s.name_ja AS stage_ja, r.weather,
    COALESCE(s.surface_detail, s.surface) AS surface,
    s.length_km AS distance_km, s.elevation_m,
    c.manufacturer, c.name AS car,
    (SELECT group_concat(name, ' / ') FROM (
        SELECT cl.name FROM car_classes cc JOIN classes cl ON cl.id = cc.class_id
        WHERE cc.car_id = c.id ORDER BY cl.sort_order)) AS car_class,
    c.year, c.drivetrain, c.power_bhp, c.weight_kg,
    r.pos,
    CASE WHEN r.time_ms IS NULL THEN 'DNF' ELSE (CASE WHEN r.time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(r.time_ms) / 60000, abs(r.time_ms) / 1000 % 60, abs(r.time_ms) % 1000) END) END AS time,
    CASE WHEN r.retired THEN NULL ELSE r.time_ms / 1000.0 END AS time_sec,   -- リタイアは合計・ベストに入れない
    r.retired,
    (CASE WHEN r.penalty_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(r.penalty_ms) / 60000, abs(r.penalty_ms) / 1000 % 60, abs(r.penalty_ms) % 1000) END) AS penalty,
    (CASE WHEN r.diff_ms IS NULL THEN NULL ELSE (CASE WHEN r.diff_ms < 0 THEN '-' ELSE '+' END || printf('%02d:%02d.%03d', abs(r.diff_ms) / 60000, abs(r.diff_ms) / 1000 % 60, abs(r.diff_ms) % 1000)) END) AS diff, r.mark,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 1) AS split1, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 2) AS split2, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 3) AS split3, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 4) AS split4, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 5) AS split5, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 6) AS split6, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 7) AS split7, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 8) AS split8, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 9) AS split9, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 10) AS split10, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 11) AS split11, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 12) AS split12, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 13) AS split13, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 14) AS split14, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 15) AS split15, (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 16) AS split16,
    (CASE WHEN r.theoretical_best_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(r.theoretical_best_ms) / 60000, abs(r.theoretical_best_ms) / 1000 % 60, abs(r.theoretical_best_ms) % 1000) END) AS theoretical_best,
    r.check_status AS "check", r.driver,
    (SELECT group_concat(filename, ' ') FROM (SELECT filename FROM shots WHERE run_id = r.id ORDER BY filename)) AS source,
    r.tcs, r.abs, r.origin,
    r.memo, r.stale,
    r.stage_id, r.car_id
FROM runs r
JOIN stages s ON s.id = r.stage_id
LEFT JOIN rallies ra ON ra.id = s.rally_id
LEFT JOIN cars c ON c.id = r.car_id
/* v_runs(id,run_key,taken_at,mode,rally,country,stage,stage_ja,weather,surface,distance_km,elevation_m,manufacturer,car,car_class,year,drivetrain,power_bhp,weight_kg,pos,time,time_sec,retired,penalty,diff,mark,split1,split2,split3,split4,split5,split6,split7,split8,split9,split10,split11,split12,split13,split14,split15,split16,theoretical_best,"check",driver,source,tcs,abs,origin,memo,stale,stage_id,car_id) */;
