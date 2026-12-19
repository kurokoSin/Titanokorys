//! スクショの読み取り結果を 1 走 1 行にまとめる(Python 版 wrc_log.py の collect_vehicles / build_runs と、
//! その補助の fill / same_car / find_same_run / find_recent_run / check_run。db.py の is_retired を含む)。

use std::collections::BTreeMap;

use chrono::{NaiveDateTime, TimeDelta};

use crate::cars::{lookup_car, vehicle_car_name, CarEntry};
use crate::charts::stats::py_sum;
use crate::i18n::Tr;
use crate::notice::Notice;
use crate::screens::results::{parse_results, ResultRow};
use crate::screens::service::{parse_loading, parse_service, py_title, Service};
use crate::screens::stages::{parse_stages, StageCard};
use crate::screens::vehicle::{parse_vehicle, Vehicle};
use crate::screens::{classify, is_dnf, sec_to_time, time_to_sec, Kind};
use crate::shot::{Shot, Source};
use crate::text::{norm_key, to_ms};

/// スプリット画面を、この時間内の同じステージ・車の走行に付け足す(Python 版 SPLIT_ATTACH_MINUTES)。
pub const SPLIT_ATTACH_MINUTES: i64 = 30;

/// 車両選択画面の諸元の項目(Python 版 SPEC_KEYS)。
pub const SPEC_KEYS: [&str; 7] =
    ["manufacturer", "year", "drivetrain", "power_bhp", "engine_cc", "cylinders", "weight_kg"];

/// 走行 1 件(Python 版の run の dict)。項目が無いものは ""(Python の None と同じ扱い)。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    pub taken_at: String,
    pub shots: Vec<String>,
    pub mode: String,
    pub stage: String,
    pub weather: String,
    /// 路面のコンディション(Dry / Wet / Snow)。サービスエリアか STAGES 画面のアイコンから。Python 版には無い。
    pub surface_condition: String,
    /// Time of Day(Dawn … Night)。Clubs / QUICK PLAY の STAGES 画面のカードから。Python 版には無い。
    pub time_of_day: String,
    pub car: String,
    pub driver: String,
    pub time: String,
    pub pos: String,
    pub penalty: String,
    pub diff: String,
    pub mark: String,
    pub theoretical_best: String,
    /// 区間番号 → 'mm:ss.mmm'(Python 版の split1, split2, …)。
    pub splits: BTreeMap<u32, String>,
    pub surface: String,
    pub distance_km: String,
    pub elevation_m: String,
    pub rally: String,
    pub manufacturer: String,
    pub year: String,
    pub drivetrain: String,
    pub power_bhp: String,
    pub engine_cc: String,
    pub cylinders: String,
    pub weight_kg: String,
    pub car_class: String,
    pub retired: bool,
    pub check: String,
    /// その走行のスクショのどれかが PC 版なら Pc。
    pub source: Source,
}

impl Run {
    /// Python 版のキー名('stage', 'split3' など)で値を返す。空なら None。retired は "1" / "0"。
    pub fn field(&self, key: &str) -> Option<String> {
        let value: &str = match key {
            "taken_at" => &self.taken_at,
            "mode" => &self.mode,
            "stage" => &self.stage,
            "weather" => &self.weather,
            "surface_condition" => &self.surface_condition,
            "time_of_day" => &self.time_of_day,
            "car" => &self.car,
            "driver" => &self.driver,
            "time" => &self.time,
            "pos" => &self.pos,
            "penalty" => &self.penalty,
            "diff" => &self.diff,
            "mark" => &self.mark,
            "theoretical_best" => &self.theoretical_best,
            "surface" => &self.surface,
            "distance_km" => &self.distance_km,
            "elevation_m" => &self.elevation_m,
            "rally" => &self.rally,
            "manufacturer" => &self.manufacturer,
            "year" => &self.year,
            "drivetrain" => &self.drivetrain,
            "power_bhp" => &self.power_bhp,
            "engine_cc" => &self.engine_cc,
            "cylinders" => &self.cylinders,
            "weight_kg" => &self.weight_kg,
            "car_class" => &self.car_class,
            "retired" => return Some(if self.retired { "1" } else { "0" }.to_string()),
            "check" => &self.check,
            _ => {
                let n = split_no(key)?;
                return self.splits.get(&n).cloned();
            }
        };
        (!value.is_empty()).then(|| value.to_string())
    }
}

