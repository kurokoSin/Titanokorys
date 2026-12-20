# 日本語の文言。キーは「画面-場所-意味」。
# テンプレートの {{ t("キー") }} と、描画の値 { $名前 } を使う。
# 日本語の出力は今の画面と 1 文字も変えない(Python 版との答え合わせ)。空白を足すときは { " " } を使う。

# ---- 共通(base.html・_finder.html・_chart.html)
base-title-default = 走行記録
base-brand = WRC タイム記録
base-nav-import = 取り込み
base-nav-runs = 走行一覧
base-nav-stages = ステージ別(グラフ)
base-nav-insights = 練習の分析
base-nav-cars = 車種
base-import-badge-title = 新しい画像 # 枚
finder-aria = 名前で探す
chart-verdict-label = ひとこと
chart-tip-penalty = ペナルティ
chart-tip-run = 回目

# ---- 走行一覧(index.html)
index-title = 走行一覧
index-pb-label = 直近の自己ベスト更新
index-pb-gain = 秒短縮
index-runs-label = 走行
index-unit-times = 回
index-total-label = 合計
index-avg-per-run = 1 回あたり平均
index-retired-excluded = (リタイア { $count } 回は除く)
index-stages-label = 走ったステージ
index-stages-link = ステージ別のグラフを見る →
index-last-label = 最後に走った日
index-finder-placeholder = 走行を探す(例: 下り沢、Fabia、Quick Play、Rain、メモの言葉)
index-filter-rally = ラリー
index-filter-stage = ステージ
index-filter-class = クラス
index-filter-car = 車種
index-filter-all = すべて
index-filter-clear = 絞り込みを解除
index-filter-go = 絞り込む
index-stage-cta = { $stage } のグラフと記録を見る →
index-count = { $n } 件
index-count-of = (全 { $total } 件中)
index-newest-first = ・新しい順
index-limit-note = ・新しい { $limit } 件を表示
index-click-hint = 。行をクリックすると、その走行の詳細を開きます。
index-th-time = 時刻
index-th-stage = ステージ
index-th-car = 車種
index-th-laptime = タイム
index-th-penalty = ペナルティ
index-th-bestdiff = ベスト差
index-th-bestdiff-title = 同じステージ・同じ車での自己ベストとの差
index-day-runs = ・ { $n } 走
index-badge-stale = スクショ無し
index-badge-check = 要確認
index-stage-link-title = このステージのグラフと記録
index-class-unknown = クラス不明
index-retired-title = 画面の表示: { $time }。合計・自己ベストには入れていません
index-retired = リタイア
index-first-run = 初走行
index-pb-badge = 自己ベスト
index-more = さらに 50 件を表示(残り { $rest } 件)

# ---- ステージ別(stages.html)
stages-title = ステージ別
stages-sub = 走ったことのあるステージをラリーごとに並べています。ステージを選ぶと、推移・区間分析・安定性などのグラフを見られます。
stages-finder-placeholder = ステージを探す(例: Kudarisawa、下り沢、Rouske、日本)
stages-rally-meta = { $stages } ステージ ・ { $runs } 回 ・ 合計 { $total }
stages-th-stage = ステージ
stages-th-distance = 距離
stages-th-runs = 走行
stages-th-total = 合計時間
stages-th-pb = 自己ベスト
stages-th-pb-car = ベストの車
stages-th-last = 最後に走った日
stages-none = 当てはまるステージがありません。綴りの一部(例: 「rous」)や日本語名でも探せます。
stages-count-unit = ステージ

# ---- 車種(cars.html)
cars-title = 車種
cars-intro-1 = ゲームの全 { $cars } 台をクラスごとに並べています(走ったことがあるのは { $driven } 台)。
cars-intro-2 = 諸元は車両選択画面のスクショから読んだ値で、{ $spec } 台分あります(Builder Vehicle { $builder } 種は自分で組み立てる車なので、諸元はありません)。
cars-intro-3 = 走行回数を選ぶと、その車の走行一覧を開きます。
cars-intro-4 = まだ走っていない車は、各クラスの「未走行の車」を開くと見られます。
cars-finder-placeholder = 車種を探す(例: Fabia、Lancia、Rally2、1995)
cars-th-car = 車種
cars-th-year = 年式
cars-th-power = 馬力
cars-th-weight = 重量
cars-th-ratio = kg/馬力
cars-th-ratio-title = 重量 ÷ 馬力。小さいほど加速が良い
cars-th-engine = 排気量
cars-th-transmission = ミッション / 過給
cars-th-runs = 走行
cars-also-in = { $classes } にも
cars-builder-note = 自分で組み立てる車なので、諸元は車ごとに違います
cars-cylinders = { $n } 気筒
cars-runs-count = { $n } 回
cars-not-driven = 未走行
cars-class-count = { $n } 台
cars-class-runs = { $n } 回走行
cars-notyet-summary = 未走行の車 { $n } 台
cars-none = 当てはまる車がありません。車名の一部(例: 「yaris」)やメーカー名、クラス名でも探せます。
cars-count-unit = 台

