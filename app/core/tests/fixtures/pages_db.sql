-- 画面の答え合わせ用のテスト DB(作り物の値だけ)。作り直し: cargo test -p titanokorys_core --test pages_fixture -- --ignored
BEGIN TRANSACTION;
CREATE TABLE rallies (
    id      INTEGER PRIMARY KEY,
    name    TEXT NOT NULL UNIQUE,
    country TEXT
);
CREATE TABLE stages (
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
CREATE TABLE classes (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE,
    sort_order INTEGER NOT NULL DEFAULT 999
);
CREATE TABLE cars (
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
CREATE TABLE car_classes (
    car_id   INTEGER NOT NULL REFERENCES cars(id) ON DELETE CASCADE,
    class_id INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    PRIMARY KEY (car_id, class_id)
);
CREATE TABLE runs (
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
    source              TEXT NOT NULL DEFAULT 'ps5'
);
CREATE TABLE pacenotes (
    stage_id INTEGER NOT NULL REFERENCES stages(id) ON DELETE CASCADE,
    seq      INTEGER NOT NULL,
    km       REAL NOT NULL,
    note     TEXT NOT NULL,
    PRIMARY KEY (stage_id, seq)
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
CREATE TABLE skipped_images (
    path  TEXT NOT NULL,
    size  INTEGER NOT NULL,
    mtime INTEGER NOT NULL,
    PRIMARY KEY (path, size, mtime)
);
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);
INSERT INTO "rallies" VALUES(1, 'Agon by AOC Rally Pacifico', 'インドネシア');
INSERT INTO "rallies" VALUES(2, 'Bio Bío Rally Chile', 'チリ');
INSERT INTO "rallies" VALUES(3, 'Central Europe Rally', 'チェコ/オーストリア/ドイツ');
INSERT INTO "rallies" VALUES(4, 'Croatia Rally', 'クロアチア');
INSERT INTO "rallies" VALUES(5, 'EKO Acropolis Rally Greece', 'ギリシャ');
INSERT INTO "rallies" VALUES(6, 'Fanatec Rally Oceania', 'ニュージーランド');
INSERT INTO "rallies" VALUES(7, 'Forum8 Rally Japan', '日本');
INSERT INTO "rallies" VALUES(8, 'Guanajuato Rally México', 'メキシコ');
INSERT INTO "rallies" VALUES(9, 'Orlen 80th Rally Poland', 'ポーランド');
INSERT INTO "rallies" VALUES(10, 'Rally Estonia', 'エストニア');
INSERT INTO "rallies" VALUES(11, 'Rally Iberia', 'スペイン');
INSERT INTO "rallies" VALUES(12, 'Rally Italia Sardegna', 'イタリア');
INSERT INTO "rallies" VALUES(13, 'Rally Mediterraneo', 'フランス(コルシカ)');
INSERT INTO "rallies" VALUES(14, 'Rally Scandia', 'ノルウェー');
INSERT INTO "rallies" VALUES(15, 'Rally Sweden', 'スウェーデン');
INSERT INTO "rallies" VALUES(16, 'Rallye Monte Carlo', 'モナコ/フランス');
INSERT INTO "rallies" VALUES(17, 'Safari Rally Kenya', 'ケニア');
INSERT INTO "rallies" VALUES(18, 'Secto Rally Finland', 'フィンランド');
INSERT INTO "rallies" VALUES(19, 'Tet Rally Latvia', 'ラトビア');
INSERT INTO "rallies" VALUES(20, 'Vodafone Rally de Portugal', 'ポルトガル');
INSERT INTO "stages" VALUES(1, 'talao', 'Talao', 'タラオ', '推定', 1, 31.44, '99% Gravel / 1% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(2, 'talanghilirair', 'Talanghilirair', 'タランヒリライル', '推定', 1, 32.4, '99% Gravel / 1% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(3, 'sungaikunit', 'Sungai Kunit', 'スンガイ・クニット', '推定', 1, 14.58, '99% Gravel / 1% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(4, 'sangirbalaijanggo', 'Sangir Balai Janggo', 'サンギル・バライ・ジャンゴ', '推定', 1, 15.53, '99% Gravel / 1% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(5, 'southsolok', 'South Solok', 'サウス・ソロック', '推定', 1, 16.87, '99% Gravel / 1% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(6, 'kebunrayasolok', 'Kebun Raya Solok', 'クブン・ラヤ・ソロック', '推定', 1, 8.7, '98% Gravel / 2% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(7, 'batukangkung', 'Batukangkung', 'バトゥカンクン', '推定', 1, 8.76, '98% Gravel / 2% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(8, 'abai', 'Abai', 'アバイ', '推定', 1, 5.37, '98% Gravel / 2% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(9, 'moearaikoer', 'Moearaikoer', 'ムアラ・イクル', '推定', 1, 6.34, '99% Gravel / 1% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(10, 'bidaralam', 'Bidaralam', 'ビダラム', '推定', 1, 7.73, '99% Gravel / 1% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(11, 'loeboekmalaka', 'Loeboekmalaka', 'ルブック・マラカ', '推定', 1, 7.73, '99% Gravel / 1% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(12, 'gunungtujuh', 'Gunung Tujuh', 'グヌン・トゥジュ', '推定', 1, 9.14, '99% Gravel / 1% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(13, 'biobio', 'Bio Bío', 'ビオビオ', '推定', 2, 34.72, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(14, 'pulperia', 'Pulperia', 'プルペリア', '推定', 2, 34.79, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(15, 'riolia', 'Río Lía', 'リオ・リア', '推定', 2, 17.97, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(16, 'marialascruces', 'María Las Cruces', 'マリア・ラス・クルセス', '推定', 2, 16.73, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(17, 'laspataguas', 'Las Pataguas', 'ラス・パタグアス', '推定', 2, 16.87, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(18, 'rere', 'Rere', 'レレ', '推定', 2, 10.79, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(19, 'elponen', 'El Poñen', 'エル・ポニェン', '推定', 2, 10.08, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(20, 'laja', 'Laja', 'ラハ', '推定', 2, 7.87, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(21, 'yumbel', 'Yumbel', 'ユンベル', '推定', 2, 7.75, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(22, 'rioclaro', 'Río Claro', 'リオ・クラロ', '推定', 2, 8.21, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(23, 'hualqui', 'Hualqui', 'ウアルキ', '推定', 2, 8.09, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(24, 'chivilingo', 'Chivilingo', 'チビリンゴ', '推定', 2, 8.53, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(25, 'rouske', 'Rouské', 'ロウスケー', '推定', 3, 32.36, '100% Asphalt', '100% Asphalt', 315.0, NULL, 1);
INSERT INTO "stages" VALUES(26, 'lukovecek', 'Lukoveček', 'ルコヴェチェク', '推定', 3, 32.34, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(27, 'raztoka', 'Raztoka', 'ラストカ', '推定', 3, 15.4, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(28, 'zabarna', 'Žabárna', 'ジャバールナ', '推定', 3, 15.42, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(29, 'provodovice', 'Provodovice', 'プロヴォドヴィツェ', '推定', 3, 16.99, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(30, 'chvalcov', 'Chvalčov', 'フヴァルチョフ', '推定', 3, 16.94, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(31, 'vitova', 'Vítová', 'ヴィートヴァー', '推定', 3, 8.77, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(32, 'brusne', 'Brusné', 'ブルスネー', '推定', 3, 8.77, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(33, 'libosvary', 'Libosváry', 'リボスヴァーリ', '推定', 3, 14.73, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(34, 'rusava', 'Rusava', 'ルサヴァ', '推定', 3, 14.64, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(35, 'osicko', 'Osíčko', 'オシーチコ', '推定', 3, 8.94, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(36, 'prikazy', 'Příkazy', 'プシーカジ', '推定', 3, 8.65, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(37, 'bliznec', 'Bliznec', 'ブリズネツ', '推定', 4, 25.56, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(38, 'trakoscan', 'Trakošćan', 'トラコシチャン', '推定', 4, 25.56, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(39, 'vrbno', 'Vrbno', 'ヴルブノ', '推定', 4, 12.7, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(40, 'zagorskasela', 'Zagorska Sela', 'ザゴルスカ・セラ', '推定', 4, 12.7, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(41, 'kumrovec', 'Kumrovec', 'クムロヴェツ', '推定', 4, 12.94, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(42, 'grdanjci', 'Grdanjci', 'グルダニツィ', '推定', 4, 12.86, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(43, 'stojdraga', 'Stojdraga', 'ストイドラガ', '推定', 4, 10.24, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(44, 'malilipovec', 'Mali Lipovec', 'マリ・リポヴェツ', '推定', 4, 10.24, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(45, 'hartje', 'Hartje', 'ハルチェ', '推定', 4, 7.79, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(46, 'kostanjevac', 'Kostanjevac', 'コスタニェヴァツ', '推定', 4, 8.7, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(47, 'krasic', 'Krašić', 'クラシッチ', '推定', 4, 8.77, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(48, 'petrusvrh', 'Petruš Vrh', 'ペトルシュ・ヴルフ', '推定', 4, 8.77, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(49, 'harvati', 'Harvati', 'ハルヴァティ', '推定', 5, 14.1, '54% Gravel Light Dry / 37% Gravel Heavy Dry / 9% Dirt', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(50, 'pisia', 'Pisia', 'ピシア', '推定', 5, 14.2, '54% Gravel Light Dry / 37% Gravel Heavy Dry / 9% Dirt', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(51, 'drosopigiaghiatriada', 'Drosopigi - Aghia Triada', 'ドロソピギ - アギア・トリアダ', '推定', 5, 8.8, '61% Gravel Light Dry / 27% Gravel Heavy Dry / 12% Dirt', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(52, 'perachora', 'Perachora', 'ペラホラ', '推定', 5, 8.8, '63% Gravel Light Dry / 25% Gravel Heavy Dry / 12% Dirt', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(53, 'irinischinos', 'Irini - Schinos', 'イリニ - スヒノス', '推定', 5, 8.3, '34% Gravel Light Dry / 62% Gravel Heavy Dry / 4% Dirt', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(54, 'posidonia', 'Posidonia', 'ポシドニア', '推定', 5, 8.2, '34% Gravel Light Dry / 62% Gravel Heavy Dry / 4% Dirt', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(55, 'gravia', 'Gravia', 'グラヴィア', '推定', 5, 24.64, '80% Dirt / 20% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(56, 'prosilio', 'Prosilio', 'プロシリオ', '推定', 5, 24.64, '80% Dirt / 20% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(57, 'mariolata', 'Mariolata', 'マリオラタ', '推定', 5, 13.51, '64% Dirt / 36% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(58, 'karoutes', 'Karoutes', 'カルテス', '推定', 5, 13.51, '64% Dirt / 36% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(59, 'viniani', 'Viniani', 'ヴィニアニ', '推定', 5, 11.12, '100% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(60, 'delphi', 'Delphi', 'デルフィ', '推定', 5, 11.12, '100% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(61, 'eptalofos', 'Eptalofos', 'エプタロフォス', '推定', 5, 10.39, '80% Dirt / 20% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(62, 'lilea', 'Lilea', 'リレア', '推定', 5, 10.39, '80% Dirt / 20% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(63, 'parnassos', 'Parnassós', 'パルナッソス', '推定', 5, 5.57, '46% Dirt / 54% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(64, 'bauxites', 'Bauxites', 'ボクシテス', '推定', 5, 5.57, '46% Dirt / 54% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(65, 'drosochori', 'Drosochori', 'ドロソホリ', '推定', 5, 8.68, '100% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(66, 'amfissa', 'Amfissa', 'アンフィサ', '推定', 5, 8.68, '100% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(67, 'oakleigh', 'Oakleigh', 'オークリー', '推定', 6, 10.98, '98% Gravel / 2% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(68, 'doctorshill', 'Doctors Hill', 'ドクターズ・ヒル', '推定', 6, 10.98, '98% Gravel / 2% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(69, 'mangapai', 'Mangapai', 'マンガパイ', '推定', 6, 6.6, '97% Gravel / 3% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(70, 'brynderwyn', 'Brynderwyn', 'ブリンダーウィン', '推定', 6, 6.6, '97% Gravel / 3% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(71, 'taipuha', 'Taipuha', 'タイプハ', '推定', 6, 4.37, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(72, 'mareretu', 'Mareretu', 'マレレトゥ', '推定', 6, 4.37, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(73, 'waiwera', 'Waiwera', 'ワイウェラ', '推定', 6, 18.03, '97% Gravel / 2% Asphalt / 1% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(74, 'tahekeroa', 'Tahekeroa', 'タヘケロア', '推定', 6, 18.02, '97% Gravel / 2% Asphalt / 1% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(75, 'noakeshill', 'Noakes Hill', 'ノークス・ヒル', '推定', 6, 9.51, '98% Gravel / 2% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(76, 'orewa', 'Orewa', 'オレワ', '推定', 6, 9.23, '98% Gravel / 2% Asphalt', '98% Medium Gravel / 2% Asphalt', 102.0, NULL, 1);
INSERT INTO "stages" VALUES(77, 'tahekeroaorewa', 'Tahekeroa - Orewa', 'タヘケロア - オレワ', '推定', 6, 8.51, '99% Gravel / 1% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(78, 'makarau', 'Makarau', 'マカラウ', '推定', 6, 8.55, '99% Gravel / 1% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(79, 'lakemikawa', 'Lake Mikawa', '三河湖', '推定', 7, 19.89, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(80, 'kudarisawa', 'Kudarisawa', '下り沢', '手入力', 7, 19.88, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(81, 'oninotaira', 'Oninotaira', '鬼の平', '手入力', 7, 11.38, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(82, 'okuwacho', 'Okuwacho', 'オオクワチョウ', '推定', 7, 11.37, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(83, 'habudam', 'Habu Dam', '羽布ダム', '推定', 7, 10.27, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(84, 'habucho', 'Habucho', '羽布町', '推定', 7, 10.28, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(85, 'nenoueplateau', 'Nenoue Plateau', '根の上高原', '推定', 7, 13.74, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(86, 'tegano', 'Tegano', '手賀野', '推定', 7, 13.74, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(87, 'higashino', 'Higashino', '東野', '推定', 7, 6.92, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(88, 'hokonolake', 'Hokono Lake', '保古の湖', '推定', 7, 6.92, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(89, 'nenouehighlands', 'Nenoue Highlands', '根の上高原(ハイランズ)', '推定', 7, 6.81, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(90, 'nakatsugawa', 'Nakatsugawa', '中津川', '推定', 7, 6.81, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(91, 'elchocolate', 'El Chocolate', 'エル・チョコラテ', '推定', 8, 26.68, '92% Gravel / 5% Dirt / 3% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(92, 'otates', 'Otates', 'オタテス', '推定', 8, 24.74, '92% Gravel / 5% Dirt / 3% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(93, 'ortega', 'Ortega', 'オルテガ', '推定', 8, 13.1, '91% Gravel / 7% Dirt / 2% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(94, 'lasminas', 'Las Minas', 'ラス・ミナス', '推定', 8, 11.46, '92% Gravel / 6% Dirt / 2% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(95, 'ibarrilla', 'Ibarrilla', 'イバリージャ', '推定', 8, 12.92, '94% Gravel / 2% Sand / 4% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(96, 'derramadero', 'Derramadero', 'デラマデロ', '推定', 8, 7.18, '88% Gravel / 9% Dirt / 3% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(97, 'elbrinco', 'El Brinco', 'エル・ブリンコ', '推定', 8, 10.51, '92% Gravel / 6% Dirt / 2% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(98, 'guanajuatito', 'Guanajuatito', 'グアナフアティート', '推定', 8, 10.62, '89% Gravel / 6% Dirt / 5% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(99, 'alfaro', 'Alfaro', 'アルファロ', '推定', 8, 8.0, '92% Gravel / 4% Sand / 4% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(100, 'mesacuata', 'Mesa Cuata', 'メサ・クアタ', '推定', 8, 8.8, '90% Gravel / 3% Sand / 7% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(101, 'sandiego', 'San Diego', 'サン・ディエゴ', '推定', 8, 5.78, '98% Gravel / 1% Dirt / 1% Sand', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(102, 'elmosquito', 'El Mosquito', 'エル・モスキート', '推定', 8, 6.84, '97% Gravel / 1% Dirt / 2% Sand', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(103, 'swietajno', 'Swietajno', 'シフィエタイノ', '推定', 9, 18.5, '25% Medium Gravel / 10% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(104, 'jelonek', 'Jelonek', 'イェロネク', '推定', 9, 18.1, '25% Medium Gravel / 10% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(105, 'gajrowskie', 'Gajrowskie', 'ガイロフスキエ', '推定', 9, 10.0, '20% Medium Gravel / 20% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(106, 'pietrasze', 'Pietrasze', 'ピェトラシェ', '推定', 9, 9.7, '20% Medium Gravel / 20% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(107, 'dybowo', 'Dybowo', 'ディボヴォ', '推定', 9, 8.5, '25% Medium Gravel / 10% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(108, 'chelchy', 'Chelchy', 'ヘウヒ', '推定', 9, 8.5, '25% Medium Gravel / 10% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(109, 'mikolajki', 'Mikolajki', 'ミコワイキ', '推定', 9, 9.4, '25% Medium Gravel / 5% Asphalt', '70% Light Gravel / 25% Medium Gravel / 5% Asphalt', 174.0, NULL, 1);
INSERT INTO "stages" VALUES(110, 'zawada', 'Zawada', 'ザヴァダ', '推定', 9, 9.5, '25% Medium Gravel / 5% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(111, 'gminamragowo', 'Gmina Mragowo', 'ムロンゴヴォ郡', '推定', 9, 4.4, '30% Medium Gravel / 5% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(112, 'czerwonki', 'Czerwonki', 'チェルヴォンキ', '推定', 9, 4.5, '30% Medium Gravel / 5% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(113, 'kosewo', 'Kosewo', 'コセヴォ', '推定', 9, 4.8, '20% Medium Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(114, 'probark', 'Probark', 'プロバルク', '推定', 9, 4.6, '20% Medium Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(115, 'otepaa', 'Otepää', 'オテパー', '推定', 10, 17.07, '88% Gravel / 12% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(116, 'rebaste', 'Rebaste', 'レバステ', '推定', 10, 17.07, '88% Gravel / 12% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(117, 'nupli', 'Nüpli', 'ニュプリ', '推定', 10, 8.6, '91% Gravel / 9% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(118, 'truuta', 'Truuta', 'トルータ', '推定', 10, 8.6, '91% Gravel / 9% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(119, 'koigu', 'Koigu', 'コイグ', '推定', 10, 8.47, '82% Gravel / 18% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(120, 'kooraste', 'Kooraste', 'コーラステ', '推定', 10, 8.47, '82% Gravel / 18% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(121, 'elva', 'Elva', 'エルヴァ', '推定', 10, 11.82, '80% Gravel / 11% Asphalt / 9% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(122, 'metsalaane', 'Metsalaane', 'メツァラーネ', '推定', 10, 11.56, '80% Gravel / 11% Asphalt / 9% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(123, 'vahessaare', 'Vahessaare', 'ヴァヘッサーレ', '推定', 10, 6.17, '81% Gravel / 8% Asphalt / 11% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(124, 'kulaaseme', 'Külaaseme', 'キュラーセメ', '推定', 10, 6.17, '80% Gravel / 8% Asphalt / 12% Dir', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(125, 'vissi', 'Vissi', 'ヴィッシ', '推定', 10, 5.63, '78% Gravel / 13% Asphalt / 9% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(126, 'vellavere', 'Vellavere', 'ヴェッラヴェレ', '推定', 10, 5.63, '79% Gravel / 13% Asphalt / 8% Dirt', '79% Medium Gravel / 13% Asphalt / 8% Dirt', 70.0, NULL, 1);
INSERT INTO "stages" VALUES(127, 'santescreus', 'Santes Creus', 'サンテス・クレウス', '推定', 11, 18.98, '94% Asphalt / 6% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(128, 'valldossera', 'Valldossera', 'バルドセラ', '推定', 11, 18.98, '94% Asphalt / 6% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(129, 'campdasens', 'Campdasens', 'カンダセンス', '推定', 11, 9.74, '94% Asphalt / 6% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(130, 'pontils', 'Pontils', 'ポンティルス', '推定', 11, 9.74, '94% Asphalt / 6% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(131, 'montagut', 'Montagut', 'モンタグート', '推定', 11, 9.24, '95% Asphalt / 5% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(132, 'aiguamurcia', 'Aiguamúrcia', 'アイグアムルシア', '推定', 11, 9.24, '95% Asphalt / 5% Concrete', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(133, 'alforja', 'Alforja', 'アルフォルジャ', '推定', 11, 16.28, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(134, 'lesirles', 'Les Irles', 'レス・イルレス', '推定', 11, 16.28, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(135, 'largentera', 'L''Argentera', 'ラルジェンテラ', '推定', 11, 8.94, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(136, 'lesvoltes', 'Les Voltes', 'レス・ヴォルテス', '推定', 11, 8.94, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(137, 'montclar', 'Montclar', 'モンクラール', '推定', 11, 7.33, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(138, 'botarell', 'Botarell', 'ボタレル', '推定', 11, 7.33, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(139, 'renamajore', 'Rena Majore', 'レーナ・マヨーレ', '推定', 12, 31.53, '82% Gravel / 14% Sand / 4% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(140, 'monteolia', 'Monte Olia', 'モンテ・オリア', '推定', 12, 31.62, '82% Gravel / 14% Sand / 4% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(141, 'littichedda', 'Littichedda', 'リッティケッダ', '推定', 12, 13.3, '68% Gravel / 23% Sand / 9% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(142, 'aladelsardi', 'Alà del Sardi', 'アーラ・デイ・サルディ', '推定', 12, 18.22, '92% Gravel / 1% Sand / 7% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(143, 'mamone', 'Mamone', 'マモーネ', '推定', 12, 16.45, '96% Gravel / 4% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(144, 'lipinnenti', 'Li Pinnenti', 'リ・ピンネンティ', '推定', 12, 7.6, '59% Gravel / 40% Sand / 1% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(145, 'malti', 'Malti', 'マルティ', '推定', 12, 7.73, '57% Gravel / 39% Sand / 4% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(146, 'bassacutena', 'Bassacutena', 'バッサクテーナ', '推定', 12, 7.49, '71% Gravel / 16% Sand / 13% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(147, 'bortigiadas', 'Bortigiadas', 'ボルティジャーダス', '推定', 12, 9.02, '94% Gravel / 6% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(148, 'samela', 'Sa Mela', 'サ・メーラ', '推定', 12, 9.13, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(149, 'montemuvri', 'Monte Muvri', 'モンテ・ムヴリ', '推定', 12, 7.51, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(150, 'monteacuto', 'Monte Acuto', 'モンテ・アクート', '推定', 12, 7.44, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(151, 'asco', 'Asco', 'アスコ', '推定', 13, 29.2, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(152, 'ponte', 'Ponte', 'ポンテ', '推定', 13, 28.63, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(153, 'montecinto', 'Monte Cinto', 'モンテ・チント', '推定', 13, 15.15, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(154, 'albarello', 'Albarello', 'アルバレッロ', '推定', 13, 16.16, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(155, 'capannace', 'Capannace', 'カパンナーチェ', '推定', 13, 20.45, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(156, 'serradicuzzioli', 'Serra Di Cuzzioli', 'セッラ・ディ・クッツィオーリ', '推定', 13, 7.66, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(157, 'maririe', 'Maririe', 'マリリエ', '推定', 13, 8.47, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(158, 'poggiola', 'Poggiola', 'ポッジョーラ', '推定', 13, 8.47, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(159, 'montealloradu', 'Monte Alloradu', 'モンテ・アッロラドゥ', '推定', 13, 10.74, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(160, 'ravindefinelio', 'Ravin de Finelio', 'ラヴァン・ド・フィネリオ', '推定', 13, 9.46, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(161, 'cabanella', 'Cabanella', 'カバネッラ', '推定', 13, 10.09, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(162, 'moltifao', 'Moltifao', 'モルティファオ', '推定', 13, 11.17, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(163, 'holtjonn', 'Holtjønn', 'ホルトシェン', '推定', 14, 30.93, '99% Snow / 1% Ice', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(164, 'hengeltjonn', 'Hengeltjønn', 'ヘンゲルシェン', '推定', 14, 31.84, '99% Snow / 1% Ice', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(165, 'fyresvatn', 'Fyresvatn', 'フィーレスヴァトン', '推定', 14, 17.1, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(166, 'russvatn', 'Russvatn', 'ルスヴァトン', '推定', 14, 16.79, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(167, 'tovsli', 'Tovsli', 'トーヴスリ', '推定', 14, 13.75, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(168, 'kottjonn', 'Kottjønn', 'コットシェン', '推定', 14, 6.62, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(169, 'fordol', 'Fordol', 'フォルドル', '推定', 14, 5.43, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(170, 'fyresdal', 'Fyresdal', 'フィーレスダール', '推定', 14, 5.43, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(171, 'ljosdalstjonn', 'Ljosdalstjønn', 'ヨースダールスシェン', '推定', 14, 9.37, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(172, 'dagtrolltjonn', 'Dagtrolltjønn', 'ダーグトロルシェン', '推定', 14, 9.27, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(173, 'tovslioytjorn', 'Tovslioytjorn', 'トーヴスリオイシェン', '推定', 14, 7.52, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(174, 'bergsoytjonn', 'Bergsøytjønn', 'ベルグソイシェン', '推定', 14, 7.29, '100% Snow', '100% Snow', 688.0, NULL, 1);
INSERT INTO "stages" VALUES(175, 'umea', 'Umeå', 'ウメオ', '推定', 15, 10.8, '70% Snow Compacted / 30% Snow', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(176, 'sandbacka', 'Sandbacka', 'サンドバッカ', '推定', 15, 10.8, '70% Snow Compacted / 30% Snow', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(177, 'ersmark', 'Ersmark', 'エシュマルク', '推定', 15, 10.1, '70% Snow Compacted / 30% Snow', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(178, 'ersboda', 'Ersboda', 'エシュボーダ', '推定', 15, 10.0, '70% Snow Compacted / 30% Snow', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(179, 'umeasprint', 'Umeå Sprint', 'ウメオ・スプリント', '推定', 15, 5.2, '70% Snow Compacted / 30% Snow', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(180, 'haga', 'Haga', 'ハーガ', '推定', 15, 5.0, '70% Snow Compacted / 30% Snow', NULL, NULL, 'Hard Chargers', 1);
INSERT INTO "stages" VALUES(181, 'hoffinnskog', 'Hof-Finnskog', 'ホーフ - フィンスコグ', '推定', 15, 21.47, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(182, 'asnes', 'Åsnes', 'オースネス', '推定', 15, 21.46, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(183, 'spikbrenna', 'Spikbrenna', 'スピークブレンナ', '推定', 15, 11.07, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(184, 'lauksjoen', 'Lauksjøen', 'ラウクショーエン', '推定', 15, 10.95, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(185, 'aslia', 'Åslia', 'オースリア', '推定', 15, 10.39, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(186, 'knapptjernet', 'Knapptjernet', 'クナップシャーネ', '推定', 15, 10.51, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(187, 'vargasen', 'Vargasen', 'ヴァルゴーセン', '推定', 15, 8.24, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(188, 'lovstaholm', 'Lövstaholm', 'レーヴスタホルム', '推定', 15, 8.24, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(189, 'algsjon', 'Älgsjön', 'エルグシェーン', '推定', 15, 3.37, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(190, 'eksharad', 'Ekshärad', 'エークスヘーラド', '推定', 15, 3.37, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(191, 'storajangen', 'Stora Jangen', 'ストーラ・ヤンゲン', '推定', 15, 4.86, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(192, 'sunne', 'Sunne', 'スンネ', '推定', 15, 4.86, '100% Snow', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(193, 'brianconnetentrevaux', 'Briançonnet - Entrevaux', 'ブリアンソネ - アントルヴォー', '推定', 16, 14.3, '100% Tarmac', NULL, NULL, 'Le Maestros', 1);
INSERT INTO "stages" VALUES(194, 'entrevauxbrianconnet', 'Entrevaux - Briançonnet', 'アントルヴォー - ブリアンソネ', '推定', 16, 13.7, '100% Tarmac', NULL, NULL, 'Le Maestros', 1);
INSERT INTO "stages" VALUES(195, 'lesvenieres', 'Les Vénières', 'レ・ヴェニエール', '推定', 16, 6.9, '100% Tarmac', NULL, NULL, 'Le Maestros', 1);
INSERT INTO "stages" VALUES(196, 'parbiou', 'Parbiou', 'パルビウ', '推定', 16, 6.2, '100% Tarmac', NULL, NULL, 'Le Maestros', 1);
INSERT INTO "stages" VALUES(197, 'lechamp', 'Le Champ', 'ル・シャン', '推定', 16, 7.4, '100% Tarmac', NULL, NULL, 'Le Maestros', 1);
INSERT INTO "stages" VALUES(198, 'pertus', 'Pertus', 'ペルテュ', '推定', 16, 7.4, '100% Tarmac', NULL, NULL, 'Le Maestros', 1);
INSERT INTO "stages" VALUES(199, 'labollenevesubiepeiracava', 'La Bollène-Vésubie - Peïra Cava', 'ラ・ボレーヌ・ヴェジュビー - ペイラ・カヴァ', '推定', 16, 18.51, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(200, 'peiracavalabollenevesubie', 'Peïra Cava - La Bollène-Vésubie', 'ペイラ・カヴァ - ラ・ボレーヌ・ヴェジュビー', '推定', 16, 18.18, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(201, 'labollenevesubiecoldeturini', 'La Bollène-Vésubie - Col de Turini', 'ラ・ボレーヌ・ヴェジュビー - チュリニ峠', '推定', 16, 9.21, '100% Asphalt', '100% Asphalt', 690.0, NULL, 1);
INSERT INTO "stages" VALUES(202, 'pradalart', 'Pra d''Alart', 'プラ・ダラール', '推定', 16, 8.88, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(203, 'lamairis', 'La Maïris', 'ラ・マイリス', '推定', 16, 9.3, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(204, 'baissedepatronel', 'Baisse de Patronel', 'ベス・ド・パトロネル', '推定', 16, 9.3, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(205, 'saintlegerlesmelezeslabatieneuve', 'Saint-Léger-les-Mélèzes - La Bâtie-Neuve', 'サン・レジェ・レ・メレーズ - ラ・バティ・ヌーヴ', '推定', 16, 16.79, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(206, 'labatieneuvesaintlegerlesmelezes', 'La Bâtie-Neuve - Saint-Léger-les-Mélèzes', 'ラ・バティ・ヌーヴ - サン・レジェ・レ・メレーズ', '推定', 16, 16.64, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(207, 'moissiere', 'Moissière', 'モワシエール', '推定', 16, 8.18, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(208, 'ancelle', 'Ancelle', 'アンセル', '推定', 16, 8.03, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(209, 'ravindecostebelle', 'Ravin de Coste Belle', 'ラヴァン・ド・コスト・ベル', '推定', 16, 8.6, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(210, 'lesborels', 'Les Borels', 'レ・ボレル', '推定', 16, 8.6, '100% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(211, 'malewa', 'Malewa', 'マレワ', '推定', 17, 9.7, '82% Gravel / 14% Rock / 4% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(212, 'tarambete', 'Tarambete', 'タランベテ', '推定', 17, 9.63, '82% Gravel / 14% Rock / 4% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(213, 'moinorth', 'Moi North', 'モイ・ノース', '推定', 17, 5.46, '83% Gravel / 12% Rock / 5% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(214, 'marula', 'Marula', 'マルラ', '推定', 17, 5.48, '82% Gravel / 13% Rock / 5% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(215, 'wileli', 'Wileli', 'ウィレリ', '推定', 17, 4.92, '85% Gravel / 12% Rock / 3% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(216, 'kingono', 'Kingono', 'キンゴノ', '推定', 17, 4.41, '82% Gravel / 12% Rock / 3% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(217, 'soysambu', 'Soysambu', 'ソイサンブ', '推定', 17, 20.67, '51% Gravel / 35% Sand / 14% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(218, 'mbaruk', 'Mbaruk', 'ムバルク', '推定', 17, 20.23, '50% Gravel / 36% Sand / 14% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(219, 'sugunoi', 'Sugunoi', 'スグノイ', '推定', 17, 9.74, '32% Gravel / 54% Sand / 14% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(220, 'nakuru', 'Nakuru', 'ナクル', '推定', 17, 9.98, '33% Gravel / 53% Sand / 14% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(221, 'kanyawa', 'Kanyawa', 'カニャワ', '推定', 17, 10.7, '64% Gravel / 21% Sand / 15% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(222, 'kanyawanakura', 'Kanyawa - Nakura', 'カニャワ - ナクラ', '推定', 17, 10.69, '64% Gravel / 20% Sand / 16% Dirt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(223, 'leustu', 'Leustu', 'レウストゥ', '推定', 18, 11.09, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(224, 'lahdenkyla', 'Lahdenkylä', 'ラハデンキュラ', '推定', 18, 11.0, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(225, 'saakoski', 'Saakoski', 'サーコスキ', '推定', 18, 4.83, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(226, 'maahi', 'Maahi', 'マーヒ', '推定', 18, 4.73, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(227, 'painaa', 'Painaa', 'パイナー', '推定', 18, 6.41, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(228, 'peltola', 'Peltola', 'ペルトラ', '推定', 18, 6.14, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(229, 'paijala', 'Päijälä', 'パイヤラ', '推定', 18, 22.92, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(230, 'ruokolahti', 'Ruokolahti', 'ルオコラハティ', '推定', 18, 22.9, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(231, 'honkanen', 'Honkanen', 'ホンカネン', '推定', 18, 10.41, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(232, 'venkajarvi', 'Venkajärvi', 'ヴェンカヤルヴィ', '推定', 18, 10.35, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(233, 'vehmas', 'Vehmas', 'ヴェフマス', '推定', 18, 12.57, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(234, 'hatanpaa', 'Hatanpää', 'ハタンパー', '推定', 18, 12.5, '100% Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(235, 'vecpils', 'Vecpils', 'ヴェツピルス', '推定', 19, 16.3, '65% Light Gravel / 25% Medium Gravel / 10% Heavy Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(236, 'kagene', 'Kagene', 'カゲネ', '推定', 19, 16.3, '65% Light Gravel / 25% Medium Gravel / 10% Heavy Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(237, 'mazilmaja', 'Mazilmaja', 'マジルマヤ', '推定', 19, 8.5, '40% Light Gravel / 40% Medium Gravel / 20% Heavy Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(238, 'kirsits', 'Kirsits', 'キルシツ', '推定', 19, 8.4, '40% Light Gravel / 40% Medium Gravel / 20% Heavy Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(239, 'baznica', 'Baznica', 'バズニーツァ', '推定', 19, 7.6, '95% Light Gravel / 5% Medium Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(240, 'strokacs', 'Strokacs', 'ストロカチ', '推定', 19, 7.7, '95% Light Gravel / 5% Medium Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(241, 'podnieki', 'Podnieki', 'ポドニエキ', '推定', 19, 9.9, '65% Light Gravel / 20% Medium Gravel / 15% Heavy Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(242, 'dinsdurbe', 'Dinsdurbe', 'ディンスドゥルベ', '推定', 19, 9.9, '65% Light Gravel / 20% Medium Gravel / 15% Heavy Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(243, 'kalvene', 'Kalvene', 'カルヴェネ', '推定', 19, 4.9, '20% Medium Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(244, 'cerpi', 'Cerpi', 'ツェルピ', '推定', 19, 4.9, '20% Medium Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(245, 'krote', 'Krote', 'クロテ', '推定', 19, 4.9, '20% Medium Gravel / 20% Heavy Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(246, 'kaleti', 'Kaleti', 'カレティ', '推定', 19, 5.0, '25% Medium Gravel / 20% Heavy Gravel', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(247, 'fafe', 'Fafe', 'ファフェ', '推定', 20, 11.3, '95% Light Gravel / 5% Tarmac', NULL, NULL, 'Le Maestros', 1);
INSERT INTO "stages" VALUES(248, 'villapouca', 'Villa Pouca', 'ヴィラ・ポウカ', '推定', 20, 11.0, '95% Light Gravel / 5% Tarmac / 98% Light Gravel / 2% Tarmac', NULL, NULL, 'Le Maestros', 1);
INSERT INTO "stages" VALUES(249, 'ruivaes', 'Ruivães', 'ルイヴァインス', '推定', 20, 5.5, '99% Light Gravel / 1% Tarmac', NULL, NULL, 'Le Maestros', 1);
INSERT INTO "stages" VALUES(250, 'baiao', 'Baião', 'バイアン', '推定', 20, 30.32, '82% Gravel / 16% Asphalt / 2% Cobblestone', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(251, 'caminha', 'Caminha', 'カミーニャ', '推定', 20, 31.21, '79% Gravel / 19% Asphalt / 2% Cobblestone', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(252, 'fridao', 'Fridão', 'フリダン', '推定', 20, 16.72, '88% Gravel / 10% Asphalt / 2% Cobblestone', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(253, 'marao', 'Marão', 'マラン', '推定', 20, 15.12, '68% Gravel / 30% Asphalt / 2% Cobblestone', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(254, 'pontedelima', 'Ponte de Lima', 'ポンテ・デ・リマ', '推定', 20, 14.77, '69% Gravel / 29% Asphalt / 2% Cobblestone', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(255, 'vianadocastelo', 'Viana do Castelo', 'ヴィアナ・ド・カステロ', '推定', 20, 7.87, '95% Gravel / 2% Asphalt / 3% Cobblestone', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(256, 'ervideiro', 'Ervideiro', 'エルヴィデイロ', '推定', 20, 7.3, '96% Gravel / 2% Asphalt / 2% Cobblestone', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(257, 'celeiro', 'Celeiro', 'セレイロ', '推定', 20, 8.18, '96% Gravel / 2% Asphalt / 2% Cobblestone', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(258, 'touca', 'Touca', 'トウカ', '推定', 20, 7.51, '92% Gravel / 6% Asphalt / 2% Cobblestone', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(259, 'vilaboa', 'Vila Boa', 'ヴィラ・ボア', '推定', 20, 7.39, '72% Gravel / 26% Asphalt / 2% Cobblestone', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(260, 'carrazedo', 'Carrazedo', 'カラゼド', '推定', 20, 7.48, '75% Gravel / 22% Asphalt / 3% Cobblestone', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(261, 'anjos', 'Anjos', 'アンジョス', '推定', 20, 7.39, '65% Gravel / 35% Asphalt', NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(262, 'barbosa', 'Barbosa', 'バルボサ', '推定', 20, 5.7, NULL, NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(263, 'passos', 'Passos', 'パッソス', '推定', 20, 5.5, NULL, NULL, NULL, NULL, 1);
INSERT INTO "stages" VALUES(264, 'moreiradorei', 'Moreira do Rei', 'モレイラ・ド・レイ', '推定', 20, 5.5, NULL, NULL, NULL, NULL, 1);
INSERT INTO "classes" VALUES(1, 'WRC', 0);
INSERT INTO "classes" VALUES(2, 'WRC2', 7);
INSERT INTO "classes" VALUES(3, 'Junior WRC', 15);
INSERT INTO "classes" VALUES(4, 'World Rally Car: 2017-2021', 18);
INSERT INTO "classes" VALUES(5, 'World Rally Car: 2012-2016', 22);
INSERT INTO "classes" VALUES(6, 'World Rally Car: 1997-2011', 25);
INSERT INTO "classes" VALUES(7, 'Rally2', 38);
INSERT INTO "classes" VALUES(8, 'Rally3', 43);
INSERT INTO "classes" VALUES(9, 'Rally4', 45);
INSERT INTO "classes" VALUES(10, 'NR4/R4', 52);
INSERT INTO "classes" VALUES(11, 'S2000', 55);
INSERT INTO "classes" VALUES(12, 'S1600', 58);
INSERT INTO "classes" VALUES(13, 'F2 Kit Car', 63);
INSERT INTO "classes" VALUES(14, 'Group A', 70);
INSERT INTO "classes" VALUES(15, 'Group B (4WD)', 75);
INSERT INTO "classes" VALUES(16, 'Group B (RWD)', 80);
INSERT INTO "classes" VALUES(17, 'H3 (RWD)', 84);
INSERT INTO "classes" VALUES(18, 'H2 (RWD)', 90);
INSERT INTO "classes" VALUES(19, 'H2 (FWD)', 97);
INSERT INTO "classes" VALUES(20, 'H1 (FWD)', 100);
INSERT INTO "cars" VALUES(1, 'fordpumarally1hybrid23', 'Ford Puma Rally1 HYBRID ''23', 'Ford', 2023, '5-Speed Sequential | Turbo-Hybrid', 514, 1600, 4, 1260, NULL, 1);
INSERT INTO "cars" VALUES(2, 'fordpumarally1hybrid24', 'Ford Puma Rally1 HYBRID ''24', 'Ford', 2024, '5-Speed Sequential | Turbo-Hybrid', 514, 1600, 4, 1260, 'WRC 24 Locations & Cars', 1);
INSERT INTO "cars" VALUES(3, 'hyundaii20nrally1hybrid23', 'Hyundai i20 N Rally1 HYBRID ''23', 'Hyundai', 2023, '5-Speed Sequential | Turbo-Hybrid', 514, 1600, 4, 1260, NULL, 1);
INSERT INTO "cars" VALUES(4, 'hyundaii20nrally1hybrid24', 'Hyundai i20 N Rally1 HYBRID ''24', 'Hyundai', 2024, '5-Speed Sequential | Turbo-Hybrid', 514, 1600, 4, 1260, 'WRC 24 Locations & Cars', 1);
INSERT INTO "cars" VALUES(5, 'toyotagryarisrally1hybrid23', 'Toyota GR Yaris Rally1 HYBRID ''23', 'Toyota', 2023, '5-Speed Sequential | Turbo-Hybrid', 514, 1600, 4, 1260, NULL, 1);
INSERT INTO "cars" VALUES(6, 'toyotagryarisrally1hybrid24', 'Toyota GR Yaris Rally1 HYBRID ''24', 'Toyota', 2024, '5-Speed Sequential | Turbo-Hybrid', 514, 1600, 4, 1260, 'WRC 24 Locations & Cars', 1);
INSERT INTO "cars" VALUES(7, 'wrcbuildervehicle', 'WRC Builder Vehicle', 'WRC', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 1);
INSERT INTO "cars" VALUES(8, 'citroenc3rally2', 'Citroën C3 Rally2', 'Citroën', 2018, '5-Speed Sequential | Turbocharged', 282, 1600, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(9, 'fordfiestarally2', 'Ford Fiesta Rally2', 'Ford', 2019, '5-Speed Sequential | Turbocharged', 290, 1600, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(10, 'hyundaii20nrally2', 'Hyundai i20 N Rally2', 'Hyundai', 2020, '5-Speed Sequential | Turbocharged', 290, 1600, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(11, 'skodafabiarally2evo', 'ŠKODA Fabia Rally2 Evo', 'ŠKODA', 2018, '5-Speed Sequential | Turbocharged', 287, 1620, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(12, 'skodafabiarsrally2', 'ŠKODA Fabia RS Rally2', 'ŠKODA', 2022, '5-Speed Sequential | Turbocharged', 300, 1600, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(13, 'toyotagryarisrally2', 'Toyota GR Yaris Rally2', 'Toyota', 2024, '5-Speed Sequential | Turbocharged', 300, 1600, 3, 1230, 'WRC 24 Locations & Cars', 1);
INSERT INTO "cars" VALUES(14, 'volkswagenpologtir5', 'Volkswagen Polo GTI R5', 'Volkswagen', 2018, '5-Speed Sequential | Turbocharged', 272, 1600, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(15, 'wrc2buildervehicle', 'WRC2 Builder Vehicle', 'WRC2', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 1);
INSERT INTO "cars" VALUES(16, 'fordfiestarally3', 'Ford Fiesta Rally3', 'Ford', 2022, '5-Speed Sequential | Turbocharged', 235, 1497, 3, 1210, NULL, 1);
INSERT INTO "cars" VALUES(17, 'fordfiestarally3evo', 'Ford Fiesta Rally3 Evo', 'Ford', 2024, '5-Speed Sequential | Turbocharged', 235, 1500, 3, 1230, 'WRC 24 Locations & Cars', 1);
INSERT INTO "cars" VALUES(18, 'juniorwrcbuildervehicle', 'Junior WRC Builder Vehicle', 'Junior', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 1);
INSERT INTO "cars" VALUES(19, 'citroenc3wrc', 'Citroën C3 WRC', 'Citroën', 2018, '6-Speed Sequential | Turbocharged', 380, 1600, 4, 1190, 'Le Maestros', 1);
INSERT INTO "cars" VALUES(20, 'fordfiestawrc', 'Ford Fiesta WRC', 'Ford', 2019, '6-Speed Sequential | Turbocharged', 380, 1600, 4, 1190, NULL, 1);
INSERT INTO "cars" VALUES(21, 'hyundaii20coupewrc21', 'Hyundai i20 Coupe WRC ''21', 'Hyundai', 2021, '6-Speed Sequential | Turbocharged', 380, 1600, 4, 1190, 'Hard Chargers', 1);
INSERT INTO "cars" VALUES(22, 'volkswagenpolo2017', 'Volkswagen Polo 2017', 'Volkswagen', 2017, '6-Speed Sequential | Turbocharged', 395, 1600, 4, 1220, NULL, 1);
INSERT INTO "cars" VALUES(23, 'citroends3wrc12', 'Citroen DS3 WRC ''12', 'Citroen', 2012, '6-Speed Sequential | Turbocharged', 300, 1598, 4, 1200, 'Le Maestros', 1);
INSERT INTO "cars" VALUES(24, 'volkswagenpolorwrc13', 'Volkswagen Polo R WRC ''13', 'Volkswagen', 2013, '6-Speed Sequential | Turbocharged', 315, 1597, 4, 1200, 'Le Maestros', 1);
INSERT INTO "cars" VALUES(25, 'minijohncooperworkswrc', 'MINI John Cooper Works WRC', 'MINI', 2012, '6-Speed Sequential | Turbocharged', 315, 1598, 4, 1200, NULL, 1);
INSERT INTO "cars" VALUES(26, 'citroenc4wrc', 'Citroën C4 WRC', 'Citroën', 2010, '6-Speed Sequential | Turbocharged', 320, 1998, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(27, 'citroenxsarawrc', 'Citroën Xsara WRC', 'Citroën', 2003, '6-Speed Sequential | Turbocharged', 315, 1998, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(28, 'fordfocuswrc99', 'Ford Focus WRC ''99', 'Ford', 1999, '6-Speed Sequential | Turbocharged', 300, 1998, 4, 1230, 'Hard Chargers', 1);
INSERT INTO "cars" VALUES(29, 'fordfocusrsrally2001', 'Ford Focus RS Rally 2001', 'Ford', 2001, '6-Speed Sequential | Turbocharged', 300, 1998, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(30, 'fordfocusrsrally2008', 'Ford Focus RS Rally 2008', 'Ford', 2008, '5-Speed Sequential | Turbocharged', 315, 1998, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(31, 'minicountrymanrallyedition', 'MINI Countryman Rally Edition', 'MINI', 2011, '6-Speed Sequential | Turbocharged', 310, 1598, 4, 1200, NULL, 1);
INSERT INTO "cars" VALUES(32, 'mitsubishilancerevolutionvi', 'Mitsubishi Lancer Evolution VI', 'Mitsubishi', 1999, '6-Speed Sequential | Turbocharged', 300, 1998, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(33, 'peugeot206rally', 'Peugeot 206 Rally', 'Peugeot', 2002, '5-Speed Sequential | Turbocharged', 300, 1998, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(34, 'seatcordobawrc', 'Seat Córdoba WRC', 'Seat', 1999, '6-Speed Sequential | Turbocharged', 315, 1995, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(35, 'skodafabiawrc', 'ŠKODA Fabia WRC', 'ŠKODA', 2005, '6-Speed Sequential | Turbocharged', 300, 1995, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(36, 'subaruimpreza1998', 'SUBARU Impreza 1998', 'SUBARU', 1998, '6-Speed H-Pattern | Turbocharged', 300, 1994, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(37, 'subaruimpreza2001', 'SUBARU Impreza 2001', 'SUBARU', 2001, '6-Speed Sequential | Turbocharged', 300, 1998, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(38, 'subaruimpreza2008', 'SUBARU Impreza 2008', 'SUBARU', 2008, '6-Speed Sequential | Turbocharged', 300, 1994, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(39, 'fordfiestar5mk7evo2', 'Ford Fiesta R5 MK7 Evo 2', 'Ford', 2017, '5-Speed Sequential | Turbocharged', 285, 1600, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(40, 'peugeot208t16r5', 'Peugeot 208 T16 R5', 'Peugeot', 2015, '5-Speed Sequential | Turbocharged', 280, 1598, 4, 1200, NULL, 1);
INSERT INTO "cars" VALUES(41, 'renaultcliorally3', 'Renault Clio Rally3', 'Renault', 2023, '5-Speed Sequential | Turbocharged', 260, 1330, 4, 1210, 'Hard Chargers', 1);
INSERT INTO "cars" VALUES(42, 'citroenc2r2max', 'Citroën C2 R2 Max', 'Citroën', 2009, '5-Speed Sequential | Naturally Aspirated', 190, 1598, 4, 1030, 'Le Maestros', 1);
INSERT INTO "cars" VALUES(43, 'fordfiestamk8rally4', 'Ford Fiesta MK8 Rally4', 'Ford', 2019, '5-Speed Sequential | Turbocharged', 210, 999, 3, 1080, NULL, 1);
INSERT INTO "cars" VALUES(44, 'opeladamr2', 'Opel Adam R2', 'Opel', 2013, '5-Speed Sequential | Naturally Aspirated', 187, 1598, 4, 1030, NULL, 1);
INSERT INTO "cars" VALUES(45, 'opelcorsarally4', 'Opel Corsa Rally4', 'Opel', 2022, '5-Speed Sequential | Turbocharged', 212, 1199, 3, 1080, 'Hard Chargers', 1);
INSERT INTO "cars" VALUES(46, 'peugeot208rally4', 'Peugeot 208 Rally4', 'Peugeot', 2020, '5-Speed Sequential | Turbocharged', 208, 1199, 3, 1080, NULL, 1);
INSERT INTO "cars" VALUES(47, 'renaultcliorally4', 'Renault Clio Rally4', 'Renault', 2021, '5-Speed Sequential | Turbocharged', 215, 1300, 4, 1080, 'Hard Chargers', 1);
INSERT INTO "cars" VALUES(48, 'renaulttwingoii', 'Renault Twingo II', 'Renault', 2010, '5-Speed Sequential | Naturally Aspirated', 160, 1598, 4, 1030, NULL, 1);
INSERT INTO "cars" VALUES(49, 'mcraer4', 'McRae R4', 'McRae', 2007, '6-Speed Sequential | Naturally Aspirated', 340, 2499, 4, 1000, NULL, 1);
INSERT INTO "cars" VALUES(50, 'mitsubishilancerevolutionx', 'Mitsubishi Lancer Evolution X', 'Mitsubishi', 2013, '5-Speed H-Pattern | Turbocharged', 300, 1998, 4, 1400, NULL, 1);
INSERT INTO "cars" VALUES(51, 'subaruwrxstinr4', 'SUBARU WRX STI NR4', 'SUBARU', 2015, '5-Speed H-Pattern | Turbocharged', 280, 2000, 4, 1393, NULL, 1);
INSERT INTO "cars" VALUES(52, 'fiatgrandepuntoabarths2000', 'Fiat Grande Punto Abarth S2000', 'Fiat', 2007, '6-Speed Sequential | Naturally Aspirated', 270, 1997, 4, 1200, NULL, 1);
INSERT INTO "cars" VALUES(53, 'opelcorsas2000', 'Opel Corsa S2000', 'Opel', 2009, '6-Speed Sequential | Naturally Aspirated', 275, 1998, 4, 1200, NULL, 1);
INSERT INTO "cars" VALUES(54, 'peugeot207s2000', 'Peugeot 207 S2000', 'Peugeot', 2009, '6-Speed Sequential | Naturally Aspirated', 280, 1998, 4, 1200, NULL, 1);
INSERT INTO "cars" VALUES(55, 'citroenc2super1600', 'Citroën C2 Super 1600', 'Citroën', 2003, '6-Speed Sequential | Naturally Aspirated', 225, 1587, 4, 1000, NULL, 1);
INSERT INTO "cars" VALUES(56, 'citroensaxosuper1600', 'Citroën Saxo Super 1600', 'Citroën', 2000, '6-Speed Sequential | Naturally Aspirated', 210, 1596, 4, 1000, NULL, 1);
INSERT INTO "cars" VALUES(57, 'fordpumas1600', 'Ford Puma S1600', 'Ford', 1998, '6-Speed Sequential | Naturally Aspirated', 210, 1597, 4, 950, NULL, 1);
INSERT INTO "cars" VALUES(58, 'peugeot206s1600', 'Peugeot 206 S1600', 'Peugeot', 2001, '6-Speed Sequential | Naturally Aspirated', 215, 1587, 4, 950, 'Le Maestros', 1);
INSERT INTO "cars" VALUES(59, 'renaultclios1600', 'Renault Clio S1600', 'Renault', 2002, '6-Speed Sequential | Naturally Aspirated', 220, 1598, 4, 980, NULL, 1);
INSERT INTO "cars" VALUES(60, 'citroenxsarakitcar', 'Citroën Xsara Kit Car', 'Citroën', 1999, '6-Speed Sequential | Naturally Aspirated', 280, 1998, 4, 960, 'Le Maestros', 1);
INSERT INTO "cars" VALUES(61, 'fordescortmk6maxi', 'Ford Escort Mk 6 Maxi', 'Ford', 1997, '6-Speed Sequential | Naturally Aspirated', 280, 1998, 4, 960, NULL, 1);
INSERT INTO "cars" VALUES(62, 'peugeot306maxi', 'Peugeot 306 Maxi', 'Peugeot', 1996, '6-Speed Sequential | Naturally Aspirated', 300, 1998, 4, 960, NULL, 1);
INSERT INTO "cars" VALUES(63, 'renaultmaximegane', 'Renault Maxi Mégane', 'Renault', 1996, '7-Speed Sequential | Naturally Aspirated', 278, 1995, 4, 960, NULL, 1);
INSERT INTO "cars" VALUES(64, 'seatibizakitcar', 'Seat Ibiza Kit Car', 'Seat', 1997, '6-Speed Sequential | Naturally Aspirated', 260, 1984, 4, 960, NULL, 1);
INSERT INTO "cars" VALUES(65, 'vauxhallastrarallycar', 'Vauxhall Astra Rally Car', 'Vauxhall', 1998, '6-Speed Sequential | Naturally Aspirated', 270, 1994, 4, 1000, NULL, 1);
INSERT INTO "cars" VALUES(66, 'volkswagengolfivkitcar', 'Volkswagen Golf IV Kit Car', 'Volkswagen', 1999, '6-Speed Sequential | Naturally Aspirated', 270, 1995, 4, 980, NULL, 1);
INSERT INTO "cars" VALUES(67, 'fordescortrscosworth', 'Ford Escort RS Cosworth', 'Ford', 1993, '7-Speed H-Pattern | Turbocharged', 310, 1993, 4, 1220, NULL, 1);
INSERT INTO "cars" VALUES(68, 'lanciadeltahfintegrale', 'Lancia Delta HF Integrale', 'Lancia', 1992, '6-Speed H-Pattern | Turbocharged', 330, 1995, 4, 1150, NULL, 1);
INSERT INTO "cars" VALUES(69, 'mitsubishigalantvr4', 'Mitsubishi Galant VR4', 'Mitsubishi', 1988, '5-Speed H-Pattern | Turbocharged', 300, 1997, 4, 1270, NULL, 1);
INSERT INTO "cars" VALUES(70, 'subaruimpreza1995', 'SUBARU Impreza 1995', 'SUBARU', 1994, '6-Speed H-Pattern | Turbocharged', 320, 1994, 4, 1230, NULL, 1);
INSERT INTO "cars" VALUES(71, 'subarulegacyrs', 'SUBARU Legacy RS', 'SUBARU', 1992, '6-Speed H-Pattern | Turbocharged', 300, 1994, 4, 1150, NULL, 1);
INSERT INTO "cars" VALUES(72, 'audisportquattros1e2', 'Audi Sport quattro S1 (E2)', 'Audi', 1986, '5-Speed H-Pattern | Turbocharged', 476, 2110, 5, 1090, NULL, 1);
INSERT INTO "cars" VALUES(73, 'fordrs200', 'Ford RS200', 'Ford', 1986, '5-Speed H-Pattern | Turbocharged', 450, 1803, 4, 1050, NULL, 1);
INSERT INTO "cars" VALUES(74, 'lanciadeltas4', 'Lancia Delta S4', 'Lancia', 1986, '5-Speed H-Pattern | Turbocharged/Supercharged', 460, 1759, 4, 1000, NULL, 1);
INSERT INTO "cars" VALUES(75, 'mgmetro6r4', 'MG Metro 6R4', 'MG', 1986, '5-Speed H-Pattern | Naturally Aspirated', 410, 2991, 6, 1040, NULL, 1);
INSERT INTO "cars" VALUES(76, 'peugeot205t16evo2', 'Peugeot 205 T16 Evo 2', 'Peugeot', 1986, '5-Speed H-Pattern | Turbocharged', 500, 1775, 4, 1000, NULL, 1);
INSERT INTO "cars" VALUES(77, 'bmwm1procarrally', 'BMW M1 Procar Rally', 'BMW', 1982, '5-Speed H-Pattern | Naturally Aspirated', 430, 3453, 6, 1150, NULL, 1);
INSERT INTO "cars" VALUES(78, 'lancia037evo2', 'Lancia 037 Evo 2', 'Lancia', 1984, '5-Speed H-Pattern | Supercharged', 330, 2111, 4, 960, NULL, 1);
INSERT INTO "cars" VALUES(79, 'opelmanta400', 'Opel Manta 400', 'Opel', 1986, '5-Speed H-Pattern | Naturally Aspirated', 280, 2410, 4, 990, NULL, 1);
INSERT INTO "cars" VALUES(80, 'porsche911scrs', 'Porsche 911 SC RS', 'Porsche', 1984, '5-Speed H-Pattern | Naturally Aspirated', 290, 2994, 6, 960, NULL, 1);
INSERT INTO "cars" VALUES(81, 'bmwm3evorally', 'BMW M3 Evo Rally', 'BMW', 1988, '6-Speed H-Pattern | Naturally Aspirated', 280, 2302, 4, 1035, NULL, 1);
INSERT INTO "cars" VALUES(82, 'fordescortmk2mcraemotorsport', 'Ford Escort MK2 McRae Motorsport', 'Ford', 2003, '6-Speed Sequential | Naturally Aspirated', 335, 2499, 4, 900, NULL, 1);
INSERT INTO "cars" VALUES(83, 'fordsierracosworthrs500', 'Ford Sierra Cosworth RS500', 'Ford', 1989, '5-Speed H-Pattern | Turbocharged', 315, 1993, 4, 1175, NULL, 1);
INSERT INTO "cars" VALUES(84, 'lanciastratos', 'Lancia Stratos', 'Lancia', 1974, '5-Speed H-Pattern | Naturally Aspirated', 265, 2418, 6, 900, NULL, 1);
INSERT INTO "cars" VALUES(85, 'opelascona400', 'Opel Ascona 400', 'Opel', 1984, '5-Speed H-Pattern | Naturally Aspirated', 255, 2410, 4, 1100, NULL, 1);
INSERT INTO "cars" VALUES(86, 'renault5turbo', 'Renault 5 Turbo', 'Renault', 1983, '5-Speed H-Pattern | Turbocharged', 270, 1527, 4, 970, NULL, 1);
INSERT INTO "cars" VALUES(87, 'alpinerenaulta1101600s', 'Alpine Renault A110 1600 S', 'Alpine', 1973, '5-Speed H-Pattern | Naturally Aspirated', 162, 1596, 4, 700, NULL, 1);
INSERT INTO "cars" VALUES(88, 'fiat131abarthrally', 'Fiat 131 Abarth Rally', 'Fiat', 1976, '5-Speed H-Pattern | Naturally Aspirated', 230, 1995, 4, 980, NULL, 1);
INSERT INTO "cars" VALUES(89, 'fordescortmk2', 'Ford Escort MK2', 'Ford', 1977, '5-Speed H-Pattern | Naturally Aspirated', 260, 1840, 4, 1000, NULL, 1);
INSERT INTO "cars" VALUES(90, 'fordescortrs1600mk1', 'Ford Escort RS 1600 MK1', 'Ford', 1972, '5-Speed H-Pattern | Naturally Aspirated', 230, 1993, 4, 1027, 'Hard Chargers', 1);
INSERT INTO "cars" VALUES(91, 'hillmanavenger', 'Hillman Avenger', 'Hillman', 1979, '5-Speed H-Pattern | Naturally Aspirated', 220, 1986, 4, 850, NULL, 1);
INSERT INTO "cars" VALUES(92, 'opelkadettcgte', 'Opel Kadett C GT/E', 'Opel', 1975, '5-Speed H-Pattern | Naturally Aspirated', 240, 1996, 4, 960, NULL, 1);
INSERT INTO "cars" VALUES(93, 'talbotsunbeamlotus', 'Talbot Sunbeam Lotus', 'Talbot', 1979, '5-Speed H-Pattern | Naturally Aspirated', 245, 2174, 4, 1015, NULL, 1);
INSERT INTO "cars" VALUES(94, 'peugeot205gti', 'Peugeot 205 GTI', 'Peugeot', 1991, '5-Speed H-Pattern | Naturally Aspirated', 175, 1905, 4, 875, NULL, 1);
INSERT INTO "cars" VALUES(95, 'peugeot309gti', 'Peugeot 309 GTI', 'Peugeot', 1988, '5-Speed H-Pattern | Naturally Aspirated', 140, 1905, 4, 870, NULL, 1);
INSERT INTO "cars" VALUES(96, 'volkswagengolfgti', 'Volkswagen Golf GTI', 'Volkswagen', 1986, '5-Speed H-Pattern | Naturally Aspirated', 195, 1781, 4, 960, NULL, 1);
INSERT INTO "cars" VALUES(97, 'lanciafulviahf', 'Lancia Fulvia HF', 'Lancia', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 1);
INSERT INTO "cars" VALUES(98, 'minicoopers', 'MINI Cooper S', 'MINI', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 1);
INSERT INTO "cars" VALUES(99, 'vauxhallnovasport', 'Vauxhall Nova Sport', 'Vauxhall', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 1);
INSERT INTO "car_classes" VALUES(1, 1);
INSERT INTO "car_classes" VALUES(2, 1);
INSERT INTO "car_classes" VALUES(3, 1);
INSERT INTO "car_classes" VALUES(4, 1);
INSERT INTO "car_classes" VALUES(5, 1);
INSERT INTO "car_classes" VALUES(6, 1);
INSERT INTO "car_classes" VALUES(7, 1);
INSERT INTO "car_classes" VALUES(8, 2);
INSERT INTO "car_classes" VALUES(9, 2);
INSERT INTO "car_classes" VALUES(10, 2);
INSERT INTO "car_classes" VALUES(11, 2);
INSERT INTO "car_classes" VALUES(12, 2);
INSERT INTO "car_classes" VALUES(13, 2);
INSERT INTO "car_classes" VALUES(14, 2);
INSERT INTO "car_classes" VALUES(15, 2);
INSERT INTO "car_classes" VALUES(16, 3);
INSERT INTO "car_classes" VALUES(17, 3);
INSERT INTO "car_classes" VALUES(18, 3);
INSERT INTO "car_classes" VALUES(19, 4);
INSERT INTO "car_classes" VALUES(20, 4);
INSERT INTO "car_classes" VALUES(21, 4);
INSERT INTO "car_classes" VALUES(22, 4);
INSERT INTO "car_classes" VALUES(23, 5);
INSERT INTO "car_classes" VALUES(24, 5);
INSERT INTO "car_classes" VALUES(25, 5);
INSERT INTO "car_classes" VALUES(26, 6);
INSERT INTO "car_classes" VALUES(27, 6);
INSERT INTO "car_classes" VALUES(28, 6);
INSERT INTO "car_classes" VALUES(29, 6);
INSERT INTO "car_classes" VALUES(30, 6);
INSERT INTO "car_classes" VALUES(31, 6);
INSERT INTO "car_classes" VALUES(32, 6);
INSERT INTO "car_classes" VALUES(33, 6);
INSERT INTO "car_classes" VALUES(34, 6);
INSERT INTO "car_classes" VALUES(35, 6);
INSERT INTO "car_classes" VALUES(36, 6);
INSERT INTO "car_classes" VALUES(37, 6);
INSERT INTO "car_classes" VALUES(38, 6);
INSERT INTO "car_classes" VALUES(39, 7);
INSERT INTO "car_classes" VALUES(40, 7);
INSERT INTO "car_classes" VALUES(11, 7);
INSERT INTO "car_classes" VALUES(12, 7);
INSERT INTO "car_classes" VALUES(14, 7);
INSERT INTO "car_classes" VALUES(16, 8);
INSERT INTO "car_classes" VALUES(41, 8);
INSERT INTO "car_classes" VALUES(42, 9);
INSERT INTO "car_classes" VALUES(43, 9);
INSERT INTO "car_classes" VALUES(44, 9);
INSERT INTO "car_classes" VALUES(45, 9);
INSERT INTO "car_classes" VALUES(46, 9);
INSERT INTO "car_classes" VALUES(47, 9);
INSERT INTO "car_classes" VALUES(48, 9);
INSERT INTO "car_classes" VALUES(49, 10);
INSERT INTO "car_classes" VALUES(50, 10);
INSERT INTO "car_classes" VALUES(51, 10);
INSERT INTO "car_classes" VALUES(52, 11);
INSERT INTO "car_classes" VALUES(53, 11);
INSERT INTO "car_classes" VALUES(54, 11);
INSERT INTO "car_classes" VALUES(55, 12);
INSERT INTO "car_classes" VALUES(56, 12);
INSERT INTO "car_classes" VALUES(57, 12);
INSERT INTO "car_classes" VALUES(58, 12);
INSERT INTO "car_classes" VALUES(59, 12);
INSERT INTO "car_classes" VALUES(60, 13);
INSERT INTO "car_classes" VALUES(61, 13);
INSERT INTO "car_classes" VALUES(62, 13);
INSERT INTO "car_classes" VALUES(63, 13);
INSERT INTO "car_classes" VALUES(64, 13);
INSERT INTO "car_classes" VALUES(65, 13);
INSERT INTO "car_classes" VALUES(66, 13);
INSERT INTO "car_classes" VALUES(67, 14);
INSERT INTO "car_classes" VALUES(68, 14);
INSERT INTO "car_classes" VALUES(69, 14);
INSERT INTO "car_classes" VALUES(70, 14);
INSERT INTO "car_classes" VALUES(71, 14);
INSERT INTO "car_classes" VALUES(72, 15);
INSERT INTO "car_classes" VALUES(73, 15);
INSERT INTO "car_classes" VALUES(74, 15);
INSERT INTO "car_classes" VALUES(75, 15);
INSERT INTO "car_classes" VALUES(76, 15);
INSERT INTO "car_classes" VALUES(77, 16);
INSERT INTO "car_classes" VALUES(78, 16);
INSERT INTO "car_classes" VALUES(79, 16);
INSERT INTO "car_classes" VALUES(80, 16);
INSERT INTO "car_classes" VALUES(81, 17);
INSERT INTO "car_classes" VALUES(82, 17);
INSERT INTO "car_classes" VALUES(83, 17);
INSERT INTO "car_classes" VALUES(84, 17);
INSERT INTO "car_classes" VALUES(85, 17);
INSERT INTO "car_classes" VALUES(86, 17);
INSERT INTO "car_classes" VALUES(87, 18);
INSERT INTO "car_classes" VALUES(88, 18);
INSERT INTO "car_classes" VALUES(89, 18);
INSERT INTO "car_classes" VALUES(90, 18);
INSERT INTO "car_classes" VALUES(91, 18);
INSERT INTO "car_classes" VALUES(92, 18);
INSERT INTO "car_classes" VALUES(93, 18);
INSERT INTO "car_classes" VALUES(94, 19);
INSERT INTO "car_classes" VALUES(95, 19);
INSERT INTO "car_classes" VALUES(96, 19);
INSERT INTO "car_classes" VALUES(97, 20);
INSERT INTO "car_classes" VALUES(98, 20);
INSERT INTO "car_classes" VALUES(99, 20);
INSERT INTO "runs" VALUES(1, '2026-12-09 23:03:23|orewa', '2026-12-09 23:03:23', 'Time Trial', 76, 51, 'Player 1', 'Partly Cloudy', 1, 353377, 0, NULL, 'PB', 353377, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(2, '2026-12-09 23:16:51|bergsoytjonn', '2026-12-09 23:16:51', 'Time Trial', 174, 51, 'Player 1', 'Partly Cloudy', 2, 325566, 7000, 21877, 'SB', 296660, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(3, '2026-12-09 23:44:09|vellavere', '2026-12-09 23:44:09', 'Time Trial', 126, 6, 'Player 1', 'Partly Cloudy', 2, 215543, 0, 15261, 'SB', 197208, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(4, '2026-12-09 23:48:26|vellavere', '2026-12-09 23:48:26', 'Time Trial', 126, 6, 'Player 1', 'Partly Cloudy', 2, 213981, 0, 13699, 'SB', 197208, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(5, '2026-12-09 23:52:42|vellavere', '2026-12-09 23:52:42', 'Time Trial', 126, 6, 'Player 1', 'Partly Cloudy', 3, 217596, 0, 17314, NULL, 196322, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(6, '2026-12-10 00:56:22|lakemikawa', '2026-12-10 00:56:22', 'Time Trial', 79, 6, 'Player 1', 'Partly Cloudy', 2, 947338, 47000, 153529, 'SB', 772483, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(7, '2026-12-10 01:17:56|rouske', '2026-12-10 01:17:56', 'Time Trial', 25, 6, 'Player 1', 'Partly Cloudy', 2, 1234008, 57000, 109990, 'SB', 1066510, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(8, '2026-12-10 21:58:05|mikolajki', '2026-12-10 21:58:05', 'Clubs', 109, 43, 'Player 1', NULL, 114, 367284, 0, 78762, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(9, '2026-12-10 22:15:03|labollenevesubiecoldeturini', '2026-12-10 22:15:03', 'Clubs', 201, 70, 'Player 1', NULL, 13, 590511, 0, 101887, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(10, '2026-12-10 22:20:52|lamairis', '2026-12-10 22:20:52', 'Clubs', 203, 70, 'Player 1', NULL, 12, 271369, 9000, 61514, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(11, '2026-12-10 22:36:08|peiracavalabollenevesubie', '2026-12-10 22:36:08', 'Clubs', 200, 70, 'Player 1', NULL, 11, 833908, 0, 145595, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(12, '2026-12-12 20:01:00|vellavere', '2026-12-12 20:01:00', 'Time Trial', 126, 6, NULL, 'Dry', NULL, 215287, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(13, '2026-12-12 20:02:00|vellavere', '2026-12-12 20:02:00', 'Time Trial', 126, 6, NULL, 'Dry', NULL, 215431, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(14, '2026-12-12 20:03:00|vellavere', '2026-12-12 20:03:00', 'Time Trial', 126, 6, NULL, 'Rain', NULL, 215375, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(15, '2026-12-12 20:04:00|vellavere', '2026-12-12 20:04:00', 'Time Trial', 126, 6, NULL, 'Dry', NULL, 220519, 5000, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(16, '2026-12-12 20:05:00|vellavere', '2026-12-12 20:05:00', 'Time Trial', 126, 6, NULL, 'Dry', NULL, 215663, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(17, '2026-12-12 20:06:00|vellavere', '2026-12-12 20:06:00', 'Time Trial', 126, 6, NULL, 'Rain', NULL, 215307, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(18, '2026-12-12 20:07:00|vellavere', '2026-12-12 20:07:00', 'Time Trial', 126, 6, NULL, 'Dry', NULL, 215551, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(19, '2026-12-12 20:08:00|vellavere', '2026-12-12 20:08:00', 'Time Trial', 126, 6, NULL, 'Dry', NULL, 215695, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(20, '2026-12-12 20:09:00|vellavere', '2026-12-12 20:09:00', 'Time Trial', 126, 6, NULL, 'Rain', NULL, 215639, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(21, '2026-12-12 21:01:00|vellavere', '2026-12-12 21:01:00', 'Time Trial', 126, 51, NULL, 'Dry', NULL, 213071, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(22, '2026-12-12 21:02:00|vellavere', '2026-12-12 21:02:00', 'Time Trial', 126, 51, NULL, 'Dry', NULL, 213195, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', 'テスト用のメモ(作り物)', 0, 'ps5');
INSERT INTO "runs" VALUES(23, '2026-12-12 21:03:00|vellavere', '2026-12-12 21:03:00', 'Time Trial', 126, 51, NULL, 'Dry', NULL, 213139, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(24, '2026-12-12 22:01:00|lakemikawa', '2026-12-12 22:01:00', 'Time Trial', 79, 6, NULL, 'Dry', NULL, 325944, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(25, '2026-12-12 22:02:00|lakemikawa', '2026-12-12 22:02:00', 'Time Trial', 79, 6, NULL, 'Dry', NULL, 325888, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(26, '2026-12-12 22:03:00|lakemikawa', '2026-12-12 22:03:00', 'Time Trial', 79, 6, NULL, 'Dry', NULL, 326032, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(27, '2026-12-12 22:04:00|lakemikawa', '2026-12-12 22:04:00', 'Time Trial', 79, 6, NULL, 'Dry', NULL, 325976, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(28, '2026-12-12 22:05:00|lakemikawa', '2026-12-12 22:05:00', 'Time Trial', 79, 6, NULL, 'Dry', NULL, 326120, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(29, '2026-12-12 22:06:00|lakemikawa', '2026-12-12 22:06:00', 'Time Trial', 79, 6, NULL, 'Dry', NULL, 325864, 0, NULL, NULL, NULL, 'OK', 0, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "runs" VALUES(30, '2026-12-12 23:00:00|orewa', '2026-12-12 23:00:00', 'Time Trial', 76, 51, NULL, 'Dry', NULL, 960000, 960000, NULL, NULL, NULL, 'スプリット無し', 1, NULL, NULL, 'screenshot', '', 0, 'ps5');
INSERT INTO "pacenotes" VALUES(126, 1, 0.18, 'R4 ⊕ L3');
INSERT INTO "pacenotes" VALUES(126, 2, 0.36, 'jct Rhp');
INSERT INTO "pacenotes" VALUES(126, 3, 0.54, 'Cr');
INSERT INTO "pacenotes" VALUES(126, 4, 0.72, 'L2 !');
INSERT INTO "pacenotes" VALUES(126, 5, 0.8999999999999999, 'Hp');
INSERT INTO "pacenotes" VALUES(126, 6, 1.08, 'R5');
INSERT INTO "pacenotes" VALUES(126, 7, 1.26, 'L4 blind');
INSERT INTO "pacenotes" VALUES(126, 8, 1.44, 'jct L3');
INSERT INTO "pacenotes" VALUES(126, 9, 1.6199999999999999, 'S');
INSERT INTO "pacenotes" VALUES(126, 10, 1.7999999999999998, 'R3 ⊖');
INSERT INTO "pacenotes" VALUES(126, 11, 1.98, 'R4 ⊕ L3');
INSERT INTO "pacenotes" VALUES(126, 12, 2.16, 'jct Rhp');
INSERT INTO "pacenotes" VALUES(126, 13, 2.34, 'Cr');
INSERT INTO "pacenotes" VALUES(126, 14, 2.52, 'L2 !');
INSERT INTO "pacenotes" VALUES(126, 15, 2.6999999999999997, 'Hp');
INSERT INTO "pacenotes" VALUES(126, 16, 2.88, 'R5');
INSERT INTO "pacenotes" VALUES(126, 17, 3.06, 'L4 blind');
INSERT INTO "pacenotes" VALUES(126, 18, 3.2399999999999998, 'jct L3');
INSERT INTO "pacenotes" VALUES(126, 19, 3.42, 'S');
INSERT INTO "pacenotes" VALUES(126, 20, 3.5999999999999996, 'R3 ⊖');
INSERT INTO "pacenotes" VALUES(126, 21, 3.78, 'R4 ⊕ L3');
INSERT INTO "pacenotes" VALUES(126, 22, 3.96, 'jct Rhp');
INSERT INTO "pacenotes" VALUES(126, 23, 4.14, 'Cr');
INSERT INTO "pacenotes" VALUES(126, 24, 4.32, 'L2 !');
INSERT INTO "pacenotes" VALUES(126, 25, 4.5, 'Hp');
INSERT INTO "pacenotes" VALUES(126, 26, 4.68, 'R5');
INSERT INTO "pacenotes" VALUES(126, 27, 4.859999999999999, 'L4 blind');
INSERT INTO "pacenotes" VALUES(126, 28, 5.04, 'jct L3');
INSERT INTO "pacenotes" VALUES(126, 29, 5.22, 'S');
INSERT INTO "pacenotes" VALUES(126, 30, 5.3999999999999995, 'R3 ⊖');
INSERT INTO "pacenotes" VALUES(79, 1, 0.18, 'R4 ⊕ L3');
INSERT INTO "pacenotes" VALUES(79, 2, 0.36, 'jct Rhp');
INSERT INTO "pacenotes" VALUES(79, 3, 0.54, 'Cr');
INSERT INTO "pacenotes" VALUES(79, 4, 0.72, 'L2 !');
INSERT INTO "pacenotes" VALUES(79, 5, 0.8999999999999999, 'Hp');
INSERT INTO "pacenotes" VALUES(79, 6, 1.08, 'R5');
INSERT INTO "pacenotes" VALUES(79, 7, 1.26, 'L4 blind');
INSERT INTO "pacenotes" VALUES(79, 8, 1.44, 'jct L3');
INSERT INTO "pacenotes" VALUES(79, 9, 1.6199999999999999, 'S');
INSERT INTO "pacenotes" VALUES(79, 10, 1.7999999999999998, 'R3 ⊖');
INSERT INTO "pacenotes" VALUES(79, 11, 1.98, 'R4 ⊕ L3');
INSERT INTO "pacenotes" VALUES(79, 12, 2.16, 'jct Rhp');
INSERT INTO "pacenotes" VALUES(79, 13, 2.34, 'Cr');
INSERT INTO "pacenotes" VALUES(79, 14, 2.52, 'L2 !');
INSERT INTO "pacenotes" VALUES(79, 15, 2.6999999999999997, 'Hp');
INSERT INTO "pacenotes" VALUES(79, 16, 2.88, 'R5');
INSERT INTO "pacenotes" VALUES(79, 17, 3.06, 'L4 blind');
INSERT INTO "pacenotes" VALUES(79, 18, 3.2399999999999998, 'jct L3');
INSERT INTO "pacenotes" VALUES(79, 19, 3.42, 'S');
INSERT INTO "pacenotes" VALUES(79, 20, 3.5999999999999996, 'R3 ⊖');
INSERT INTO "pacenotes" VALUES(79, 21, 3.78, 'R4 ⊕ L3');
INSERT INTO "pacenotes" VALUES(79, 22, 3.96, 'jct Rhp');
INSERT INTO "pacenotes" VALUES(79, 23, 4.14, 'Cr');
INSERT INTO "pacenotes" VALUES(79, 24, 4.32, 'L2 !');
INSERT INTO "pacenotes" VALUES(79, 25, 4.5, 'Hp');
INSERT INTO "pacenotes" VALUES(79, 26, 4.68, 'R5');
INSERT INTO "pacenotes" VALUES(79, 27, 4.859999999999999, 'L4 blind');
INSERT INTO "pacenotes" VALUES(79, 28, 5.04, 'jct L3');
INSERT INTO "pacenotes" VALUES(79, 29, 5.22, 'S');
INSERT INTO "pacenotes" VALUES(79, 30, 5.3999999999999995, 'R3 ⊖');
INSERT INTO "splits" VALUES(1, 1, 85768);
INSERT INTO "splits" VALUES(1, 2, 78181);
INSERT INTO "splits" VALUES(1, 3, 96982);
INSERT INTO "splits" VALUES(1, 4, 92446);
INSERT INTO "splits" VALUES(2, 1, 107935);
INSERT INTO "splits" VALUES(2, 2, 68045);
INSERT INTO "splits" VALUES(2, 3, 81220);
INSERT INTO "splits" VALUES(2, 4, 68366);
INSERT INTO "splits" VALUES(3, 1, 71868);
INSERT INTO "splits" VALUES(3, 2, 48201);
INSERT INTO "splits" VALUES(3, 3, 43421);
INSERT INTO "splits" VALUES(3, 4, 52053);
INSERT INTO "splits" VALUES(4, 1, 66955);
INSERT INTO "splits" VALUES(4, 2, 46274);
INSERT INTO "splits" VALUES(4, 3, 47409);
INSERT INTO "splits" VALUES(4, 4, 53343);
INSERT INTO "splits" VALUES(5, 1, 68664);
INSERT INTO "splits" VALUES(5, 2, 56117);
INSERT INTO "splits" VALUES(5, 3, 42535);
INSERT INTO "splits" VALUES(5, 4, 50280);
INSERT INTO "splits" VALUES(6, 1, 117553);
INSERT INTO "splits" VALUES(6, 2, 161065);
INSERT INTO "splits" VALUES(6, 3, 122100);
INSERT INTO "splits" VALUES(6, 4, 125239);
INSERT INTO "splits" VALUES(6, 5, 121255);
INSERT INTO "splits" VALUES(6, 6, 117404);
INSERT INTO "splits" VALUES(6, 7, 100903);
INSERT INTO "splits" VALUES(6, 8, 81819);
INSERT INTO "splits" VALUES(7, 1, 65946);
INSERT INTO "splits" VALUES(7, 2, 68858);
INSERT INTO "splits" VALUES(7, 3, 66367);
INSERT INTO "splits" VALUES(7, 4, 85654);
INSERT INTO "splits" VALUES(7, 5, 59796);
INSERT INTO "splits" VALUES(7, 6, 55710);
INSERT INTO "splits" VALUES(7, 7, 63188);
INSERT INTO "splits" VALUES(7, 8, 66547);
INSERT INTO "splits" VALUES(7, 9, 70783);
INSERT INTO "splits" VALUES(7, 10, 112303);
INSERT INTO "splits" VALUES(7, 11, 70493);
INSERT INTO "splits" VALUES(7, 12, 85854);
INSERT INTO "splits" VALUES(7, 13, 88903);
INSERT INTO "splits" VALUES(7, 14, 84373);
INSERT INTO "splits" VALUES(7, 15, 71506);
INSERT INTO "splits" VALUES(7, 16, 117727);
INSERT INTO "splits" VALUES(8, 1, 95280);
INSERT INTO "splits" VALUES(8, 2, 86798);
INSERT INTO "splits" VALUES(8, 3, 89339);
INSERT INTO "splits" VALUES(8, 4, 95867);
INSERT INTO "splits" VALUES(9, 1, 143744);
INSERT INTO "splits" VALUES(9, 2, 157809);
INSERT INTO "splits" VALUES(9, 3, 142475);
INSERT INTO "splits" VALUES(9, 4, 146483);
INSERT INTO "splits" VALUES(10, 1, 71951);
INSERT INTO "splits" VALUES(10, 2, 79922);
INSERT INTO "splits" VALUES(10, 3, 56960);
INSERT INTO "splits" VALUES(10, 4, 62536);
INSERT INTO "splits" VALUES(11, 1, 74067);
INSERT INTO "splits" VALUES(11, 2, 101226);
INSERT INTO "splits" VALUES(11, 3, 108027);
INSERT INTO "splits" VALUES(11, 4, 113592);
INSERT INTO "splits" VALUES(11, 5, 104418);
INSERT INTO "splits" VALUES(11, 6, 99120);
INSERT INTO "splits" VALUES(11, 7, 123702);
INSERT INTO "splits" VALUES(11, 8, 109756);
INSERT INTO "splits" VALUES(12, 1, 71705);
INSERT INTO "splits" VALUES(12, 2, 48104);
INSERT INTO "splits" VALUES(12, 3, 43390);
INSERT INTO "splits" VALUES(12, 4, 52088);
INSERT INTO "splits" VALUES(13, 1, 71742);
INSERT INTO "splits" VALUES(13, 2, 48157);
INSERT INTO "splits" VALUES(13, 3, 43459);
INSERT INTO "splits" VALUES(13, 4, 52073);
INSERT INTO "splits" VALUES(14, 1, 71779);
INSERT INTO "splits" VALUES(14, 2, 48210);
INSERT INTO "splits" VALUES(14, 3, 43328);
INSERT INTO "splits" VALUES(14, 4, 52058);
INSERT INTO "splits" VALUES(15, 1, 71816);
INSERT INTO "splits" VALUES(15, 2, 48263);
INSERT INTO "splits" VALUES(15, 3, 43397);
INSERT INTO "splits" VALUES(15, 4, 57043);
INSERT INTO "splits" VALUES(16, 1, 71853);
INSERT INTO "splits" VALUES(16, 2, 48316);
INSERT INTO "splits" VALUES(16, 3, 43466);
INSERT INTO "splits" VALUES(16, 4, 52028);
INSERT INTO "splits" VALUES(17, 1, 71890);
INSERT INTO "splits" VALUES(17, 2, 48069);
INSERT INTO "splits" VALUES(17, 3, 43335);
INSERT INTO "splits" VALUES(17, 4, 52013);
INSERT INTO "splits" VALUES(18, 1, 71927);
INSERT INTO "splits" VALUES(18, 2, 48122);
INSERT INTO "splits" VALUES(18, 3, 43404);
INSERT INTO "splits" VALUES(18, 4, 52098);
INSERT INTO "splits" VALUES(19, 1, 71964);
INSERT INTO "splits" VALUES(19, 2, 48175);
INSERT INTO "splits" VALUES(19, 3, 43473);
INSERT INTO "splits" VALUES(19, 4, 52083);
INSERT INTO "splits" VALUES(20, 1, 72001);
INSERT INTO "splits" VALUES(20, 2, 48228);
INSERT INTO "splits" VALUES(20, 3, 43342);
INSERT INTO "splits" VALUES(20, 4, 52068);
INSERT INTO "splits" VALUES(21, 1, 70429);
INSERT INTO "splits" VALUES(21, 2, 47183);
INSERT INTO "splits" VALUES(21, 3, 44084);
INSERT INTO "splits" VALUES(21, 4, 51375);
INSERT INTO "splits" VALUES(22, 1, 70466);
INSERT INTO "splits" VALUES(22, 2, 47236);
INSERT INTO "splits" VALUES(22, 3, 44153);
INSERT INTO "splits" VALUES(22, 4, 51340);
INSERT INTO "splits" VALUES(23, 1, 70503);
INSERT INTO "splits" VALUES(23, 2, 47289);
INSERT INTO "splits" VALUES(23, 3, 44042);
INSERT INTO "splits" VALUES(23, 4, 51305);
INSERT INTO "splits" VALUES(24, 1, 40937);
INSERT INTO "splits" VALUES(24, 2, 37953);
INSERT INTO "splits" VALUES(24, 3, 44969);
INSERT INTO "splits" VALUES(24, 4, 39985);
INSERT INTO "splits" VALUES(24, 5, 39001);
INSERT INTO "splits" VALUES(24, 6, 42017);
INSERT INTO "splits" VALUES(24, 7, 37033);
INSERT INTO "splits" VALUES(24, 8, 44049);
INSERT INTO "splits" VALUES(25, 1, 40974);
INSERT INTO "splits" VALUES(25, 2, 38006);
INSERT INTO "splits" VALUES(25, 3, 45038);
INSERT INTO "splits" VALUES(25, 4, 40070);
INSERT INTO "splits" VALUES(25, 5, 38902);
INSERT INTO "splits" VALUES(25, 6, 41934);
INSERT INTO "splits" VALUES(25, 7, 36966);
INSERT INTO "splits" VALUES(25, 8, 43998);
INSERT INTO "splits" VALUES(26, 1, 41011);
INSERT INTO "splits" VALUES(26, 2, 38059);
INSERT INTO "splits" VALUES(26, 3, 44907);
INSERT INTO "splits" VALUES(26, 4, 39955);
INSERT INTO "splits" VALUES(26, 5, 39003);
INSERT INTO "splits" VALUES(26, 6, 42051);
INSERT INTO "splits" VALUES(26, 7, 37099);
INSERT INTO "splits" VALUES(26, 8, 43947);
INSERT INTO "splits" VALUES(27, 1, 41048);
INSERT INTO "splits" VALUES(27, 2, 37912);
INSERT INTO "splits" VALUES(27, 3, 44976);
INSERT INTO "splits" VALUES(27, 4, 40040);
INSERT INTO "splits" VALUES(27, 5, 38904);
INSERT INTO "splits" VALUES(27, 6, 41968);
INSERT INTO "splits" VALUES(27, 7, 37032);
INSERT INTO "splits" VALUES(27, 8, 44096);
INSERT INTO "splits" VALUES(28, 1, 41085);
INSERT INTO "splits" VALUES(28, 2, 37965);
INSERT INTO "splits" VALUES(28, 3, 45045);
INSERT INTO "splits" VALUES(28, 4, 39925);
INSERT INTO "splits" VALUES(28, 5, 39005);
INSERT INTO "splits" VALUES(28, 6, 42085);
INSERT INTO "splits" VALUES(28, 7, 36965);
INSERT INTO "splits" VALUES(28, 8, 44045);
INSERT INTO "splits" VALUES(29, 1, 40922);
INSERT INTO "splits" VALUES(29, 2, 38018);
INSERT INTO "splits" VALUES(29, 3, 44914);
INSERT INTO "splits" VALUES(29, 4, 40010);
INSERT INTO "splits" VALUES(29, 5, 38906);
INSERT INTO "splits" VALUES(29, 6, 42002);
INSERT INTO "splits" VALUES(29, 7, 37098);
INSERT INTO "splits" VALUES(29, 8, 43994);
INSERT INTO "shots" VALUES(1, 'EA SPORTS™ WRC_20261209230323.png');
INSERT INTO "shots" VALUES(1, 'EA SPORTS™ WRC_20261209230335.png');
INSERT INTO "shots" VALUES(2, 'EA SPORTS™ WRC_20261209231651.png');
INSERT INTO "shots" VALUES(2, 'EA SPORTS™ WRC_20261209231656.png');
INSERT INTO "shots" VALUES(3, 'EA SPORTS™ WRC_20261209234409.png');
INSERT INTO "shots" VALUES(3, 'EA SPORTS™ WRC_20261209234416.png');
INSERT INTO "shots" VALUES(4, 'EA SPORTS™ WRC_20261209234826.png');
INSERT INTO "shots" VALUES(4, 'EA SPORTS™ WRC_20261209234827.png');
INSERT INTO "shots" VALUES(4, 'EA SPORTS™ WRC_20261209234831.png');
INSERT INTO "shots" VALUES(5, 'EA SPORTS™ WRC_20261209235242.png');
INSERT INTO "shots" VALUES(5, 'EA SPORTS™ WRC_20261209235243.png');
INSERT INTO "shots" VALUES(5, 'EA SPORTS™ WRC_20261209235247.png');
INSERT INTO "shots" VALUES(6, 'EA SPORTS™ WRC_20261210005622.png');
INSERT INTO "shots" VALUES(6, 'EA SPORTS™ WRC_20261210005627.png');
INSERT INTO "shots" VALUES(6, 'EA SPORTS™ WRC_20261210005632.png');
INSERT INTO "shots" VALUES(7, 'EA SPORTS™ WRC_20261210011756.png');
INSERT INTO "shots" VALUES(7, 'EA SPORTS™ WRC_20261210011801.png');
INSERT INTO "shots" VALUES(7, 'EA SPORTS™ WRC_20261210011806.png');
INSERT INTO "shots" VALUES(7, 'EA SPORTS™ WRC_20261210011810.png');
INSERT INTO "shots" VALUES(7, 'EA SPORTS™ WRC_20261210011815.png');
INSERT INTO "shots" VALUES(8, 'EA SPORTS™ WRC_20261210215805.png');
INSERT INTO "shots" VALUES(8, 'EA SPORTS™ WRC_20261210215816.png');
INSERT INTO "shots" VALUES(9, 'EA SPORTS™ WRC_20261210221503.png');
INSERT INTO "shots" VALUES(9, 'EA SPORTS™ WRC_20261210221508.png');
INSERT INTO "shots" VALUES(10, 'EA SPORTS™ WRC_20261210222052.png');
INSERT INTO "shots" VALUES(10, 'EA SPORTS™ WRC_20261210222059.png');
INSERT INTO "shots" VALUES(11, 'EA SPORTS™ WRC_20261210223608.png');
INSERT INTO "shots" VALUES(11, 'EA SPORTS™ WRC_20261210223614.png');
INSERT INTO "shots" VALUES(11, 'EA SPORTS™ WRC_20261210223619.png');
INSERT INTO "meta" VALUES('schema', 'd11e8edb5062fa8f83335f57b15cb5921163f1c6');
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
    CASE WHEN r.retired THEN NULL ELSE r.time_ms / 1000.0 END AS time_sec,
    r.retired,
    (CASE WHEN r.penalty_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(r.penalty_ms) / 60000, abs(r.penalty_ms) / 1000 % 60, abs(r.penalty_ms) % 1000) END) AS penalty,
    (CASE WHEN r.diff_ms IS NULL THEN NULL ELSE (CASE WHEN r.diff_ms < 0 THEN '-' ELSE '+' END || printf('%02d:%02d.%03d', abs(r.diff_ms) / 60000, abs(r.diff_ms) / 1000 % 60, abs(r.diff_ms) % 1000)) END) AS diff, r.mark,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 1) AS split1,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 2) AS split2,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 3) AS split3,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 4) AS split4,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 5) AS split5,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 6) AS split6,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 7) AS split7,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 8) AS split8,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 9) AS split9,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 10) AS split10,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 11) AS split11,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 12) AS split12,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 13) AS split13,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 14) AS split14,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 15) AS split15,
    (SELECT (CASE WHEN time_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(time_ms) / 60000, abs(time_ms) / 1000 % 60, abs(time_ms) % 1000) END) FROM splits WHERE run_id = r.id AND n = 16) AS split16,
    (CASE WHEN r.theoretical_best_ms IS NULL THEN NULL ELSE printf('%02d:%02d.%03d', abs(r.theoretical_best_ms) / 60000, abs(r.theoretical_best_ms) / 1000 % 60, abs(r.theoretical_best_ms) % 1000) END) AS theoretical_best,
    r.check_status AS "check", r.driver,
    (SELECT group_concat(filename, ' ') FROM (SELECT filename FROM shots WHERE run_id = r.id ORDER BY filename)) AS shots,
    r.tcs, r.abs, r.origin,
    r.memo, r.stale,
    r.stage_id, r.car_id, r.source
FROM runs r
JOIN stages s ON s.id = r.stage_id
LEFT JOIN rallies ra ON ra.id = s.rally_id
LEFT JOIN cars c ON c.id = r.car_id;
COMMIT;
PRAGMA user_version = 6;