/// 車の諸元(Python 版 collect_vehicles の 1 台分)。項目が無いものは ""。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VehicleSpec {
    pub car: String,
    pub manufacturer: String,
    pub year: String,
    pub drivetrain: String,
    pub power_bhp: String,
    pub engine_cc: String,
    pub cylinders: String,
    pub weight_kg: String,
}

impl VehicleSpec {
    /// 'car' と諸元のキー名で値を返す。空なら None。
    pub fn field(&self, key: &str) -> Option<String> {
        let value = match key {
            "car" => &self.car,
            "manufacturer" => &self.manufacturer,
            "year" => &self.year,
            "drivetrain" => &self.drivetrain,
            "power_bhp" => &self.power_bhp,
            "engine_cc" => &self.engine_cc,
            "cylinders" => &self.cylinders,
            "weight_kg" => &self.weight_kg,
            _ => return None,
        };
        (!value.is_empty()).then(|| value.clone())
    }

    fn slot(&mut self, key: &str) -> Option<&mut String> {
        Some(match key {
            "manufacturer" => &mut self.manufacturer,
            "year" => &mut self.year,
            "drivetrain" => &mut self.drivetrain,
            "power_bhp" => &mut self.power_bhp,
            "engine_cc" => &mut self.engine_cc,
            "cylinders" => &mut self.cylinders,
            "weight_kg" => &mut self.weight_kg,
            _ => return None,
        })
    }
}

/// 組み立て中の走行。Python 版の run と、その最後のスクショの撮影時刻(_last)。
struct Work {
    run: Run,
    last: NaiveDateTime,
}

/// STAGES 画面のカードを、この時間内に撮った同じステージの走行に使う。
pub const CARD_ATTACH_HOURS: i64 = 12;
/// 同じイベントの STAGES 画面を送りながら撮った枚(一番新しい枚からこの時間内)をまとめて見る。
const CARD_BROWSE_MINUTES: i64 = 15;

/// 走行より前に撮った STAGES 画面の、同じステージのカードから、空の天気・路面のコンディション・Time of Day を埋める。
/// 使うのは、そのステージのカードがある一番新しい STAGES 画面と、その前 15 分以内に撮った枚(同じイベントを
/// 送りながら撮ったもの)。同じステージのカードが何枚かあって値が食い違う項目(同じコースを何度も走る
/// QUICK PLAY のイベントなど)は、どれか決められないので埋めない。
fn fill_from_cards(run: &mut Run, cards: &[(NaiveDateTime, StageCard)]) {
    let Ok(at) = NaiveDateTime::parse_from_str(&run.taken_at, "%Y-%m-%d %H:%M:%S") else { return };
    let key = norm_key(&run.stage);
    if key.is_empty() {
        return;
    }
    let same: Vec<&(NaiveDateTime, StageCard)> = cards
        .iter()
        .filter(|(t, c)| *t <= at && at - *t <= TimeDelta::hours(CARD_ATTACH_HOURS) && norm_key(&c.stage) == key)
        .collect();
    let Some(latest) = same.iter().map(|(t, _)| *t).max() else { return };
    // 同じカード(番号)を何枚にも撮っていれば、新しいほうを 1 枚だけ
    let mut by_no: BTreeMap<Option<u32>, &StageCard> = BTreeMap::new();
    let mut unnumbered: Vec<&StageCard> = Vec::new();
    for (_, c) in same.iter().filter(|(t, _)| latest - *t <= TimeDelta::minutes(CARD_BROWSE_MINUTES)) {
        match c.no {
            Some(_) => {
                by_no.insert(c.no, c);
            }
            None => unnumbered.push(c),
        }
    }
    let group: Vec<&StageCard> = by_no.into_values().chain(unnumbered).collect();
    let agreed = |get: fn(&StageCard) -> Option<&String>| -> String {
        let mut values: Vec<&String> = group.iter().filter_map(|c| get(c)).collect();
        values.sort();
        values.dedup();
        match values.as_slice() {
            [one] => one.to_string(),
            _ => String::new(),
        }
    };
    fill(&mut run.weather, &agreed(|c| c.weather.as_ref()));
    fill(&mut run.surface_condition, &agreed(|c| c.condition.as_ref()));
    fill(&mut run.time_of_day, &agreed(|c| c.time_of_day.as_ref()));
}

