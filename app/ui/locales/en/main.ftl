# English strings. Keys are "screen-place-meaning" (same as ja/main.ftl).
# Game names (stages, cars, classes, rallies, weather, modes) stay as the game writes them.
# A leading or trailing space is written as { " " }.

# ---- Shared (base.html, _finder.html, _chart.html)
base-title-default = Runs
base-brand = WRC time log
base-nav-import = Import
base-nav-runs = Runs
base-nav-stages = Stages (charts)
base-nav-insights = Practice analysis
base-nav-cars = Cars
base-import-badge-title = New images: #
finder-aria = Search by name
chart-verdict-label = Summary
chart-tip-penalty = Penalty
chart-tip-run = Run

# ---- Runs (index.html)
index-title = Runs
index-pb-label = Latest personal best
index-pb-gain = s faster
index-runs-label = Runs
index-unit-times = { " " }runs
index-total-label = Total
index-avg-per-run = Average per run
index-retired-excluded = { " " }(excluding { $count } retired)
index-stages-label = Stages driven
index-stages-link = See charts by stage →
index-last-label = Last run
index-finder-placeholder = Search runs (e.g. Kudarisawa, Fabia, Quick Play, Rain, memo text)
index-filter-rally = Rally
index-filter-stage = Stage
index-filter-class = Class
index-filter-car = Car
index-filter-all = All
index-filter-clear = Clear filters
index-filter-go = Filter
index-stage-cta = Charts and runs for { $stage } →
index-count = { $n ->
    [one] { $n } run
   *[other] { $n } runs
    }
index-count-of = { " " }(of { $total } in total)
index-newest-first = , newest first
index-limit-note = , showing the newest { $limit }
index-click-hint = . Click a row to open its details.
index-th-time = Time
index-th-stage = Stage
index-th-car = Car
index-th-laptime = Time
index-th-penalty = Penalty
index-th-bestdiff = vs best
index-th-bestdiff-title = Difference from the personal best on the same stage and car
index-day-runs = · { $n ->
    [one] { $n } run
   *[other] { $n } runs
    }
index-badge-stale = No screenshot
index-badge-check = Check
index-stage-link-title = Charts and runs for this stage
index-class-unknown = Unknown class
index-retired-title = Shown on screen: { $time }. Not counted in totals or personal bests.
index-retired = Retired
index-first-run = First run
index-pb-badge = Personal best
index-more = Show 50 more ({ $rest } left)

# ---- Stages (stages.html)
stages-title = Stages
stages-sub = Stages you have driven, by rally. Pick a stage to see its trend, section analysis, consistency and more.
stages-finder-placeholder = Search stages (e.g. Kudarisawa, Rouske, Japan)
stages-rally-meta = { $stages ->
    [one] 1 stage
   *[other] { $stages } stages
    } · { $runs ->
    [one] 1 run
   *[other] { $runs } runs
    } · total { $total }
stages-th-stage = Stage
stages-th-distance = Distance
stages-th-runs = Runs
stages-th-total = Total time
stages-th-pb = Personal best
stages-th-pb-car = Best car
stages-th-last = Last run
stages-none = No stages match. You can also search by part of the spelling (e.g. "rous") or by the Japanese name.
stages-count-unit = stages

# ---- Cars (cars.html)
cars-title = Cars
cars-intro-1 = All { $cars } cars in the game, by class ({ $driven } driven so far).
cars-intro-2 = Specs are read from the vehicle selection screenshots and cover { $spec } cars (the { $builder } Builder Vehicle types are built by you, so they have no fixed specs).
cars-intro-3 = Pick a run count to open that car's runs.
cars-intro-4 = Cars not yet driven are under "Not driven" in each class.
cars-finder-placeholder = Search cars (e.g. Fabia, Lancia, Rally2, 1995)
cars-th-car = Car
cars-th-year = Year
cars-th-power = Power
cars-th-weight = Weight
cars-th-ratio = kg/hp
cars-th-ratio-title = Weight ÷ power. Lower means quicker acceleration.
cars-th-engine = Engine
cars-th-transmission = Transmission / induction
cars-th-runs = Runs
cars-also-in = also in { $classes }
cars-builder-note = Built by you, so the specs differ for each car.
cars-cylinders = { $n } cylinders
cars-runs-count = { $n ->
    [one] { $n } run
   *[other] { $n } runs
    }
cars-not-driven = Not driven
cars-class-count = { $n ->
    [one] { $n } car
   *[other] { $n } cars
    }
cars-class-runs = { $n ->
    [one] 1 run driven
   *[other] { $n } runs driven
    }
cars-notyet-summary = Not driven: { $n ->
    [one] 1 car
   *[other] { $n } cars
    }
cars-none = No cars match. You can search by part of the name (e.g. "yaris"), manufacturer or class.
cars-count-unit = cars

# ---- Stage (stage.html)
stage-back = ← Stages
stage-filter-runs = Filter runs to this stage
stage-pb-label = Personal best ({ $car })
stage-no-finish = No finish
stage-runs-note = { $n ->
    [one] 1 run
   *[other] { $n } runs
    }