# ---- ステージ(stage.html)
stage-back = ← ステージ別
stage-filter-runs = 走行一覧でこのステージを絞り込む
stage-pb-label = 自己ベスト({ $car })
stage-no-finish = 完走なし
stage-runs-note = { $n } 回走行
stage-retired-part = (うちリタイア { $n } 回)
stage-total-label = 合計
stage-excl-retired = (リタイアは除く)
stage-potential-label = 区間ベストをつなぐと
stage-room-pre = 自己ベストより
stage-room-post = 縮められる余地
stage-all-pb = 全区間で自己ベストを出せています
stage-last-label = 直近の走行
stage-gap-to-pb = 自己ベストとの差
stage-th-car = 車種
stage-th-class = クラス
stage-th-runs = 走行
stage-th-pb = 自己ベスト
stage-th-sum = 区間ベストの合計
stage-th-room = 伸びしろ
stage-th-latest = 直近
stage-sec = 秒
stage-tab-trend = 推移
stage-tab-sections = 区間分析
stage-tab-consistency = 安定性
stage-tab-conditions = 条件別
stage-tab-runs = 全走行
stage-tab-pacenotes = ペースノート
stage-pick-car = 分析する車:
stage-chart-note = 、横軸はこのステージでの走行回数。輪の付いた点が車ごとのベスト。点にカーソルを当てると詳細、クリックでその走行を開きます。
stage-chart-aria = { $stage } の{ $title }
stage-best-mark = ベスト
stage-chart-need-2 = 2回以上走るとグラフが出ます。
stage-no-distance = コースの距離が分からないため、平均時速を出せません。
stage-pb-heading = 自己ベストの更新履歴
stage-pb-hist = { $car } で、その時点までの最速タイム。点が更新した走行({ $n } 回更新)。階段が下がるほど速くなっています。
stage-pb-need-2 = 2回以上走ると出ます。
stage-no-pacenotes = ペースノートを取り込むと、区間の帯と弱点の分析が出ます →
stage-sections-need = 区間の分析には、全区間がそろった走行が2回以上要ります(いまは { $n } 回)。
stage-sections-shoot = スクショでは SPLITS のページをすべて撮ってください。
stage-sections-basis = 全区間がそろい、合計がタイムと一致する { $n } 回({ $car })で分析しています。
stage-compare-heading = コース上で見比べる
stage-legend-latest = { $n } 回目・最新
stage-legend-before = それより前の { $n } 回
stage-legend-ideal = 区間ベストをつないだ理想(合計 { $time })
stage-legend-room = 伸びしろ「上位」{ $n } 区間(全区間で { $total } 秒)
stage-compare-a = 上から、どこで差がついたか・どこを詰めると縮むか・走行ごとの区間ロス。
stage-compare-a-notes = 上から、どこで差がついたか・どこを詰めると縮むか・走行ごとの区間ロス・コーナーの並び。
stage-compare-axis-notes = 横軸は距離で、破線の区間の区切りは区間タイムの比から推定した位置です(ゲームの区切り位置は分からないため)。
stage-compare-axis-plain = 横軸は区間です(このコースはペースノートが無いため、同じ幅で並べています)。
stage-compare-c-notes = 区間の列に触れると、その区間の伸びしろ・最新の走りの差・コーナー数をまとめて出します。
stage-compare-c = 区間の列に触れると、その区間の伸びしろ・最新の走りの差をまとめて出します。
stage-heat-heading = 走行ごとの区間ロス(数字で見る)
stage-heat-1 = 新しい { $shown } 回(全 { $total } 回中)。数字は区間ベストからの遅れ(秒)で、色が濃いほど遅れています。★ は区間ベスト。
stage-heat-2 = いちばん下の「中央値」の行で濃い区間が、いつも落としている区間です。
stage-heat-3 = 太字で、左に線がある行が自己ベストの走行です。
stage-heat-th-run = 回
stage-heat-th-date = 日付
stage-heat-th-time = タイム
stage-pb-title = 自己ベスト
stage-heat-median = 中央値(いつものロス)
stage-heat-best = 区間ベスト
stage-heat-bands = 色の区切りは、このステージの遅れ方に合わせて決めています(5 段階がほぼ同じくらい使われるように)。
stage-runs-label = 走行
stage-median-label = 中央値(いつもの走り)
stage-spread-label = ばらつき(中央の半分の幅)
stage-stdev = 標準偏差 { $value } 秒
stage-near-label = 自己ベスト +3% 以内
stage-near-note = 安定して速く走れた割合
stage-penalty-label = ペナルティを受けた走行
stage-penalty-total = 合計 { $time }
stage-dist-heading = タイムの分布
stage-dist-note = 何秒台で走ることが多いか。山が自己ベストに近く、細いほど安定して速い走りです。大きく遅れた走行(遅いほうの 1 割)は右端の「それ以上」にまとめています。
stage-need-3 = 3回以上走ると出ます。
stage-box-heading = 区間ごとのばらつき
stage-box-note-1 = 区間ベストからのロスの散らばり。箱が中央の半分の走行、白線が中央値、細い線が 10 回中 9 回の範囲。
stage-box-note-2 = 箱が長い区間ほど、走りが毎回違います(いちばん不安定なのは
stage-box-note-3 = )。
stage-box-need-4 = 全区間がそろった走行が4回以上あると出ます。
stage-cond-heading = { $name }ごとのタイム
stage-cond-note = 点が 1 回の走行、太い縦線が中央値。
stage-cond-row = 中央値 { $median }・ベスト { $best }({ $n } 回)
stage-cond-none = 比べられる条件がありません。天候・モード・アシストが違う走行が、それぞれ 2 種類以上あると出ます。
stage-cond-none-note = (スクショからの記録にはアシストが入らず、Club モードには天候が無いため、主に過去の記録で比べられます)
stage-runs-intro = { $car } の { $n } 回・新しい順。行をクリックすると、その走行の詳細を開きます。
stage-runs-pb-key = 太字で、左に線がある行が自己ベスト。
stage-th-when = 日時
stage-th-time = タイム
stage-th-penalty = ペナルティ
stage-th-pb-diff = 自己ベスト差
stage-th-speed = 平均時速
stage-th-weather = 天候
stage-retired-title = 画面の表示: { $time }
stage-more-runs = 残りの { $n } 回を表示
stage-pn-intro = 距離に沿ったコーナーの並び。上が左・下が右で、長い棒ほどきつい(▲▼ はヘアピンで { $n } 個)。
stage-pn-hazard-lead = 下の段の記号は注意する要素:
stage-pn-hazard-end = 。
stage-pn-fast = 「高速」は、4 かそれよりきついコーナーが 300 m 以上ないところ。帯に触れると、その 0.5 km のノートが出ます。
stage-pn-count = { $n } 個。左の数字はスタートからの距離(km)。
stage-pn-key-summary = 記号の読み方
stage-pn-key-lr = 左・右
stage-pn-key-severity = コーナーの強さ。1 がいちばんきつく、6 がいちばん緩い
stage-pn-key-sq = 直角に近いコーナー
stage-pn-key-hp = ヘアピン。aqt は鋭角、open は開いた(緩い)ヘアピン
stage-pn-key-flt = 平らなコーナー・わずかに緩いコーナー
stage-pn-key-chic = シケイン・ドーナツ状の旋回に入る
stage-pn-key-into = 次の指示へつなぐ
stage-pn-key-and = 続けて次の指示が来る
stage-pn-key-jct = 分岐点で曲がる
stage-pn-key-sdn = 急に現れる・急に曲がる
stage-pn-key-early = コーナーの入りが早い。late は遅い
stage-pn-key-tight = > はだんだんきつくなる、< はだんだん緩くなる
stage-pn-key-cr = クレスト(坂の頂上)。越えた先が見えない
stage-pn-key-jmp = ジャンプ(帯の J も同じ)
stage-pn-key-caution = 注意。!! と !!! はさらに強い
stage-pn-key-dc = 内側を切らない
stage-pn-key-kp = イン側・アウト側を保つ
stage-pn-key-slw = 速度を落とす
stage-pn-key-shrt = 短い・長い
stage-pn-key-dist = 数字(R3 50 など)は、次の指示までの距離(m)