/// 空の項目だけ埋める(Python 版 fill。先に読めた値を優先する)。
fn fill(slot: &mut String, value: &str) {
    if slot.is_empty() && !value.is_empty() {
        slot.push_str(value);
    }
}

fn opt(v: &Option<String>) -> &str {
    v.as_deref().unwrap_or("")
}

/// 'split3' → 3。区間の項目でなければ None。
fn split_no(key: &str) -> Option<u32> {
    key.strip_prefix("split")
        .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))?
        .parse()
        .ok()
}

/// 撮影時刻の順(同じ時刻ならファイル名の順)。reverse なら逆順(Python の sorted(reverse=True) と同じ。同順は元の順を保つ)。
fn sorted_shots(shots: &[Shot], reverse: bool) -> Vec<&Shot> {
    let mut v: Vec<&Shot> = shots.iter().collect();
    v.sort_by(|a, b| {
        let ord = (a.taken_at, &a.name).cmp(&(b.taken_at, &b.name));
        if reverse {
            ord.reverse()
        } else {
            ord
        }
    });
    v
}

/// 車両選択画面の諸元から値を取り出す(空なら "")。
fn vehicle_value<'a>(v: &'a Vehicle, key: &str) -> &'a str {
    match key {
        "manufacturer" => opt(&v.manufacturer),
        "year" => opt(&v.year),
        "drivetrain" => opt(&v.drivetrain),
        "power_bhp" => opt(&v.power_bhp),
        "engine_cc" => opt(&v.engine_cc),
        "cylinders" => opt(&v.cylinders),
        "weight_kg" => opt(&v.weight_kg),
        _ => "",
    }
}

/// 車両選択画面のスクショから、車ごとの諸元を集める(Python 版 collect_vehicles)。
/// 同じ車が何枚もあれば、新しい画像の値を優先し、読めなかった項目だけ古い画像で補う。
/// 車名は cars.csv の正式名にそろえる。表に無い車は注意を返し、諸元は使わない。
pub fn collect_vehicles(shots: &[Shot], car_table: &[CarEntry]) -> (Vec<VehicleSpec>, Vec<Notice>) {
    let mut cars: Vec<VehicleSpec> = Vec::new();
    let mut warnings = Vec::new();
    for shot in sorted_shots(shots, true) {
        if classify(shot) != Kind::Vehicle {
            continue;
        }
        let v = parse_vehicle(shot);
        let name = vehicle_car_name(&v, car_table);
        if name.is_empty() {
            // 車名が読めなかったときは「(読めず)」、読めたときは読んだ車名を注意に入れる
            let car = if v.car_names.is_empty() {
                Notice::new("car-unread", &[])
            } else {
                let full = v.car_names.iter().map(|c| format!("{} {c}", opt(&v.manufacturer))).collect::<Vec<_>>().join(" / ");
                Notice::new("notice-raw", &[("error", full.as_str())])
            };
            warnings.push(Notice::new("notice-car-spec", &[("name", shot.name.as_str())]).with("car", car));
            continue;
        }
        let idx = match cars.iter().position(|c| c.car == name) {
            Some(i) => i,
            None => {
                cars.push(VehicleSpec { car: name, ..VehicleSpec::default() });
                cars.len() - 1
            }
        };
        let spec = &mut cars[idx];
        for key in SPEC_KEYS {
            if let Some(slot) = spec.slot(key) {
                fill(slot, vehicle_value(&v, key));
            }
        }
    }
    (cars, warnings)
}