stage-retired-part = { " " }(incl. { $n } retired)
stage-total-label = Total
stage-excl-retired = { " " }(excluding retired)
stage-potential-label = Best splits combined
stage-room-pre = Up to
stage-room-post = to gain on personal best
stage-all-pb = Personal best on every split
stage-last-label = Latest run
stage-gap-to-pb = Gap to personal best
stage-th-car = Car
stage-th-class = Class
stage-th-runs = Runs
stage-th-pb = Personal best
stage-th-sum = Sum of split bests
stage-th-room = Room to gain
stage-th-latest = Latest
stage-sec = s
stage-tab-trend = Trend
stage-tab-sections = Sections
stage-tab-consistency = Consistency
stage-tab-conditions = Conditions
stage-tab-runs = All runs
stage-tab-pacenotes = Pacenotes
stage-pick-car = Car to analyze:
stage-chart-note = , horizontal axis is the run count on this stage. Circled points mark each car's best. Hover a point for details, click to open that run.
stage-chart-aria = { $title } for { $stage }
stage-best-mark = Best
stage-chart-need-2 = Charts appear after two or more runs.
stage-no-distance = Average speed is unavailable because the course distance is unknown.
stage-pb-heading = Personal best history
stage-pb-hist = Fastest time up to each point for { $car }. Points mark runs that set a new best ({ $n } updates). Lower steps mean faster.
stage-pb-need-2 = Shown after two or more runs.
stage-no-pacenotes = Import pacenotes to see the split strip and weak-spot analysis →
stage-sections-need = Split analysis needs two or more runs with every split recorded (you have { $n } so far).
stage-sections-shoot = Take every SPLITS page in your screenshots.
stage-sections-basis = Analysis uses the { $n } runs for { $car } where every split is recorded and the total matches the time.
stage-compare-heading = Compare along the course
stage-legend-latest = Run { $n }, latest
stage-legend-before = Earlier runs: { $n }
stage-legend-ideal = Best splits combined (total { $time })
stage-legend-room = Top { $n } splits for room (all splits: { $total } s)
stage-compare-a = From the top: where the gaps opened, where time can come off, and the split loss for each run.
stage-compare-a-notes = From the top: where the gaps opened, where time can come off, the split loss for each run, and the corner layout.
stage-compare-axis-notes = The horizontal axis is distance. Dashed split boundaries are estimated from split-time ratios, since the game does not report them.
stage-compare-axis-plain = The horizontal axis is splits (this course has no pacenotes, so they are equal widths).
stage-compare-c-notes = Hover a split column to see its room to gain, the latest run's gap, and its corner count.
stage-compare-c = Hover a split column to see its room to gain and the latest run's gap.
stage-heat-heading = Split loss by run (numbers)
stage-heat-1 = Latest { $shown } runs (of { $total } in total). Numbers are seconds behind the split best; darker means more behind. ★ marks the split best.
stage-heat-2 = The Median row at the bottom shows the splits you usually lose time on.
stage-heat-3 = Bold rows with a bar on the left are personal-best runs.
stage-heat-th-run = Run
stage-heat-th-date = Date
stage-heat-th-time = Time
stage-pb-title = Personal best
stage-heat-median = Median (usual loss)
stage-heat-best = Split best
stage-heat-bands = Colour bands are set to this stage's losses so that the five shades are used about equally.
stage-runs-label = Runs
stage-median-label = Median (usual pace)
stage-spread-label = Spread (middle half)
stage-stdev = Standard deviation { $value } s
stage-near-label = Within +3% of personal best
stage-near-note = Share of runs that were consistently fast
stage-penalty-label = Runs with a penalty
stage-penalty-total = Total { $time }
stage-dist-heading = Time distribution
stage-dist-note = Which times you run most often. A peak near your personal best and a narrow shape mean consistently fast runs. The slowest tenth of runs is grouped in the rightmost bin.
stage-need-3 = Shown after three or more runs.
stage-box-heading = Spread by split
stage-box-note-1 = How the loss from the split best is spread. The box is the middle half of runs, the white line is the median, and the thin line covers 9 of every 10 runs.
stage-box-note-2 = Longer boxes mean runs vary more (the least consistent split is
stage-box-note-3 = ).
stage-box-need-4 = Shown after four or more runs with every split recorded.
stage-cond-heading = Times by { $name }
stage-cond-note = Each dot is one run; the thick vertical line is the median.{ " " }
stage-cond-row = median { $median } · best { $best } ({ $n } runs)
stage-cond-none = No conditions to compare. This appears when runs differ in weather, mode or assists, with two or more kinds of each.
stage-cond-none-note = (Screenshot records don't include assists, and Club mode has no weather, so these comparisons mostly come from older records.)
stage-runs-intro = { $n } runs of { $car }, newest first. Click a row to open that run's details.
stage-runs-pb-key = Bold rows with a bar on the left are personal bests.
stage-th-when = Date & time
stage-th-time = Time
stage-th-penalty = Penalty
stage-th-pb-diff = vs personal best
stage-th-speed = Avg speed
stage-th-weather = Weather
stage-retired-title = Shown on screen: { $time }
stage-more-runs = Show the other { $n } runs
stage-pn-intro = Corners along the course. Left turns are above, right turns below; longer bars are tighter (▲▼ marks hairpins: { $n }).
stage-pn-hazard-lead = Symbols on the lower row mark hazards:
stage-pn-hazard-end = .
stage-pn-fast = "Fast" means no corner tighter than 4 for 300 m or more. Hover the strip to see the notes for that 0.5 km.
stage-pn-count = { $n } notes. The numbers on the left are distance from the start (km).
stage-pn-key-summary = How to read the notes
stage-pn-key-lr = Left and right
stage-pn-key-severity = Corner severity: 1 is the tightest, 6 the gentlest
stage-pn-key-sq = Near right-angle corner
stage-pn-key-hp = Hairpin. aqt is acute; open is a wider hairpin
stage-pn-key-flt = Flat corner, or a slight (gentle) one
stage-pn-key-chic = Entry to a chicane or a donut-shaped turn
stage-pn-key-into = Leads into the next call
stage-pn-key-and = Followed straight on by the next call
stage-pn-key-jct = Turn at a junction
stage-pn-key-sdn = Appears or turns suddenly
stage-pn-key-early = The corner comes early; late means it comes late
stage-pn-key-tight = > tightens, < opens up
stage-pn-key-cr = Crest (top of a rise)
stage-pn-key-jmp = Jump (J on the strip is the same)
stage-pn-key-caution = Caution. !! and !!! are stronger
stage-pn-key-dc = Don't cut the inside
stage-pn-key-kp = Keep to the inside or outside line
stage-pn-key-slw = Slow down
stage-pn-key-shrt = Short and long
stage-pn-key-dist = A number (such as R3 50) is the distance to the next call, in metres

# ---- Run (run.html)
run-retired = Retired
run-stage-link = ← Charts and runs for { $stage }
run-prev = ← Previous run
run-nth = Run { $n } of { $total }
run-next = Next run →
run-mode-unknown = Unknown mode
run-stale = No longer rebuildable from its screenshot (kept because it has a memo)
run-time-label = Time
run-screen-shows = Screen showed { $time }.
run-excluded = { " " }Not counted in totals, personal best or charts.
run-pb-label = Personal best ({ $car })
run-first = First run
run-this-is-pb = This run is the personal best
run-speed-label = Average speed (excluding penalty)
run-penalty-label = Penalty
run-conditions = Conditions
run-dt-country = Country
run-dt-weather = Weather
run-dt-condition = Surface condition
run-dt-time-of-day = Time of day
run-dt-surface = Surface
run-dt-distance = Distance
run-dt-elevation = Elevation
run-dt-assists = Assists
run-car-heading = Car
run-dt-car = Car
run-dt-class = Class
run-dt-year = Year
run-dt-drivetrain = Transmission/induction
run-dt-power-weight = Power / weight
run-result-heading = Results screen
run-dt-position = Position
run-dt-gap = Gap
run-dt-mark = Record mark
run-dt-theoretical = Theoretical best
run-dt-check = Read check
run-dt-origin = Source
run-origin-shot = Screenshot
run-origin-csv = Earlier manual record (CSV)
run-splits = Splits
run-worst-pre = Biggest loss:
run-worst-post = { " " }({ $sec } s behind the split best).
run-th-split = Split
run-th-time = Time
run-th-best = Split best
run-th-gap = Gap to split best
run-th-cum-title = Gap to the personal-best run at the end of this split
run-th-cum = Cumulative gap to PB
run-th-corners-title = Pacenote corners. Top is the start of the split; lines on the left are left corners
run-th-corners = Corners
run-split-best-title = Split best
run-star-note = ★ marks the split best (the fastest for this split across all runs on this stage and car).
run-corner-note-1 = The Corners column shows that split's corners from the pacenotes: top is the start, lines on the left are left corners and on the right are right corners, longer is tighter, ▶◀ mark hairpins, and light shading is a fast section.
run-corner-note-2 = Split distances are estimated from split-time ratios. Hover for the notes.
run-cum-note = Cumulative gap: seconds ahead or behind the personal-best run ({ $n }, { $time }) at the end of each split (− means ahead).
run-memo = Memo
run-memo-placeholder = e.g. Spun on the right hairpin in S2. Soft tyres.
run-save = Save
run-saved = Saved.
run-shots = Original screenshots

# ---- Practice analysis (insights.html)
insights-title = Practice analysis
insights-sub-1 = Runs from all stages combined, to see your habits and what to practise next ({ $combos } combos of stage and car, { $runs } runs; retired runs excluded).
insights-sub-2 = One stage alone may not have enough runs, but together the patterns show.
insights-toc-weak = Weak spots
insights-toc-drill = Drill stages
insights-toc-priority = Practice priority map
insights-toc-learning = Learning curve
insights-toc-tod = Time of day
insights-weak-heading = Weak spots
insights-weak-lead = Which kinds of splits cost you time out of proportion to their length. 1× means in proportion; further right means more time lost.
insights-no-pacenotes = Import pacenotes to see the split strip and weak-spot analysis →
insights-surface-label = Surface
insights-all-surfaces = All ({ $n } combos)
insights-surface-few = Only { $n } usable combos (shown from { $min })
insights-surface-button = { $name } ({ $n } combos)
insights-weak-method-1 = Time lost = split time − the split best on that stage and car. For each stage and car we take "share of time lost ÷ share of time spent",
insights-weak-method-2 = and group it by split type ({ $combos } combos with { $min }+ runs where every split is recorded; { $runs } runs in total).
insights-weak-method-3 = The black line is the 80% range (the spread when the choice of stages is recomputed). If it crosses 1×, we can't say for sure.
insights-weak-method-4 = "Many X" splits have X at 1.5× or more of the average density across all splits (across surfaces) in the pacenotes. Split boundaries are estimated.
insights-weak-method-5 = Penalties are included in split times. Surface is the most common surface of the stage.
insights-compare-heading = Compare by surface
insights-cmp-kind = Split type
insights-combos-unit = { $n } combos
insights-cell-few = { $n } splits across { $stages } stages. Too few to say for sure.
insights-few = Too few
insights-cell-range = 80% range { $lo }–{ $hi }, { $n } splits, { $stages } stages
insights-weak-badge = Weak
insights-strong = Strong
insights-cmp-note-1 = Figures are the multiple of lost time relative to length (1× = in proportion). "Weak" means 1.10× or more, with the lower end of the 80% range above 1×.
insights-cmp-note-2 = Surfaces with fewer than { $min } usable combos show "—". Hover for the 80% range.
insights-weak-few = Not enough stages yet with { $min }+ runs where every split is recorded.
insights-drill-heading = Drill stages
insights-drill-lead = Stages, including ones you haven't driven, with many of your weak splits. Estimates use the pacenotes and the multiples from "Weak spots" above (for that stage's surface).
insights-filter-run = Runs
insights-filter-all = All
insights-filter-unrun = Not driven
insights-filter-ran = Driven before
insights-th-rank = #
insights-th-stage = Stage
insights-th-surface = Surface
insights-th-runs = Runs
insights-th-features = Frequent features (share of course)
insights-th-estimate-title = Average of the "Weak spots" multiples applied to this stage's split types. 1× means in proportion
insights-th-estimate = Estimate
insights-runs-count = { $n ->
    [one] { $n } run
   *[other] { $n } runs
    }