# ---- 1 走の詳細(run.html)
run-retired = リタイア
run-stage-link = ← { $stage } のグラフと記録
run-prev = ← 前の走行
run-nth = { $n } / { $total } 回目
run-next = 次の走行 →
run-mode-unknown = モード不明
run-stale = 元のスクショから作れなくなった記録(メモがあるので残しています)
run-time-label = タイム
run-screen-shows = 画面の表示は { $time }。
run-excluded = 合計・自己ベスト・グラフには入れていません
run-pb-label = 自己ベスト({ $car })
run-first = 初走行
run-this-is-pb = この走行が自己ベスト
run-speed-label = 平均時速(ペナルティを除く)
run-penalty-label = ペナルティ
run-conditions = 走行条件
run-dt-country = 国
run-dt-weather = 天候
run-dt-condition = 路面の状態
run-dt-time-of-day = 時間帯
run-dt-surface = 路面
run-dt-distance = 距離
run-dt-elevation = 標高差
run-dt-assists = アシスト
run-car-heading = 車
run-dt-car = 車種
run-dt-class = クラス
run-dt-year = 年式
run-dt-drivetrain = ミッション/過給
run-dt-power-weight = 馬力 / 重量
run-result-heading = 結果画面
run-dt-position = 順位
run-dt-gap = 差
run-dt-mark = 記録マーク
run-dt-theoretical = 理論ベスト
run-dt-check = 読み取りの検証
run-dt-origin = 記録の出どころ
run-origin-shot = スクリーンショット
run-origin-csv = 過去の手入力記録(CSV)
run-splits = スプリット
run-worst-pre = いちばん遅れたのは
run-worst-post = (区間ベストより { $sec } 秒遅い)。
run-th-split = 区間
run-th-time = タイム
run-th-best = 区間ベスト
run-th-gap = 区間ベストとの差
run-th-cum-title = 自己ベストの走行と比べた、その区間を通過した時点での差
run-th-cum = 自己ベストとの累積差
run-th-corners-title = ペースノートのコーナー。上が区間の始まり、左に出る線が左コーナー
run-th-corners = コーナー
run-split-best-title = 区間ベスト
run-star-note = ★ は区間ベスト(同じステージ・同じ車で記録した全走行の中での最速)。
run-corner-note-1 = 右端の「コーナー」はペースノートのその区間のコーナーで、上が区間の始まり、左に出る線が左コーナー・右が右コーナー、長いほどきつく、▶◀ はヘアピン、薄い地は高速区間。
run-corner-note-2 = 区間の距離は区間タイムの比から推定しています。触れるとノートが出ます。
run-cum-note = 累積差は、自己ベストの走行({ $n } 回目 { $time })と比べて、その区間を通過した時点で何秒差があるか(− は先行)。
run-memo = メモ
run-memo-placeholder = 例: S2 の右ヘアピンでスピン。タイヤはソフト。
run-save = 保存
run-saved = 保存しました。
run-shots = 元のスクリーンショット