/// スクショを撮影時刻の順に読み、1 走 1 行にまとめる(Python 版 build_runs)。
/// 戻り値は (走行, 注意)。注意は、1 走にまとめられなかったスクショや読めなかった項目について。
pub fn build_runs(shots: &[Shot], car_table: &[CarEntry]) -> (Vec<Run>, Vec<Notice>) {
    let mut works: Vec<Work> = Vec::new();
    let mut warnings = Vec::new();
    let mut vehicle = Vehicle::default();
    let mut service = Service::default();
    let mut cards: Vec<(NaiveDateTime, StageCard)> = Vec::new();
    for shot in sorted_shots(shots, false) {
        match classify(shot) {
            Kind::Vehicle => vehicle = parse_vehicle(shot),
            Kind::Service => service = parse_service(shot),
            Kind::Stages => cards.extend(parse_stages(shot).into_iter().map(|c| (shot.taken_at, c))),
            Kind::Loading => {
                // Python 版の service = {**service, **parse_loading(shot)}: ローディングの rally を足す
                if let Some(rally) = parse_loading(shot) {
                    service.rally = Some(rally);
                }
            }
            kind @ (Kind::Standings | Kind::Splits) => {
                add_result(&mut works, &mut warnings, shot, kind, &service, &vehicle);
            }
            _ => {}
        }
    }

    let mut runs = Vec::with_capacity(works.len());
    for work in works {
        let mut run = work.run;
        fill_from_cards(&mut run, &cards);
        // STANDINGS を撮っていない: スプリットの合計をタイムにする
        let from_splits = run.time.is_empty();
        if from_splits {
            let total = py_sum(run.splits.values().map(|t| time_to_sec(t).unwrap_or(0.0)));
            run.time = sec_to_time(total);
        }
        let (canonical, class) = lookup_car(&run.car, car_table);
        run.car_class = class;
        if !canonical.is_empty() {
            run.car = canonical;
        }
        if !run.car.is_empty() && run.car_class.is_empty() {
            warnings.push(Notice::new("notice-class", &[("car", run.car.as_str())]));
        }
        run.retired = is_retired(&run);
        run.check = check_run(&run, from_splits);
        runs.push(run);
    }
    (runs, warnings)
}

