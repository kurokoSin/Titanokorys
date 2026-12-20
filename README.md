# Titanokorys

**English** | [日本語](README.ja.md)

Titanokorys records your times from **EA SPORTS WRC** on PS5. Take screenshots of the results screens on the PS5, copy them to a USB drive, and import them into the app. The app reads the times with OCR (text recognition) and keeps one row per run. You can then look at the runs, graphs of each stage, and a practice analysis.

[![Latest release](https://img.shields.io/github/v/release/kurokoSin/Titanokorys?label=latest%20release)](https://github.com/kurokoSin/Titanokorys/releases/latest)

**[⬇ Download (Releases page)](https://github.com/kurokoSin/Titanokorys/releases/latest)**: pick the `.exe` for Windows, or the `.deb` or `.AppImage` for Linux.

## What the app does

- **Import**: choose the folder with the screenshots and import them. The app copies only the new images, reads them, and records the runs. Images it cannot read are listed as notes, and the rest are still imported.
- **Runs**: a list of all runs, newest first. You can filter by rally, stage, car class, car, mode, weather, or a free-text search. Each run has a detail page with the splits, the difference from your best split, the screenshot, and a note you can write.
- **Stages (charts)**: for each stage, your best time, the trend of times and average speed, the split analysis on a single course view, stability, and results by condition (weather, mode, traction control, ABS).
- **Practice analysis**: across all stages, where you lose the most time (by kind of section, such as junctions or tight corners), which stages are worth practising, how much your times vary by time of day, and after how many runs or minutes in a row your times drop (when to take a break).
- **Cars**: the cars of the game by class, with their specs. It also shows how often you have driven each car.

The app works with the English display of the PS5 version. The language of the app itself can be switched between English and Japanese with `JA・EN` at the end of the menu. The first time you start the app, it uses Japanese if your OS language is Japanese, and English otherwise.

## Screenshots (from the author's own record)

These screens show the author's 558 runs from March to December 2026 (imported from screenshots, plus earlier runs typed in by hand).

### Runs

![Runs](docs/images/app-runs.en.png)

The four boxes at the top show the latest personal best, the number of runs and total driving time, the number of stages driven, and the last day driven. The table is grouped by day. A run is marked as a personal best when it is the fastest of two or more runs on that stage and car, and as a first run when there is only one.

### Stages (split analysis)

![Split analysis of a stage (Nakatsugawa)](docs/images/app-stage.en.png)

Nakatsugawa is the stage the author has driven most: 98 runs in the GR Yaris Rally1. The personal best is 04:25.159. Joining the best splits gives 04:22.516, so there are about 2.6 seconds left to find. The single course view stacks, on one distance axis: where the time was lost (gap to the personal best), where there is most to gain (room per split), the loss of each split on each run, and the corners from the pacenotes. On Nakatsugawa, S2, with many hairpins, has the most room.

### Practice analysis: weak spots

![Weak spots](docs/images/app-weakness.en.png)

For each kind of section, the app divides the share of time lost by the share of time spent. 1× means in proportion to its length; further right means more time lost. The black line is the 80% range, and the app does not call anything a weak spot while that range crosses 1×. The author has no clear weak spot yet: if anything, sections with many slow-down calls (slw) cost a little time, and sections with many sudden corners (sdn) are a strength.

### Practice analysis: practice priority map

![Practice priority map](docs/images/app-priority.en.png)

Across is the number of runs; up is the room to gain (personal best minus the sum of best splits). Stages at the top left are likely to come down most with few runs, and the top 8 are listed in the table. The shape of each dot shows the surface (● tarmac / ■ gravel / ▲ snow).

### Practice analysis: focus over a session

![Focus over a session](docs/images/app-stamina.en.png)

This shows from which run, or after how many minutes in a row, your times drop. A gap of more than 30 minutes since the previous run starts a new session, and each run is compared with runs on the same stage and car on other days. The author's times do not drop up to the 3rd run or 60 minutes. There are not enough runs from the 4th run on to say yet.

## Scope and disclaimers

- This is an **unofficial** tool. It is not affiliated with, endorsed by, or sponsored by Electronic Arts, Codemasters, WRC, or any car manufacturer. The game and car names are used only to describe what the tool reads.
- The software is released under the **MIT License** (see [LICENSE](LICENSE)). It is free of charge and comes **without any warranty**. Use it at your own risk.
- **Supported:** the PS5 version of EA SPORTS WRC with the English display.
- **PC version:** the code for PC screenshots is included as an experiment. It has **not been verified** with real PC screenshots.

## How to use it

### 1. Take screenshots on the PS5

- Set a short press of the Create button to take a screenshot. In the Settings menu this is the Create button shortcut under the capture settings (in Japanese: 設定 → キャプチャーとブロードキャスト → クリエイトボタンのショートカット). Menu names differ by language, so look for the Create button setting.
- Take these screens while you play:
  - The **results** screen. Take both **STANDINGS** and **SPLITS**. (Either one is enough to record a run. Taking both gives the most complete record.)
  - The **service area** screen (optional), so that the weather and the surface condition are read. The results screens of Clubs and Quick Play do not show the weather, so the app records it from the icons on the service area screen before the stage.
  - The **STAGES** screen of Clubs and Quick Play (optional), so that the weather, surface condition, and time of day of each stage are read.
- On a stage with many sections, SPLITS is split into pages (for example 1–4, 5–8, and so on). **Take every page.** The app joins the pages of one run by stage and car, when they were taken close together.

#### What the app reads on each screen

Three screenshots of one run (Mangapai) show what the app reads. The numbers match the boxes. Screens are read the same way in 4K and 1080p (the player name is blacked out in these images).

**① Service area** (optional)

![What is read on the service area screen](docs/images/import-1-service-area.jpg)

| # | What is read | What it is used for |
|---|---|---|
| 1 | The heading `SERVICE AREA` | Tells which screen this is |
| 2 | The stage name | Links it to the results of the same stage taken after it |
| 3 | The weather icon | The weather (9 kinds, such as Clear, Partly Cloudy, Rain). Used in modes whose results do not show the weather |
| 4 | The surface condition icon | Dry / Wet / Snow |

The distance, elevation, and surface mix come from the bundled `data/stages.csv`, not from this screen.

**② Results: STANDINGS**

![What is read on the STANDINGS screen](docs/images/import-2-standings.jpg)

| # | What is read | What it is used for |
|---|---|---|
| 1 | The heading (`TIME TRIAL` / `… RESULTS`) | The mode (Time Trial, Clubs, Quick Play, and so on) and the kind of screen |
| 2 | The stage name and weather in the banner | Which stage, and the weather |
| 3 | The car name | The car. Its class and specs come from the bundled `data/cars.csv` and `data/car_specs.csv` |
| 4 | `PENALTY` and `TIME` | The penalty and the time (`DNF` means retired) |
| 5 | The orange position cell | Marks the row of **this run** (other rows are not recorded). The position is read too |

**③ Results: SPLITS**

![What is read on the SPLITS screen](docs/images/import-3-splits.jpg)

| # | What is read | What it is used for |
|---|---|---|
| 1 | The column headings `SPLIT 1` … | Tells it apart from STANDINGS, and which splits these are |
| 2 | The stage name and weather in the banner | Pairs it with the STANDINGS of the same run |
| 3 | The split times of this run | The splits. Whether they add up to the time is shown as the check |

The date and time come from the file name of the image (such as `EA SPORTS™ WRC_20261219115023.png`).

### 2. Copy the screenshots to a USB drive

On the PS5, open the **Media Gallery**, select the screenshots, press the **…** (more options) button, and choose **Copy to USB drive**. Then connect the USB drive to your PC. The labels may differ slightly depending on the version of the PS5 system software.

You can also import screenshots of your PC screen showing the PS5 picture (for example, a capture card and the OBS preview). The window frame and the taskbar can be in the picture: if the game picture has black bars on its left and right (or top and bottom), the app reads what is between them. The time is taken from the date and time in the file name (such as `Screenshot 2026-12-19 212251.png`). The app remembers how your last screenshots were taken and tries that first next time.

### 3. Import in the app

1. Open the app and choose **Import** in the menu.
2. Choose the folder that contains the screenshots (the USB drive, or the `EA SPORTS™ WRC` folder inside it if you have one). Images in a folder with another name are still picked up by their on-screen headings.
3. Press the button to import the new images. Turn on *Look for new images automatically* if you want the app to watch the folder while it is open.

The app copies each image it has imported into its own data folder, so you can remove the USB drive after the import.

## Pacenotes

The split strip and the weak-spot analysis use **pacenotes** (the corner notes of each course). They come from **https://koenvh.nl/wrc/**. The site does not state a licence, so **the pacenotes are not included in this repository**. There are two ways to get them:

- In the **Import** screen, press *Import from koenvh.nl*. The app downloads one page at a time, waits between requests, and keeps the pages it has, so you can resume later.
- Download the pages yourself and choose *Read from a downloaded folder* in the **Import** screen.

## Data files included in the repository

- `data/stages.csv`: the courses, with the rally, country, distance, surface, elevation change, and the Japanese reading of each name. Course names and distances come from the headings of the pacenote pages (koenvh.nl); rallies were copied by hand from the location and route list on the official EA website, and some names were corrected by hand. Surfaces and elevation changes were read from the stage select screen of the game. The Japanese readings are **estimates**, and the app shows them only in the Japanese display.
- `data/cars.csv`: the cars and their classes, based on the official EA list of cars (March 2025).
- `data/car_specs.csv`: the car specs (year, power, weight, and so on), read from the vehicle select screen of the game.

## Where your data is stored

| OS | Folder |
|---|---|
| Linux | `~/.local/share/io.github.titanokorys/` |
| Windows | `%APPDATA%\io.github.titanokorys\` |

The folder contains the database (`wrc.db`), the OCR cache, the copies of the screenshots, the thumbnails, the pacenotes cache, and `settings.json`.

**To back up your data**, close the app and copy the whole folder somewhere safe. To restore it, close the app and put the folder back in the same place.

## Installing

Installers for Linux (`.deb` and `.AppImage`) and Windows (`.exe`) can be downloaded from the **[Releases page](https://github.com/kurokoSin/Titanokorys/releases/latest)** (the link opens the latest version).

### Windows: the SmartScreen warning

The installer is **not code-signed**, so Windows SmartScreen may show "Windows protected your PC" when you run it. To continue, choose **More info**, then **Run anyway**.

## Building from source

You need [Rust](https://rustup.rs/) (stable) and the Tauri CLI. On Ubuntu, install the system libraries first:

```sh
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

From the root of the repository:

```sh
# The OCR models (checked by SHA-256) and the ONNX Runtime 1.32.0 (checked by SHA-256).
# The installer needs both; they are placed in app/src-tauri/resources/.
app/scripts/fetch_ocr_models.sh app/src-tauri/resources/models
app/scripts/fetch_onnxruntime.sh                     # Linux
# On Windows, run this in PowerShell instead:  app/scripts/fetch_onnxruntime.ps1

cd app
cargo install tauri-cli --version "^2.13" --locked
cargo tauri build
```

The installers are written to `app/target/release/bundle/`. To run the tests:

```sh
cd app
cargo test --workspace
```

The scripts stop with an error if a file does not match its SHA-256, so a broken or changed download is not used. The OCR tests that need the real models and the ONNX Runtime are marked `#[ignore]` and do not run by default.

## Performance

Reading takes time. On an older PC it took about 10 seconds per image; newer PCs are usually faster. Each image is read once and then cached, so importing the same screenshots again is quicker.

## Third-party software

The app includes or uses other people's software: ONNX Runtime (MIT), the PaddleOCR models through RapidOCR (Apache License 2.0), and many Rust crates. The licence notices are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The licence texts of every Rust crate in the installer are in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