# ---- 練習の分析(insights.html)
insights-title = 練習の分析
insights-sub-1 = 全ステージの走行をまとめて、自分の癖と、次に何を練習するとよいかを見ます({ $combos } 組(ステージ × 車)・{ $runs } 走。リタイアは除く)。
insights-sub-2 = 1 つのステージだけでは回数が足りなくても、全部を集めると傾向が見えてきます。
insights-toc-weak = 弱点の傾向
insights-toc-drill = 弱点を鍛えるステージ
insights-toc-priority = 練習の優先度マップ
insights-toc-learning = 学習曲線
insights-toc-tod = 時間帯とタイム
insights-weak-heading = 弱点の傾向
insights-weak-lead = どんな性格の区間で、長さの割にタイムを失っているか。1 倍 = 長さ相応で、右に伸びるほど多く失っています。
insights-no-pacenotes = ペースノートを取り込むと、区間の帯と弱点の分析が出ます →
insights-surface-label = 路面
insights-all-surfaces = 全体({ $n } 組)
insights-surface-few = 使える組が { $n } 組しかありません({ $min } 組から出します)
insights-surface-button = { $name }({ $n } 組)
insights-weak-method-1 = 失ったタイム = 区間タイム − そのステージ・車での区間ベスト。ステージ × 車ごとに「失ったタイムの割合 ÷ かかる時間の割合」を出し、
insights-weak-method-2 = 区間の種類ごとに集めています(全区間がそろった走行が { $min } 本以上ある { $combos } 組・{ $runs } 走)。
insights-weak-method-3 = 黒い横線は 80% の幅(ステージの選び方を変えて計算し直したときのばらつき)で、1 倍をまたぐものは言い切れません。
insights-weak-method-4 = 「◯が多い区間」は、その要素がペースノート上で全区間(路面をまたいだ)の平均の 1.5 倍以上ある区間です。区間の区切りは推定です。
insights-weak-method-5 = ペナルティは区間タイムに含まれます。路面はステージの路面で一番多いもの。
insights-compare-heading = 路面ごとに比べる
insights-cmp-kind = 区間の種類
insights-combos-unit = { $n } 組
insights-cell-few = 区間 { $n } か所・{ $stages } ステージ。数が少ないので言い切れません
insights-few = 数が少ない
insights-cell-range = 80% の幅 { $lo }〜{ $hi }・区間 { $n } か所・{ $stages } ステージ
insights-weak-badge = 弱点
insights-strong = 得意
insights-cmp-note-1 = 数字は長さの割に失ったタイムの倍率(1 倍 = 長さ相応)。「弱点」は 1.10 倍以上で 80% の幅の下端が 1 倍を超えるもの。
insights-cmp-note-2 = 使える組が { $min } 組に満たない路面は「—」。触れると 80% の幅が出ます。
insights-weak-few = 全区間がそろった走行が { $min } 本以上あるステージが、まだ足りません。
insights-drill-heading = 弱点を鍛えるステージ
insights-drill-lead = まだ走っていないステージも含めて、自分の弱点の区間が多く含まれるステージ。ペースノートと、上の「弱点の傾向」の倍率(そのステージの路面の値)から見込んでいます。
insights-filter-run = 走行
insights-filter-all = すべて
insights-filter-unrun = 未走行
insights-filter-ran = 走ったことがある
insights-th-rank = 順
insights-th-stage = ステージ
insights-th-surface = 路面
insights-th-runs = 走行
insights-th-features = 多い要素(コースに占める割合)
insights-th-estimate-title = 弱点の傾向の倍率を、このステージの区間の種類に当てはめた平均。1 倍 = 長さ相応
insights-th-estimate = 見込み
insights-runs-count = { $n } 回
insights-badge-unrun = 未走行
insights-times = 倍
insights-drill-note-1 = 見込み = コースを約 1 km ずつに区切り、区切りごとに「弱点の傾向」と同じ決まりで種類(ジャンクションが多い・高速 など)を決めて、
insights-drill-note-2 = その種類の倍率を当てはめた平均です。走ったことのないステージでも、ペースノートがあれば出せます。
insights-drill-note-3 = 弱点がはっきりするほど(走行が増えるほど)、ステージによる差がはっきりします。走ったことのあるステージを選ぶと、そのステージの画面を開きます。
insights-drill-none = 弱点の傾向が出るまで(全区間そろいが { $min } 本以上の組が 3 つ以上)、見込みは出せません。
insights-drill-count-1 = 当てはまる
insights-drill-count-2 = ステージのうち、見込みの大きい
insights-drill-count-3 = ステージ。
insights-priority-heading = 練習の優先度マップ
insights-priority-lead = 次にどのステージを走り込むと縮みやすいか。左上(走った回数が少なく、伸びしろが大きい)ほど優先です。点を選ぶとそのステージの区間分析を開きます。
insights-priority-note-1 = 縦軸の伸びしろ = (自己ベスト − 区間ベストの合計)÷ 区間ベストの合計。横軸は走った回数(目盛りは対数)。破線はそれぞれの中央値です。
insights-priority-note-2 = { $n } 組。1 回しか走っていない組など、区間ベストを比べられない { $single } 組は入れていません。
insights-priority-top-heading = 優先して走り込む候補
insights-th-car = 車
insights-th-pb = 自己ベスト
insights-th-room-title = 自己ベスト − 区間ベストの合計
insights-th-room = 伸びしろ
insights-sec = 秒
insights-priority-rank-note = 順位は「伸びしろ(%)÷ √走行回数」の大きい順。回数が少なく伸びしろが大きいものを上にしています。
insights-priority-none = 2 本以上走ったステージが、まだ足りません。
insights-learning-heading = 学習曲線
insights-learning-lead = 初めてのステージで、何本走れば自己ベストに近づくか。新しいラリーを練習するときの本数の目安になります。
insights-learning-note-1 = 縦軸は、そのステージ・車での自己ベストより何 % 遅いか。太い線は「その本数までの最速」の中央値で、帯は中央の半分(25〜75%)。
insights-learning-note-2 = 破線は「その 1 本のタイム」の中央値で、ミスやペナルティでぶれます。薄い線はステージ × 車ごと。
insights-learning-note-3 = { $min } 回以上走った { $n } 組を使い、{ $at } 組以上がその本数まで走っているところ(最大 10 本目)まで描いています。
insights-learning-none = { $min } 回以上走ったステージが、まだ足りません。
insights-tod-heading = 時間帯とタイム
insights-tod-lead = 走る時間帯で、タイムや崩れやすさが変わるか。同じステージ・車を別の日に走ったときと比べます。
insights-tod-note-1 = 横軸は、同じステージ・車を別の日に走った前後の走行(3 本まで)の中央値と比べて、何 % 速い・遅いか(時間帯ごとの中央値)。線は 80% の幅。
insights-tod-note-2 = 同じ日の走行は同じ時間帯になりやすいので、比べる相手にしません。上達の分も、こうして除いています。
insights-tod-note-3 = 右の「崩れた走行」は、比べる相手より 5% 以上遅かった走行の割合。{ $min } 走に足りない時間帯は薄く出し、言い切りません。
insights-hours-title = 何時に走っているか
insights-hours-note = (1 時間ごとの走行数。5 時から始めて、夜から深夜を続けて並べています。破線は時間帯の区切り)
insights-tod-none = 日時の分かる走行が、まだ足りません。
insights-toc-stamina = 集中力の持続
insights-stamina-heading = 集中力の持続(休憩の目安)
insights-stamina-lead = 続けて走ると、何走目・何分目からタイムが落ちるか。休憩を入れる目安にします。
insights-stamina-runs-title = 続けて何走目か
insights-stamina-mins-title = 走り始めて何分目か
insights-stamina-mins-note = (その回の最初の走行の結果画面からの時間)
insights-stamina-note-1 = 横軸は、時間帯とタイムと同じく、同じステージ・車を別の日に走った前後の走行と比べて、何 % 速い・遅いか。線は 80% の幅。
insights-stamina-note-2 = 前の走行から 30 分より空いたら、休憩をはさんだ別の回として数え直します。{ $min } 走に足りない区切りは薄く出し、言い切りません。
insights-stamina-none = 日時の分かる走行が、まだ足りません。

# ---- 取り込み(import.html)
import-title = 取り込み
import-sub = PS5 のスクリーンショットから、走行の記録を作ります。
import-no-tauri = この画面は Titanokorys のアプリの中で使います。
import-shots-heading = スクリーンショット
import-pick-folder = 取り込み元のフォルダを選んでください。
import-choose-folder = フォルダを選ぶ
import-folder-missing = 前回のフォルダ({ $folder })が見つかりません。つなぐと自動で探し直します
import-choose-other = 別のフォルダを選ぶ
import-source = 取り込み元
import-no-wrc-folder = フォルダの中に「EA SPORTS WRC」のフォルダがありません。このフォルダの中の画像を見出しで選びます
import-make-wrc = WRC 用のフォルダを作る
import-go-prefix = 取り込む(新しい WRC の画像
import-go-suffix = 枚)
import-busy = 取り込み中…
import-counts-line = 取り込み済み { $known } 枚・ほかの画像 { $other } 枚は対象外
import-counts-1 = 取り込み済み
import-counts-2 = 枚・ほかの画像
import-counts-3 = 枚は対象外
import-search = 新しい画像を探す
import-auto = 自動で新しい画像を探す
import-progress-heading = 進み具合
import-scanning-suffix = 件を調べています
import-unit-sheets = 枚
import-reading = 読み取り中
import-stop = 止める
import-result-heading = 取り込みの結果
import-result-headline = 新しい走行 { $added } 件 ・ 自己ベスト更新 { $pb } 件
import-result-counts = 読んだ画像 { $images } 枚 ・ 新しくコピー { $copied } 枚 ・ 対象外 { $skipped } 枚
import-th-stage = ステージ
import-th-car = 車
import-th-time = タイム
import-th-mark = 印
import-badge-pb = 自己ベスト更新
import-run-details = 1 走の詳細
import-notes-heading = 注意
import-pacenotes-heading = ペースノート
import-pn-done = ペースノート: { $n } コース取り込み済み
import-pn-redo = 取り込み直す
import-pn-what = ペースノートは、ステージの区間の帯と、練習の分析の弱点に使います。
import-pn-source = 取得元:
import-pn-source-note = (第三者のサイト。ライセンスの記載はありません)。1 ページずつ間をあけて取り込みます。
import-pn-partial = { $n } / { $total } コースまで取り込み済みです。
import-pn-resume = 続きから取り込む
import-pn-web = koenvh.nl から取り込む
import-pn-folder = ダウンロード済みのフォルダから読む
import-pn-running = コースを取り込んでいます