/// 結果画面 1 枚を、既存の走行に足すか新しい走行にする(Python 版 build_runs の results の部分)。
fn add_result(
    works: &mut Vec<Work>,
    warnings: &mut Vec<Notice>,
    shot: &Shot,
    kind: Kind,
    service: &Service,
    vehicle: &Vehicle,
) {
    let res = parse_results(shot, service.stage.as_deref());
    let mut hl: Vec<&ResultRow> = res.rows.iter().filter(|r| r.highlight).collect();
    if hl.is_empty() && res.rows.len() == 1 {
        hl = res.rows.iter().collect();
    }
    if hl.len() != 1 {
        warnings.push(Notice::new("notice-run-row", &[("name", shot.name.as_str()), ("n", hl.len().to_string().as_str())]));
        return;
    }
    let row = hl[0];
    let splits: BTreeMap<u32, String> = row
        .values
        .iter()
        .filter_map(|(k, v)| Some((split_no(k)?, v.clone())))
        .filter(|(_, v)| !v.is_empty())
        .collect();
    let car = row.car.as_str();
    let total = row.values.get("time").cloned().unwrap_or_default();

    let found = if kind == Kind::Standings {
        if total.is_empty() {
            warnings.push(Notice::new("notice-time", &[("name", shot.name.as_str())]));
            return;
        }
        find_same_run(works, &res.stage, car, &total)
            .or_else(|| find_recent_run(works, &res.stage, car, shot.taken_at, true, None))
    } else {
        // スプリットはページ(1-4, 5-8, ...)ごとに撮るので、合計タイムでは照合できない。
        // 直前に記録した同じステージ・同じ車の走行に付け足す。
        find_recent_run(works, &res.stage, car, shot.taken_at, false, Some(&splits))
    };
    let idx = match found {
        Some(i) => i,
        None => {
            works.push(Work {
                run: Run { taken_at: shot.taken_at.format("%Y-%m-%d %H:%M:%S").to_string(), ..Run::default() },
                last: shot.taken_at,
            });
            works.len() - 1
        }
    };

    let w = &mut works[idx];
    w.run.shots.push(shot.name.clone());
    w.last = shot.taken_at;
    if shot.source == Source::Pc {
        w.run.source = Source::Pc;
    }
    let run = &mut w.run;
    fill(&mut run.mode, &py_title(&res.mode));
    fill(&mut run.stage, &res.stage);
    fill(&mut run.weather, &res.weather);
    fill(&mut run.car, car);
    fill(&mut run.driver, &row.driver);
    if kind == Kind::Standings {
        run.time = total;
        let value = |k: &str| row.values.get(k).map_or("", String::as_str);
        fill(&mut run.pos, &row.pos);
        fill(&mut run.penalty, value("penalty"));
        fill(&mut run.diff, value("diff"));
        fill(&mut run.mark, &row.mark);
        fill(&mut run.theoretical_best, res.theoretical.get("time").map_or("", String::as_str));
    } else {
        fill_splits(&mut run.splits, &splits);
        fill(&mut run.mark, &row.mark);
    }
    if norm_key(service.stage.as_deref().unwrap_or("")) == norm_key(&res.stage) {
        fill(&mut run.surface, &service.surface);
        fill(&mut run.distance_km, opt(&service.distance_km));
        fill(&mut run.elevation_m, opt(&service.elevation_m));
        fill(&mut run.rally, opt(&service.rally));
        // 結果画面の帯に天気が無いとき(Clubs・クイックプレイ)だけ、サービスエリアのアイコンの天気で埋める
        fill(&mut run.weather, opt(&service.weather));
        fill(&mut run.surface_condition, opt(&service.condition));
    }
    let car_key = norm_key(car);
    if vehicle.car_names.iter().any(|n| car_key.contains(&norm_key(n))) {
        fill(&mut run.manufacturer, opt(&vehicle.manufacturer));
        fill(&mut run.year, opt(&vehicle.year));
        fill(&mut run.drivetrain, opt(&vehicle.drivetrain));
        fill(&mut run.power_bhp, opt(&vehicle.power_bhp));
        fill(&mut run.engine_cc, opt(&vehicle.engine_cc));
        fill(&mut run.cylinders, opt(&vehicle.cylinders));
        fill(&mut run.weight_kg, opt(&vehicle.weight_kg));
    }
}

/// 空の区間だけ埋める(Python 版 fill(run, **splits))。
fn fill_splits(dst: &mut BTreeMap<u32, String>, src: &BTreeMap<u32, String>) {
    for (n, v) in src {
        if !v.is_empty() {
            dst.entry(*n).or_insert_with(|| v.clone());
        }
    }
}

/// 同じ車か。どちらかが空(クイックプレイの SPLITS には車名が無い)なら同じとみなす。
fn same_car(a: &str, b: &str) -> bool {
    a.is_empty() || b.is_empty() || norm_key(a) == norm_key(b)
}