insights-badge-unrun = Not driven
insights-times = ×
insights-drill-note-1 = Estimate: the course is cut into pieces of about 1 km, and each piece is typed by the same rules as "Weak spots" (many junctions, fast, and so on),
insights-drill-note-2 = and the average of that type's multiple is shown. Stages you haven't driven can be estimated when pacenotes exist.
insights-drill-note-3 = The clearer your weak spots (the more you drive), the clearer the differences between stages. Pick a stage you have driven to open its page.
insights-drill-none = Estimates appear once "Weak spots" has data (three or more combos with { $min }+ complete runs).
insights-drill-count-1 = Of the
insights-drill-count-2 = matching stages, the top
insights-drill-count-3 = stages by estimate.
insights-priority-heading = Practice priority map
insights-priority-lead = Which stages are most likely to come down with more runs. Top-left (few runs, large room to gain) comes first. Pick a dot to open that stage's section analysis.
insights-priority-note-1 = Vertical axis, room to gain = (personal best − sum of split bests) ÷ sum of split bests. Horizontal axis is runs (log scale). Dashed lines are the medians.
insights-priority-note-2 = { $n } combos. { $single } combos that can't be compared by split best (for example, driven once) are left out.
insights-priority-top-heading = Stages to drive first
insights-th-car = Car
insights-th-pb = Personal best
insights-th-room-title = Personal best − sum of split bests
insights-th-room = Room
insights-sec = s
insights-priority-rank-note = Ranked by room to gain (%) ÷ √(runs), highest first. Stages with few runs and a large room to gain are placed higher.
insights-priority-none = Not enough stages yet with two or more runs.
insights-learning-heading = Learning curve
insights-learning-lead = How many runs it takes on a new stage to get close to your personal best. A guide to how many runs to plan for a new rally.
insights-learning-note-1 = The vertical axis is how many % slower than the personal best on that stage and car. The thick line is the median of "fastest so far" at each run count; the band is the middle half (25–75%).
insights-learning-note-2 = The dashed line is the median of single-run times, which swing with mistakes and penalties. Thin lines are each stage and car.
insights-learning-note-3 = Uses { $n } combos with { $min }+ runs, and draws up to the run count reached by at least { $at } combos (max 10th run).
insights-learning-none = Not enough stages yet with { $min }+ runs.
insights-tod-heading = Time of day and lap times
insights-tod-lead = Whether lap times and consistency change with the time of day. Compares runs on the same stage and car made on different days.
insights-tod-note-1 = The horizontal axis is how many % faster or slower than the median of up to three runs before and after on another day (median per time band). The line is the 80% range.
insights-tod-note-2 = Runs on the same day tend to share a time band, so they are not compared with each other. Improvement is removed this way too.
insights-tod-note-3 = "Off-pace runs" on the right is the share of runs 5% or more slower than the comparison. Bands with fewer than { $min } runs are faded and not stated as firm.
insights-hours-title = When you drive
insights-hours-note = { " " }(Runs per hour, starting at 5:00 and running from evening through midnight. Dashed lines mark time bands.)
insights-tod-none = Not enough runs with a known date and time yet.
insights-toc-stamina = Focus over a session
insights-stamina-heading = Focus over a session (when to take a break)
insights-stamina-lead = From which run, or after how many minutes in a row, your times drop. Use it to plan breaks.
insights-stamina-runs-title = Run number in a row
insights-stamina-mins-title = Minutes into the session
insights-stamina-mins-note = { " " }(time since the results screen of the session's first run)
insights-stamina-note-1 = As with the time of day, the horizontal axis is how many % faster or slower than runs on the same stage and car before and after on other days. The line is the 80% range.
insights-stamina-note-2 = A gap of more than 30 minutes since the previous run starts a new session. Groups with fewer than { $min } runs are faded and not stated as firm.
insights-stamina-none = Not enough runs with a known date and time yet.

# ---- Import (import.html)
import-title = Import
import-sub = Creates run records from PS5 screenshots.
import-no-tauri = Use this screen inside the Titanokorys app.
import-shots-heading = Screenshots
import-pick-folder = Choose the folder to import from.
import-choose-folder = Choose folder
import-folder-missing = The last folder ({ $folder }) was not found. It will be searched again automatically when connected.
import-choose-other = Choose another folder
import-source = Source
import-no-wrc-folder = There is no "EA SPORTS WRC" folder inside. Images in this folder will be picked by their headings.
import-make-wrc = Create a WRC folder
import-go-prefix = Import
import-go-suffix = new WRC images
import-busy = Importing…
import-counts-line = Imported: { $known } images · other images: { $other } not used.
import-counts-1 = Imported:
import-counts-2 = images · other images:
import-counts-3 = not used.
import-search = Look for new images
import-auto = Look for new images automatically
import-progress-heading = Progress
import-scanning-suffix = items checked
import-unit-sheets = images
import-reading = Reading
import-stop = Stop
import-result-heading = Import result
import-result-headline = { $added ->
    [one] 1 new run
   *[other] { $added } new runs
    } · { $pb ->
    [one] 1 personal best update
   *[other] { $pb } personal best updates
    }
import-result-counts = Images read: { $images } · newly copied: { $copied } · not used: { $skipped }
import-th-stage = Stage
import-th-car = Car
import-th-time = Time
import-th-mark = Mark
import-badge-pb = Personal best
import-run-details = Run details
import-notes-heading = Notes
import-pacenotes-heading = Pacenotes
import-pn-done = Pacenotes: { $n } courses imported
import-pn-redo = Import again
import-pn-what = Pacenotes are used for the split strip on stages and for the weak spots in Practice analysis.
import-pn-source = Source:
import-pn-source-note = { " " }(third-party site; no licence stated). Imports one page at a time.
import-pn-partial = { $n } of { $total } courses imported so far.
import-pn-resume = Resume import
import-pn-web = Import from koenvh.nl
import-pn-folder = Read from a downloaded folder
import-pn-running = courses importing

# ---- フィルタ(web/filters.rs): 日時・時間
date-unknown = Unknown date
day-label = { $date } ({ $weekday })
weekday-mon = Mon
weekday-tue = Tue
weekday-wed = Wed
weekday-thu = Thu
weekday-fri = Fri
weekday-sat = Sat
weekday-sun = Sun
duration-zero = 0 min
duration-minutes = { $n } min
duration-hours-minutes = { $h } h { $m } min
duration-units-minutes = { $n }<span class="unit">min</span>
duration-units-hours-minutes = { $h }<span class="unit">h</span>{ " " }{ $m }<span class="unit">min</span>

# ---- charts/course.rs: コーナーの帯・注意する要素
hazard-sq = right angles
hazard-hp = hairpins
hazard-blind = blind corners
hazard-jump = jumps
hazard-caution = cautions (!)
hazard-jct = junctions
hazard-tighten = corners that tighten midway
hazard-surface = surface changes
hazard-sq-todo = Review the braking point and exit on right-angle corners
hazard-hp-todo = Review the braking point and exit on hairpins
hazard-blind-todo = Set your line and speed before the crest
hazard-jump-todo = Straighten the car before the jump and correct it on landing
hazard-caution-todo = Enter caution (!) spots with speed under control
hazard-jct-todo = Review the braking points at junctions and your set-up for the turn
hazard-tighten-todo = Slow down early for corners that tighten midway (>)
hazard-surface-todo = Prepare for the change in grip before the surface changes
hazard-count = { $name }: { $n }
mark-bridge = bridges
mark-slw = slow-down calls (slw)
mark-sdn = sudden corners (sdn)
mark-long = long corners (lg or longer)
mark-short = short corners (shrt)
mark-gentle = gentle curves (5, 6, sl, flt)
mark-bridge-todo = Straighten the car and set your speed before the bridge
mark-slw-todo = Scrub off the speed fully before a slw call
mark-sdn-todo = Get ready to turn before a sudden (sdn) corner
mark-long-todo = Keep the steering and throttle steady through long corners
mark-short-todo = Turn the car quickly in short corners and get on the power early
mark-gentle-todo = Check that you stay flat out through gentle curves and do not run wide
list-sep = { ", " }
strip-caution = Caution
strip-fast = Fast
strip-left = Left
strip-right = Right
strip-aria = Corners in the section
strip-range = { $a }–{ $b } km
strip-section-tip = Est. { $a }–{ $b } km · { $n ->
    [one] 1 corner
   *[other] { $n } corners
    } ({ $h ->
    [one] 1 hairpin
   *[other] { $h } hairpins
    })
strip-more = … and { $n } more

# ---- charts/course.rs(続き)
strip-label = Corner sequence

# ---- charts/verdict.rs
verdict-pb-latest = Personal best set on the latest run (run { $n })
verdict-pb-since = Personal best on run { $n } ({ $date }), with no improvement in the last { $since } { $since ->
    [one] run
   *[other] runs
    }
verdict-pb-detail = Personal best with { $car }: { $time }
verdict-trend-few-head = Form trend: not enough runs yet
verdict-trend-few-note = { $n ->
    [one] One more run
   *[other] { $n } more runs
    } and I can compare the last 5 runs with the 5 before them.
verdict-trend-flat-head = Form is steady
verdict-trend-flat = The last 5 runs are about the same as the 5 before them
verdict-trend-up-head = Form is improving
verdict-trend-up = The last 5 runs are faster than the 5 before them
verdict-trend-down-head = Form is slipping
verdict-trend-down = The last 5 runs are slower than the 5 before them
verdict-trend-detail = Median of the last 5: { $m1 } / the 5 before: { $m0 } ({ $d } s)
sections-late = Your latest run (run { $n }) lost the most time in S{ $k }
sections-late-detail = { $sec } s behind the personal-best run
sections-few-head = Section habits: not enough runs yet
sections-few-note = I can say more once { $min } runs have every section recorded (now { $n }). For screenshots, capture every SPLITS page.
sections-title-one = Tightening S{ $a } saves the most time
sections-title-two = Tightening S{ $a } and S{ $b } saves the most time
sections-gain-detail = S{ $k }: { $sec } s of room to gain ({ $pct } of all sections)
sections-same-kind = S{ $a } and S{ $b } share the same type: { $kind }. { $todo }
sections-kind-line = S{ $k } is a { $kind }. { $todo }
sections-gap-line = S{ $k } has the largest gap between its usual time and its section best
kind-fast = fast section
kind-corners = corner-heavy section
kind-todo-fast = Check that you can hold the throttle through the section without lifting
kind-todo-corners = Review the links between corners (exit and next entry)
kind-many = section with many { $name }
kind-combined = { $base } with many { $name }
kind-hairpins = section with { $n ->
    [one] 1 hairpin
   *[other] { $n } hairpins
    }
kind-detail = Est. { $a }–{ $b } km · fast { $fast } · { $dens } corners per km (course average { $avg })

# ---- charts/sections.rs
sec-label = Section analysis (delta, room to gain, section loss, corners)
sec-title-delta = Where time was gained or lost: cumulative gap to the personal best (run { $n }, { $time }), in seconds
sec-title-gain = Where to save time: room to gain per section (usual run − section best, in seconds)
sec-title-loss = Section loss per run: time behind the section best (darker is slower, ★ = section best)
sec-title-strip = Corner sequence: left at the top, right at the bottom, longer is tighter (▲▼ hairpin, □ right angle, ⌒ blind corner, J jump, ! caution, Y junction)
sec-ideal = Ideal
sec-endlabel-run = run { $n }
sec-endlabel-latest = run { $n } (latest)
sec-top = Top
sec-row-label = #{ $n }
sec-median = Median
sec-tip-range = (est. { $a }–{ $z } km)
    { $n ->
    [one] 1 corner
   *[other] { $n } corners
    } ({ $h ->
    [one] 1 hairpin
   *[other] { $h } hairpins
    })
sec-tip-section = Room to gain { $gain } s (usual { $med } → section best { $best })
    Latest (run { $n }) is { $d } s behind the personal best in this section
sec-tip-delta = run { $n } ({ $date })
    { $sec } s at the end of S{ $k }
    Section { $time }
sec-tip-median = S{ $k } usual loss (median of all { $n } runs)
    { $loss } s
sec-tip-loss = run { $n } ({ $date }) · S{ $k }
    { $time } (section best { $best })
    Loss { $loss } s
heat-best = Section best
heat-upto = up to { $v } s
heat-range = { $a }–{ $b } s
heat-over = { $v } s and over
heat-tip = run { $n } · S{ $k }
    { $time } (section best { $best })
    Loss { $loss } s

# ---- charts/conditions.rs
dim-weather = Weather
dim-mode = Mode
cond-chart-label = Time by { $name }
runs-count = { $n ->
    [one] 1 run
   *[other] { $n } runs
    }
list-comma = { ", " }
cond-tip = { $g } · run { $n } · { $when }
    { $time }{ $over }
cond-over = { " " }(outside the chart range)
cond-only = { $name } has only { $v }
cond-tail = Not compared: { $list }.
cond-few-note = . Too few runs to compare: { $list }
cond-detail = Median: { $g1 } { $t1 } ({ $r1 }) / { $g2 } { $t2 } ({ $r2 })
cond-faster = { $name }: { $g } is faster
cond-same = { $name }: { $g1 } and { $g2 } are about the same
cond-wait-item = { $g } has { $n } so far
cond-wait = { $name }: { $list }
cond-wait-detail = Each needs at least { $min } runs to compare
cond-head-diff = Differs by condition
cond-head-small = Small differences by condition
cond-timing-note = If the runs under each condition were made at different times, improvement gets mixed in.
cond-head-none = No conditions to compare yet
dim-tcs = TCS
dim-abs = ABS

# ---- charts/trend.rs
trend-pb-label = Personal best history
trend-pb-tip = { $time }
    run { $n } · { $when }{ $extra }
trend-pb-gain = { $g } s faster
trend-first-record = First record

# ---- charts/consistency.rs
cons-label-dist = Time distribution
cons-hist-over = and over
cons-hist-slower = Slower than { $t }
cons-hist-range = { $a } – { $b }
cons-marker = { $name } { $time }
cons-best = Best
cons-median = Median
cons-label-splits = Spread by section
cons-tip-split = S{ $k } (loss from the section best)
    Median { $med } s
    Half of the runs: { $q1 }–{ $q3 } s
    9 in 10 runs: within { $p90 } s
cons-seconds = { $v } s
cons-few-head = Spread: not enough runs yet
cons-few-note = I can say more after { $min } runs (now { $n }).
cons-head-stable = Consistent
cons-head-some = Somewhat variable
cons-head-wide = Quite variable
cons-head-detail = The middle half of the runs spans { $iqr } s ({ $ratio }% of the median). Within 3% of the personal best: { $near }
cons-pen-main = Cut penalties: the main cause of the spread
cons-pen-minor = Cut penalties: not the cause of the spread, but they cost time directly
cons-pen-detail = { $cnt } of { $total } runs had a penalty (about { $avg } s each). Without penalties the spread goes from { $iqr } s to { $clean } s
cons-crash-detail = Runs more than { $pct } slower than the median: { $cnt } of { $n }
cons-crash-head = { $name }: keep it steady, not all-out. Big slips happen here most
cons-crash-tip = { $detail }; { $cnt } of them slipped in S{ $k }
cons-crash-none = Some runs slip badly, but the section where they slip is not clear yet
cons-how-none = Check that you hit the same line and braking point each time
cons-widest-head = { $name }: { $how } (a section where runs differ)
cons-widest-detail = Half of the runs lose { $q1 }–{ $q3 } s to the section best
cons-rhythm = Keep the overall rhythm even: few penalties or big slips

# ---- web/stage.rs: 推移のグラフの見出し
chart-time-title = Time trend
chart-time-sub = Vertical axis: time (lower is faster)
chart-speed-title = Average speed trend
chart-speed-sub = Vertical axis: average speed in km/h (higher is faster). Distance ÷ (time − penalties)

# ---- insights/weakness.rs・mod.rs: 弱点の傾向・路面
surface-tarmac = Tarmac
surface-gravel = Gravel
surface-snow = Snow
surface-unknown = Unknown
insight-overall = Overall
cat-start = First section (includes the start)
cat-fast = Fast section
cat-dense = Section with many tight corners
cat-many = Section with many { $name }
cat-start-todo = Review your launch from the start and how you set up for the first corner
weak-ratio = { $v }×
weak-even = On par with length
weak-few-tag = (few samples)
weak-tag-weak = Weak
weak-tag-strong = Strong
weak-det = { $ratio }× (80% range { $lo }–{ $hi }) · Sections: { $n } · Stages: { $stages }
weak-tip = { $ratio }× (80% range { $lo }–{ $hi })
    { $name }
    Sections: { $n } · Stages: { $stages }
    Share of time lost { $loss }% against share of time { $time }%
weak-axis = Time lost out of proportion to length, by section type
weak-head = Losing time out of proportion to its length: { $name }
weak-item = { $name } ― { $todo }
weak-none = No clear weak spot yet
weak-few-sections = Not enough sections yet
weak-maybe = If anything, { $name } ― { $why }, so I can't say for sure
weak-why-small = the difference is small
weak-why-cross = the range crosses 1×
weak-strong = Strength: { $name } ― loses little time for its length
weak-surface-head = On { $sf }: { $head }
weak-note = Based on { $n } combos (stage × car). Section boundaries are estimates.
weak-note-surface = Based on { $n } { $s } combos (stage × car). Section boundaries are estimates.
weak-surface-item = { $short } is weak mainly on { $weak }; on { $ok } it's about proportional to length
weak-surface-det = { $s } { $v }

# ---- insights/weakness.rs(続き)
cat-dense-short = tight corners

# ---- insights/drill.rs: 弱点を鍛えるステージ
drill-feat-fast = fast
drill-head-fast = fast sections
drill-head-none = No clear weak spots yet, so the differences between stages are small
drill-head = Stages with many { $label } on { $surf } suit weak-spot practice
drill-how-reach = If it's new to you, expect to get close to your personal best in about { $n } runs
drill-how-none = It's a new stage, so plan on several runs
drill-fresh = Stage not driven yet: { $stage } ({ $rally }) ― { $how }
drill-score = Expected { $v }×
drill-driven = Stage you've driven: { $stage } ― { $runs }
drill-note = All { $n } stages. The expected values range from { $lo }× to { $hi }×. The ratios are the values for each stage's surface (for types with too few samples on that surface, the overall value).
drill-biased = { " " }Most of the top stages are on { $surf }.

# ---- insights/priority.rs: 練習の優先度マップ
prio-label = Practice priority map
prio-zone-quick = Quick to improve (few runs, lots of room)
prio-zone-done = Nearly done
prio-carline = { $car } · { $surface }
prio-runs = { $n ->
    [one] 1 run
   *[other] { $n } runs
    }
prio-line3 = { $runs } · Personal best { $best }
prio-ideal = Sum of section bests { $ideal } ({ $room } s to go, { $pct }%)

# ---- insights/learning.rs: 学習曲線
learn-label = Learning curve
learn-axis = run no.
learn-band = Within 3% of personal best
learn-tip = { $v }%
    Fastest by run { $i } (median of { $groups } combos)
    Middle half: { $lo }–{ $hi }%
    That single run: median { $e }%
learn-end-latest = Fastest so far
learn-end-each = That run (dashed)
learn-first = Run 1 is { $v }% slower than your personal best ― your start on a new stage
learn-first-detail = Median of run 1: { $v }% ({ $groups } combos)
learn-gap = That run is about { $v }% slower than the fastest so far ― you know the pace but can't hit it every time
learn-gap-detail = Median gap between the dashed and solid lines from run 2 on
learn-head-reach = Getting within 3% of your personal best usually takes about { $k } runs
learn-head-none = No run within 3% of your personal best by run { $n }
learn-note = From { $groups } combos with { $min } or more runs. The personal best is the fastest so far, so in combos still improving, later runs get closer to 0%.

# ---- insights/tod.rs: 時間帯とタイム
tod-band-day = Morning to afternoon
tod-band-evening = Evening
tod-band-night = Night
tod-band-late = Late night
tod-hours = { $a }:00–{ $b }:00
tod-tag-slow = slower
tod-tag-fast = faster
tod-label = Time difference by time of day, against runs on other days
tod-axis-fast = ← faster
tod-axis-slow = slower →
tod-axis-count = Runs · slips
tod-few = (few)
tod-count = { $n } runs · { $crash }%{ $small }
tod-tip-row = { $name } ({ $hours })
    Vs. runs on other days: { $med }% (80% range { $lo }–{ $hi }%)
    Of { $n } runs, slips 5%+ slower: { $crash }%
tod-hours-label = Runs per hour
tod-tip-hour = { $h }:00 hour · { $n } runs
tod-hour-tick = { $h }:00
tod-head-tag = { $name } ({ $hours }): times are { $tag }
tod-item-also = { $name } ({ $hours }) is also { $tag }
tod-item-lead = { $name } is { $tag } than the same stage and car on other days ― { $lead }
tod-lead-slow = Worth reconsidering when you practice
tod-lead-fast = a time when you tend to go well
tod-head-none = No clear difference in times by time of day
tod-slowest = The slowest is { $name } ({ $hours }), but the difference is small and within chance
tod-crashy = Most slips happen at { $name } ({ $hours }): are you losing focus?
tod-crashy-detail = Runs 5% or more slower: { $crash }% (overall { $all }%)
tod-detail = { $name } ({ $hours }): { $med }% (80% range { $lo }–{ $hi }%, { $n } runs)
tod-note = From { $n } runs. Each run is compared with the runs before and after it on the same stage and car on other days (so improvement isn't counted). Hours 0–5 count as the night of the previous day.
tod-note-few = { $list } has fewer than { $min } runs, so I won't say more.
stamina-run = Run { $n }
stamina-run-more = Run { $n }+
stamina-min = { $a }–{ $b } min
stamina-min-more = { $a }+ min
stamina-run-label = Time difference by run number in a row, against runs on other days
stamina-min-label = Time difference by time spent driving in a row, against runs on other days
stamina-tip-row = { $name }
    { $med }% against runs on other days (80% range { $lo }–{ $hi }%)
    Of { $n } runs, { $crash }% were slips (5% or more slower)
stamina-detail = { $name }: { $med }% (80% range { $lo }–{ $hi }%, { $n } runs, slips { $crash }%)
stamina-why-slow = your times get slower
stamina-why-crash = slips become more frequent
stamina-head-both = Take a break after about { $runs } runs or { $mins } minutes
stamina-head-runs = Take a break about every { $runs } runs
stamina-head-mins = Take a break after about { $mins } minutes
stamina-item-runs = From { $name }, { $why } ― take a breather after { $runs } runs
stamina-item-mins = At { $name } into a session, { $why } ― take a breather after { $mins } minutes
stamina-head-none = Your times don't drop when you keep driving
stamina-item-fine = No drop up to { $runs } and { $mins } ― longer sessions are still few
stamina-item-more = { $name } has only { $n } runs ― { $left } more runs and I can tell
stamina-note = From { $n } runs. A gap of more than { $gap } minutes since the previous run starts a new session (a break). As with the time of day, each run is compared with the runs before and after it on the same stage and car on other days (so improvement isn't counted). Groups with fewer than { $min } runs aren't stated as firm.

# ---- 取り込みの注意(notice.rs・取り込み画面)
notice-heading = { $name }: could not read the heading ({ $error })
notice-read = { $name }: could not read this image ({ $error })
notice-copy = { $name }: could not copy this image ({ $error })
notice-car-spec = { $name }: the car name '{ $car }' on the vehicle screen is not in data/cars.csv
notice-class = { $car }: no class was found in data/cars.csv
notice-run-row = { $name }: could not find this run's row ({ $n } candidate rows)
notice-time = { $name }: could not read the time
notice-time-file = { $name }: the capture time could not be read from the file name, so the file's modified time was used
notice-time-future = { $name }: the capture time is in the future ({ $time })
notice-time-early = { $name }: the capture time is before EA SPORTS WRC was released ({ $time })
notice-skipped-non-wrc = Skipped { $n ->
    [one] 1 image
   *[other] { $n } images
} (not a WRC screen, or could not be read)
notice-skipped-aspect = Skipped { $n ->
    [one] 1 image
   *[other] { $n } images
} (not the WRC size, such as 16:9)

# ---- 取り込み画面・一覧・エラーの文
check-no-splits = No splits
check-no-standings = No STANDINGS (time is the sum of the splits)
check-dnf = Retired (DNF)
check-missing = Splits missing (only { $n } sections)
check-mismatch = NG (total mismatch: a splits page is missing or was misread)
import-kind-vehicle = Vehicle select
import-kind-service = Service area
import-kind-loading = Loading
import-kind-stages = Stage list
import-kind-results = Results
import-kind-other = Other screen
import-check-note = { $stage } · { $car }: { $check }
cars-class-unknown = Unknown class
rally-unknown = Unknown rally
err-internal = An internal error occurred.
index-empty = No runs yet. Import your PS5 screenshots from Import in the menu.

# ---- 取り込みの直し方の一言(import_state)
hint-not-wrc = Check that these are PS5 screenshots
hint-splits = Capture the SPLITS page for 5-8 too to fill the gaps
hint-car = Also capture the vehicle select screen so the car name can be matched
hint-time = Downloaded images have shifted times

# ---- 区切り
sep-dot = ·

# ---- 取り込みの失敗(notice.rs・ocr・取り込みの殻)
notice-raw = { $error }
notice-cancelled = Import stopped.
notice-ort-missing = ONNX Runtime was not found: { $path } (set TITANOKORYS_ORT to its location)
notice-ocr-not-ready = OCR could not start: { $error }
notice-ort-load = Cannot load ONNX Runtime: { $path }: { $error }
notice-ocr-model-def = The OCR model definition was not found
notice-ocr-model-missing = OCR model files are missing: { $names } (put them in { $dir }; fetch_ocr_models.sh downloads them)
notice-ocr-init = OCR could not be initialized: { $error }
notice-ocr-run = OCR failed: { $error }
notice-open-image = Cannot open the image: { $path }: { $error }
notice-no-file-name = This path has no file name: { $path }
notice-settings-save = Could not save the settings: { $error }
notice-pn-heading = The heading could not be read
notice-pn-tbody = The table (<tbody>) was not found
notice-pn-tbody-end = The end of the table (</tbody>) was not found
notice-pn-km = The distance could not be read: { $km }
notice-pn-roadbook-path = The roadbook path is not valid: { $path }
notice-pn-cache-page = The cached page could not be read: { $path }: { $error }
notice-pn-fetch = The pace notes page could not be downloaded: { $url }: { $error }
notice-pn-read = The pace notes could not be read: { $path }: { $error }
notice-pn-not-found = No roadbook was found: { $path } (Choose the roadbook folder or a folder that contains it.)
notice-pn-stages-missing = The course list (stages.csv) was not found: { $path }
notice-pn-cache-path = The cache location is not valid: { $path }
car-unread = (unreadable)
insights-car-unknown = Unknown car
job-busy = Another import is running. Try again when it finishes.
job-internal = Stopped by an internal error.
import-need-folder = Choose the folder to import from first.
import-err-folder-missing = The folder was not found: { $folder }
import-wrc-folder-failed = Could not create the EA SPORTS WRC folder: { $error }
import-open-failed = Could not open the folder: { $error }
db-version-new = This database is v{ $v }, made by a newer Titanokorys, so this version cannot open it.
db-version-old = This database is v{ $v }. Open it once with the Python version to upgrade it to v5, then use it here.

# ---- 起動の失敗(殻のダイアログ)
startup-failed = Titanokorys could not start: { $error } (details were written to { $log })
startup-failed-nolog = Titanokorys could not start: { $error }