# ---- フィルタ(web/filters.rs): 日時・時間
date-unknown = 日時不明
day-label = { $date }({ $weekday })
weekday-mon = 月
weekday-tue = 火
weekday-wed = 水
weekday-thu = 木
weekday-fri = 金
weekday-sat = 土
weekday-sun = 日
duration-zero = 0分
duration-minutes = { $n }分
duration-hours-minutes = { $h }時間{ $m }分
duration-units-minutes = { $n }<span class="unit">分</span>
duration-units-hours-minutes = { $h }<span class="unit">時間</span>{ $m }<span class="unit">分</span>

# ---- charts/course.rs: コーナーの帯・注意する要素
hazard-sq = 直角
hazard-hp = ヘアピン
hazard-blind = 見えないコーナー
hazard-jump = ジャンプ
hazard-caution = 注意(!)
hazard-jct = ジャンクション
hazard-tighten = 途中できつくなるコーナー
hazard-surface = 路面の変化
hazard-sq-todo = 直角の進入(ブレーキの位置)と立ち上がりを見直す
hazard-hp-todo = ヘアピンの進入(ブレーキの位置)と立ち上がりを見直す
hazard-blind-todo = クレストの手前で、向きと速度を決めておく
hazard-jump-todo = 踏み切る前に車をまっすぐにし、着地で向きを整える
hazard-caution-todo = 注意(!)の箇所は手前で抑えて入る
hazard-jct-todo = 分岐でのブレーキ位置と、曲がる方向の準備を見直す
hazard-tighten-todo = 途中できつくなるコーナー(>)で、早めに速度を落とす
hazard-surface-todo = 路面が変わる手前で、グリップの変化に備える
hazard-count = { $name } { $n }
mark-bridge = 橋
mark-slw = 減速の指示(slw)
mark-sdn = 急に現れるコーナー(sdn)
mark-long = 長いコーナー(lg 以上)
mark-short = 短いコーナー(shrt)
mark-gentle = 緩いカーブ(5・6・sl・flt)
mark-bridge-todo = 橋の手前で車をまっすぐにし、速度を合わせておく
mark-slw-todo = slw の手前で、しっかり速度を落としきる
mark-sdn-todo = sdn のコーナーは、手前で向きを変える準備をしておく
mark-long-todo = 長いコーナーで、舵とアクセルを一定に保つ
mark-short-todo = 短いコーナーは向きを素早く変え、早めに立ち上がる
mark-gentle-todo = 緩いカーブで踏み切れているか、ラインが膨らんでいないかを見直す
list-sep = ・
strip-caution = 注意
strip-fast = 高速
strip-left = 左
strip-right = 右
strip-aria = S の区間のコーナー
strip-range = { $a }〜{ $b } km
strip-section-tip = 推定 { $a }〜{ $b } km ・ コーナー { $n } 個(うちヘアピン { $h } 個)
strip-more = … ほか { $n } 個

# ---- charts/course.rs(続き)
strip-label = コーナーの並び

# ---- charts/verdict.rs
verdict-pb-latest = 自己ベストは最新の走行({ $n } 回目)で更新
verdict-pb-since = 自己ベストは { $n } 回目({ $date })。そのあと { $since } 回は更新なし
verdict-pb-detail = { $car } の自己ベスト { $time }
verdict-trend-few-head = 調子の傾向は、まだ言えません
verdict-trend-few-note = あと { $n } 回走ると、直近 5 回とその前の 5 回を比べて傾向を出します。
verdict-trend-flat-head = 調子は横ばい
verdict-trend-flat = 直近 5 回は、その前の 5 回とほぼ同じ
verdict-trend-up-head = 調子は上向き
verdict-trend-up = 直近 5 回は、その前の 5 回より速い
verdict-trend-down-head = 調子は下向き
verdict-trend-down = 直近 5 回は、その前の 5 回より遅い
verdict-trend-detail = 直近 5 回の中央値 { $m1 } / その前の 5 回 { $m0 }({ $d } 秒)
sections-late = 最新の走り({ $n } 回目)は S{ $k } で一番遅れた
sections-late-detail = 自己ベストの走行より { $sec } 秒
sections-few-head = 区間の癖は、まだ言えません
sections-few-note = 全区間がそろった走行が { $min } 回になると言えます(いまは { $n } 回)。スクショでは SPLITS のページをすべて撮ってください。
sections-title-one = S{ $a } を詰めると一番縮む
sections-title-two = S{ $a } と S{ $b } を詰めると一番縮む
sections-gain-detail = S{ $k }: 伸びしろ { $sec } 秒(全区間の { $pct })
sections-same-kind = S{ $a }・S{ $b } はどちらも{ $kind }。{ $todo }
sections-kind-line = S{ $k } は{ $kind }。{ $todo }
sections-gap-line = S{ $k } はいつもの走りと区間ベストの差が大きい
kind-fast = 高速区間
kind-corners = コーナーが多い区間
kind-todo-fast = アクセルを戻さず踏み切れているかを見直す
kind-todo-corners = コーナーのつなぎ(立ち上がりと次の進入)を見直す
kind-many = { $name }が多い区間
kind-combined = { $base }・{ $name }が多い
kind-hairpins = ヘアピン { $n } 個
kind-detail = 推定 { $a }〜{ $b } km・高速区間 { $fast }・コーナー 1 km あたり { $dens } 個(コース平均 { $avg } 個)