/// 同じステージ・車で、タイムが一致する走行(Python 版 find_same_run)。
fn find_same_run(works: &[Work], stage: &str, car: &str, total: &str) -> Option<usize> {
    works.iter().position(|w| {
        norm_key(&w.run.stage) == norm_key(stage) && w.run.time == total && same_car(&w.run.car, car)
    })
}

/// 同じステージ・車で、少し前(SPLIT_ATTACH_MINUTES 以内)に記録した最新の走行(Python 版 find_recent_run)。
/// splits_only: スプリット画面だけで作った(タイム未確定の)走行に限る。
/// new_splits: これから付け足す区間。同じ区間に違う値が入っている走行は別の走行とみなす。
fn find_recent_run(
    works: &[Work],
    stage: &str,
    car: &str,
    at: NaiveDateTime,
    splits_only: bool,
    new_splits: Option<&BTreeMap<u32, String>>,
) -> Option<usize> {
    for (i, w) in works.iter().enumerate().rev() {
        let r = &w.run;
        if norm_key(&r.stage) != norm_key(stage) || !same_car(&r.car, car) {
            continue;
        }
        if at - w.last > TimeDelta::minutes(SPLIT_ATTACH_MINUTES) {
            return None;
        }
        if splits_only && !r.time.is_empty() {
            return None;
        }
        if let Some(new) = new_splits {
            if new.iter().any(|(n, v)| r.splits.get(n).is_some_and(|old| old != v)) {
                return None;
            }
        }
        return Some(i);
    }
    None
}

/// リタイアか(Python 版 db.is_retired)。タイムが 'DNF'、または Club などでタイムの欄がペナルティと同じ
/// (打ち切りの時間)。
pub fn is_retired(run: &Run) -> bool {
    if run.time.trim().to_uppercase() == "DNF" {
        return true;
    }
    matches!(to_ms(&run.penalty), Some(p) if p != 0 && Some(p) == to_ms(&run.time))
}

/// スプリットの合計とタイムが一致するか(Python 版 check_run)。
/// time_from_splits: タイムを区間の合計で作ったとき(STANDINGS を撮っていない)。
pub fn check_run(run: &Run, time_from_splits: bool) -> String {
    if run.splits.is_empty() {
        return "スプリット無し".to_string();
    }
    if time_from_splits {
        return "STANDINGS無し(タイムはスプリット合計)".to_string();
    }
    if is_dnf(&run.time) {
        return "リタイア(DNF)".to_string();
    }
    let n = run.splits.len() as u32;
    if !run.splits.keys().copied().eq(1..=n) {
        return format!("スプリット欠け({}区間のみ)", run.splits.len());
    }
    let sum = py_sum(run.splits.values().map(|t| time_to_sec(t).unwrap_or(0.0)));
    if (sum - time_to_sec(&run.time).unwrap_or(0.0)).abs() < 0.0015 {
        "OK".to_string()
    } else {
        "NG(合計不一致。スプリットのページ不足か読み間違い)".to_string()
    }
}

/// 検証の文を表示の言語にする。DB には Python 版と同じ日本語の文を入れたままにし、表示のときだけ読み替える。
/// 知らない文(OK など)は、そのまま出す。
pub fn check_text(tr: Tr, check: &str) -> String {
    match check {
        "スプリット無し" => tr.t("check-no-splits", &[]),
        "STANDINGS無し(タイムはスプリット合計)" => tr.t("check-no-standings", &[]),
        "リタイア(DNF)" => tr.t("check-dnf", &[]),
        "NG(合計不一致。スプリットのページ不足か読み間違い)" => tr.t("check-mismatch", &[]),
        _ => match check.strip_prefix("スプリット欠け(").and_then(|r| r.strip_suffix("区間のみ)")) {
            Some(n) => tr.t("check-missing", &[("n", crate::i18n::int_arg(n.parse().unwrap_or(0)))]),
            None => check.to_string(),
        },
    }
}