# ---- charts/sections.rs
sec-label = 区間の分析(デルタ・伸びしろ・区間ロス・コーナー)
sec-title-delta = どこで差がついたか ― 自己ベスト({ $n } 回目 { $time })との累積の差(秒)
sec-title-gain = どこを詰めると縮むか ― 区間ごとの伸びしろ(いつもの走り − 区間ベスト、秒)
sec-title-loss = 走行ごとの区間ロス ― 区間ベストからの遅れ(濃いほど遅い、★ = 区間ベスト)
sec-title-strip = コーナーの並び ― 上が左・下が右、長いほどきつい(▲▼ ヘアピン、□ 直角、⌒ 見えないコーナー、J ジャンプ、! 注意、Y 分岐)
sec-ideal = 理想
sec-endlabel-run = { $n }回目
sec-endlabel-latest = { $n }回目(最新)
sec-top = 上位
sec-row-label = { $n }回
sec-median = 中央値
sec-tip-range = (推定 { $a }〜{ $z } km)
    コーナー { $n } 個(うちヘアピン { $h } 個)
sec-tip-section = 伸びしろ { $gain } 秒(いつもの走り { $med } → 区間ベスト { $best })
    最新({ $n } 回目)はこの区間で自己ベストより { $d } 秒
sec-tip-delta = { $n } 回目({ $date })
    S{ $k } 通過時点で { $sec } 秒
    区間 { $time }
sec-tip-median = S{ $k } のいつものロス(全 { $n } 回の中央値)
    { $loss } 秒
sec-tip-loss = { $n } 回目({ $date })・ S{ $k }
    { $time }(区間ベスト { $best })
    ロス { $loss } 秒
heat-best = 区間ベスト
heat-upto = 〜{ $v }秒
heat-range = { $a }〜{ $b }秒
heat-over = { $v }秒〜
heat-tip = { $n } 回目 ・ S{ $k }
    { $time }(区間ベスト { $best })
    ロス { $loss } 秒

# ---- charts/conditions.rs
dim-weather = 天候
dim-mode = モード
cond-chart-label = { $name }ごとのタイム
runs-count = { $n } 回
list-comma = 、
cond-tip = { $g } ・ { $n } 回目 ・ { $when }
    { $time }{ $over }
cond-over = { " " }(表示範囲の外)
cond-only = { $name }{ $sep }は { $v } だけ
cond-tail = { $list }なので比べられません。
cond-few-note = 。{ $list } は回数が少ないので比べていません
cond-detail = 中央値 { $g1 } { $t1 }({ $r1 })/ { $g2 } { $t2 }({ $r2 })
cond-faster = { $name }: { $g } の方が速い
cond-same = { $name }: { $g1 } と { $g2 } でほぼ同じ
cond-wait-item = { $g } はまだ { $n } 回
cond-wait = { $name }: { $list }
cond-wait-detail = 比べるには、それぞれ { $min } 回以上要ります
cond-head-diff = 条件によって差がある
cond-head-small = 条件による差は小さい
cond-timing-note = 条件ごとに走った時期が違うと、上達の差も混ざります。
cond-head-none = 比べられる条件が、まだありません
dim-tcs = TCS
dim-abs = ABS

# ---- charts/trend.rs
trend-pb-label = 自己ベストの更新履歴
trend-pb-tip = { $time }
    { $n } 回目 ・ { $when }{ $extra }
trend-pb-gain = { $g } 秒の更新
trend-first-record = 最初の記録

# ---- charts/consistency.rs
cons-label-dist = タイムの分布
cons-hist-over = それ以上
cons-hist-slower = { $t } より遅い
cons-hist-range = { $a } 〜 { $b }
cons-marker = { $name } { $time }
cons-best = ベスト
cons-median = 中央値
cons-label-splits = 区間ごとのばらつき
cons-tip-split = S{ $k }(区間ベストからのロス)
    中央値 { $med } 秒
    半分の走行が { $q1 }〜{ $q3 } 秒
    10 回に 9 回は { $p90 } 秒以内
cons-seconds = { $v }秒
cons-few-head = ばらつきは、まだ言えません
cons-few-note = { $min } 回以上走ると言えます(いまは { $n } 回)。
cons-head-stable = 安定している
cons-head-some = ややばらつきがある
cons-head-wide = ばらつきが大きめ
cons-head-detail = 真ん中の半分の走行が { $iqr } 秒の幅(中央値の { $ratio }%)。自己ベスト+3% 以内は { $near }
cons-pen-main = ペナルティを減らす ― ばらつきの一番の原因
cons-pen-minor = ペナルティを減らす ― ばらつきの原因ではないが、タイムを直接失っている
cons-pen-detail = ペナルティ { $total } 回中 { $cnt } 回(1 回平均 { $avg } 秒)。除くとタイムの幅は { $iqr } → { $clean } 秒
cons-crash-detail = 中央値より { $pct } 以上遅い走行 { $n } 回中 { $cnt } 回
cons-crash-head = { $name }は攻めすぎず確実に ― 大きく崩れるのはここが多い
cons-crash-tip = { $detail }、うち { $cnt } 回は S{ $k } で崩れた
cons-crash-none = 大きく崩れる走行がある ― 崩れる区間は決まっていない
cons-how-none = 同じライン・同じブレーキ位置で走れているかを見直す
cons-widest-head = { $name }は{ $how } ― 走るたびに差が出る区間
cons-widest-detail = 半分の走行が区間ベストから { $q1 }〜{ $q3 } 秒遅れ
cons-rhythm = 全体のリズムをそろえる ― ペナルティや大きな崩れは少ない

# ---- web/stage.rs: 推移のグラフの見出し
chart-time-title = タイムの推移
chart-time-sub = 縦軸はタイム(下ほど速い)
chart-speed-title = 平均時速の推移
chart-speed-sub = 縦軸は平均時速 km/h(上ほど速い)。距離 ÷(タイム − ペナルティ)

# ---- insights/weakness.rs・mod.rs: 弱点の傾向・路面
surface-tarmac = ターマック
surface-gravel = グラベル
surface-snow = スノー
surface-unknown = 不明
insight-overall = 全体
cat-start = 最初の区間(スタートを含む)
cat-fast = 高速区間
cat-dense = きついコーナーが多い区間
cat-many = { $name }が多い区間
cat-start-todo = スタートの蹴り出しと、最初のコーナーまでの組み立てを見直す
weak-ratio = { $v } 倍
weak-even = 長さ相応
weak-few-tag = (数が少ない)
weak-tag-weak = 弱点
weak-tag-strong = 得意
weak-det = { $ratio } 倍(80% の幅 { $lo }〜{ $hi })・区間 { $n } か所・{ $stages } ステージ
weak-tip = { $ratio } 倍(80% の幅 { $lo }〜{ $hi })
    { $name }
    区間 { $n } か所・{ $stages } ステージ
    かかる時間の割合 { $time }% に対して、失ったタイムの割合 { $loss }%
weak-axis = 区間の種類ごとの、長さの割に失ったタイムの倍率
weak-head = { $name }で、長さの割にタイムを失っています
weak-item = { $name } ― { $todo }
weak-none = はっきりした弱点はまだ見えません
weak-few-sections = 区間の数がまだ足りません
weak-maybe = 強いて言えば{ $name } ― { $why }ので、言い切れません
weak-why-small = 差が小さい
weak-why-cross = 幅が 1 倍をまたぐ
weak-strong = 得意: { $name } ― 長さの割に失うタイムが少ない
weak-surface-head = { $sf }では、{ $head }
weak-note = { $n } 組(ステージ × 車)の区間から。区間の区切りは推定です。
weak-note-surface = { $s }の{ " " }{ $n } 組(ステージ × 車)の区間から。区間の区切りは推定です。
weak-surface-item = { $short }の弱点は主に{ $weak }で出ています ― { $ok }ではほぼ長さ相応
weak-surface-det = { $s } { $v }

# ---- insights/weakness.rs(続き)
cat-dense-short = きついコーナー

# ---- insights/drill.rs: 弱点を鍛えるステージ
drill-feat-fast = 高速
drill-head-fast = 高速区間
drill-head-none = はっきりした弱点がまだ無いので、ステージによる差は小さめです
drill-head = { $surf }で{ $label }が多いステージが、弱点の練習に向いています
drill-how-reach = 初めて走るなら、{ $n } 本ほどで自己ベストに近づくのが目安
drill-how-none = 初めてのステージなので、何本か走り込む前提で
drill-fresh = まだ走っていないステージでは { $stage }({ $rally })― { $how }
drill-score = 見込み { $v } 倍
drill-driven = 走ったことのあるステージでは { $stage } ― 走行回数 { $runs }
drill-note = 全 { $n } ステージ。見込みの差は { $lo }〜{ $hi } 倍の範囲です。倍率はステージの路面ごとの値(その路面で数が足りない種類は全体の値)を使っています。
drill-biased = { " " }上位は{ $surf }に偏っています。

# ---- insights/priority.rs: 練習の優先度マップ
prio-label = 練習の優先度マップ
prio-zone-quick = 走り込むと縮みやすい(回数が少なく、伸びしろが大きい)
prio-zone-done = 仕上がっている
prio-carline = { $car } ・ { $surface }
prio-runs = { $n } 回走行
prio-line3 = { $runs } ・ 自己ベスト { $best }
prio-ideal = 区間ベストの合計 { $ideal }(あと { $room } 秒、{ $pct }%)

# ---- insights/learning.rs: 学習曲線
learn-label = 学習曲線
learn-axis = 本目
learn-band = 自己ベストの 3% 以内
learn-tip = { $v }%
    { $i } 本目までの最速(中央値、{ $groups } 組)
    中央の半分は { $lo }〜{ $hi }%
    その 1 本のタイムは中央値 { $e }%
learn-end-latest = それまでの最速
learn-end-each = その 1 本(破線)
learn-first = 1 本目は自己ベストより { $v }% 遅い ― 初見のステージでの出だし
learn-first-detail = 1 本目の中央値 { $v }%({ $groups } 組)
learn-gap = その 1 本はそれまでの最速より { $v }% ほど遅い ― ペースはつかめても、毎回は出せていない
learn-gap-detail = 2 本目以降の、破線と太い線の差の中央値
learn-head-reach = 自己ベストの 3% 以内に入るのは、{ $k } 本目が目安
learn-head-none = { $n } 本目までに、自己ベストの 3% 以内には届いていません
learn-note = { $min } 回以上走った { $groups } 組から。自己ベストは今までの最速なので、まだ伸びている組では後の本数ほど 0% に近づきます。

# ---- insights/tod.rs: 時間帯とタイム
tod-band-day = 朝〜昼
tod-band-evening = 夕方
tod-band-night = 夜
tod-band-late = 深夜
tod-hours = { $a }〜{ $b }時
tod-tag-slow = 遅め
tod-tag-fast = 速め
tod-label = 時間帯ごとの、別の日の走りと比べたタイムの差
tod-axis-fast = ← 速い
tod-axis-slow = 遅い →
tod-axis-count = 走行 ・ 崩れた走行
tod-few = (少ない)
tod-count = { $n } 走 ・ { $crash }%{ $small }
tod-tip-row = { $name }({ $hours })
    別の日の走りより { $med }%(80% の幅 { $lo }〜{ $hi }%)
    { $n } 走のうち、5% 以上遅い崩れた走行が { $crash }%
tod-hours-label = 1 時間ごとの走行数
tod-tip-hour = { $h } 時台 ・ { $n } 走
tod-hour-tick = { $h }時
tod-head-tag = { $name }({ $hours })はタイムが{ $tag }
tod-item-also = { $name }({ $hours })も{ $tag }
tod-item-lead = { $name }は、別の日の同じステージ・車の走りより{ $tag } ― { $lead }
tod-lead-slow = 練習の時間帯を見直す余地がありそう
tod-lead-fast = 調子の出やすい時間帯
tod-head-none = 時間帯によるタイムの差は、はっきりしません
tod-slowest = いちばん遅めなのは{ $name }({ $hours }) ― ただし差は小さく、たまたまの範囲
tod-crashy = 崩れた走行が多いのは{ $name }({ $hours }) ― 集中が切れていないか
tod-crashy-detail = 5% 以上遅い走行が { $crash }%(全体は { $all }%)
tod-detail = { $name }({ $hours }): { $med }%(80% の幅 { $lo }〜{ $hi }%、{ $n } 走)
tod-note = { $n } 走から。比べる相手は、同じステージ・車を別の日に走った、前後の走行です(上達の分を除くため)。0〜5 時は前の日の夜の続きとして数えます。
tod-note-few = { $list }は { $min } 走に足りないので言い切りません。
stamina-run = { $n } 走目
stamina-run-more = { $n } 走目〜
stamina-min = { $a }〜{ $b } 分
stamina-min-more = { $a } 分〜
stamina-run-label = 続けて何走目かごとの、別の日の走りと比べたタイムの差
stamina-min-label = 続けて走った時間ごとの、別の日の走りと比べたタイムの差
stamina-tip-row = { $name }
    別の日の走りより { $med }%(80% の幅 { $lo }〜{ $hi }%)
    { $n } 走のうち、5% 以上遅い崩れた走行が { $crash }%
stamina-detail = { $name }: { $med }%(80% の幅 { $lo }〜{ $hi }%、{ $n } 走・崩れた走行 { $crash }%)
stamina-why-slow = タイムが遅くなる
stamina-why-crash = 崩れた走行が増える
stamina-head-both = { $runs } 走か { $mins } 分を目安に休憩を
stamina-head-runs = { $runs } 走ごとに休憩を挟むのが目安
stamina-head-mins = { $mins } 分を目安に休憩を
stamina-item-runs = { $name }から{ $why } ― { $runs } 走したら一息入れる
stamina-item-mins = 走り始めて{ $name }は{ $why } ― { $mins } 分を過ぎたら一息入れる
stamina-head-none = 続けて走っても、タイムは落ちていません
stamina-item-fine = { $runs }・{ $mins }までは崩れていません ― それより長く続けた回は、まだ少ない
stamina-item-more = { $name }は { $n } 走だけ ― あと { $left } 走で言えます
stamina-note = { $n } 走から。前の走行から { $gap } 分より空いたら、休憩をはさんだ別の回として数えます。比べる相手は、時間帯とタイムと同じく、同じステージ・車を別の日に走った前後の走行です(上達の分を除くため)。{ $min } 走に足りない区切りは言い切りません。

# ---- 取り込みの注意(notice.rs・取り込み画面)
notice-heading = { $name }: 見出しを読めませんでした({ $error })
notice-read = { $name }: 読めませんでした({ $error })
notice-copy = { $name }: コピーできませんでした({ $error })
notice-car-spec = { $name }: 車両選択画面の車名 '{ $car }' が data/cars.csv にありません
notice-class = { $car }: data/cars.csv にクラスが見つかりません
notice-run-row = { $name }: 今回の走行の行を特定できませんでした(候補 { $n } 行)
notice-time = { $name }: タイムを読めませんでした
notice-time-file = { $name }: 撮影時刻をファイル名から読めず、ファイルの更新日時を使いました
notice-time-future = { $name }: 撮影時刻が未来です({ $time })
notice-time-early = { $name }: 撮影時刻が EA SPORTS WRC の発売前です({ $time })
notice-skipped-non-wrc = WRC の画面でない画像などが { $n } 枚あり、対象外にしました
notice-skipped-aspect = WRC の大きさ(16:9 など)でない画像が { $n } 枚あり、対象外にしました

# ---- 取り込み画面・一覧・エラーの文
check-no-splits = スプリット無し
check-no-standings = STANDINGS無し(タイムはスプリット合計)
check-dnf = リタイア(DNF)
check-missing = スプリット欠け({ $n }区間のみ)
check-mismatch = NG(合計不一致。スプリットのページ不足か読み間違い)
import-kind-vehicle = 車両選択
import-kind-service = サービスエリア
import-kind-loading = 読み込み中
import-kind-stages = ステージ一覧
import-kind-results = 結果画面
import-kind-other = その他の画面
import-check-note = { $stage } ・ { $car }: { $check }
cars-class-unknown = クラス不明
rally-unknown = ラリー不明
err-internal = 内部のエラーが起きました
index-empty = 記録がありません。メニューの「取り込み」で PS5 のスクショを取り込んでください。

# ---- 取り込みの直し方の一言(import_state)
hint-not-wrc = PS5 のスクショか確かめてください
hint-splits = SPLITS の『5-8』のページも撮ると埋まります
hint-car = 車両選択画面も撮ると、車名を照合できます
hint-time = ダウンロードした画像だと時刻がずれます

# ---- 区切り
sep-dot = ・

# ---- 取り込みの失敗(notice.rs・ocr・取り込みの殻)
notice-raw = { $error }
notice-cancelled = 取り込みを中止しました
notice-ort-missing = ONNX Runtime が見つかりません: { $path }(環境変数 TITANOKORYS_ORT で場所を指定してください)
notice-ocr-not-ready = OCR を準備できませんでした: { $error }
notice-ort-load = ONNX Runtime を読めません: { $path }: { $error }
notice-ocr-model-def = OCR のモデルの定義が見つかりません
notice-ocr-model-missing = OCR のモデルがありません: { $names }({ $dir } に置いてください。app/scripts/fetch_ocr_models.sh で取れます)
notice-ocr-init = OCR の初期化に失敗しました: { $error }
notice-ocr-run = OCR の実行に失敗しました: { $error }
notice-open-image = 画像を開けません: { $path }: { $error }
notice-no-file-name = ファイル名がありません: { $path }
notice-settings-save = 設定を保存できませんでした: { $error }
notice-pn-heading = 見出しが読めません
notice-pn-tbody = 表(<tbody>)が見つかりません
notice-pn-tbody-end = 表の終わり(</tbody>)が見つかりません
notice-pn-km = 距離を読めません: { $km }
notice-pn-roadbook-path = ロードブックのパスが正しくありません: { $path }
notice-pn-cache-page = キャッシュのページを読めません: { $path }: { $error }
notice-pn-fetch = ペースノートのページを取得できませんでした: { $url }: { $error }
notice-pn-read = ペースノートを読めません: { $path }: { $error }
notice-pn-not-found = ロードブックが見つかりません: { $path }(roadbook フォルダ、またはそれを含むフォルダを選んでください)
notice-pn-stages-missing = コース一覧(stages.csv)が見つかりません: { $path }
notice-pn-cache-path = キャッシュの場所が正しくありません: { $path }
car-unread = (読めず)
insights-car-unknown = 車不明
job-busy = 別の取り込み中です。終わってから押してください
job-internal = 内部のエラーで止まりました
import-need-folder = 取り込み元のフォルダを選んでください
import-err-folder-missing = フォルダが見つかりません: { $folder }
import-wrc-folder-failed = WRC 用のフォルダを作れませんでした: { $error }
import-open-failed = フォルダを開けませんでした: { $error }
db-version-new = この DB は v{ $v } です。新しい版の Titanokorys で作られたので、この版では開けません
db-version-old = この DB は v{ $v } です。Python 版で一度開いて v5 にしてから使ってください

# ---- 起動の失敗(殻のダイアログ)
startup-failed = Titanokorys を起動できませんでした: { $error }(詳しくは { $log } に書きました)
startup-failed-nolog = Titanokorys を起動できませんでした: { $error }
