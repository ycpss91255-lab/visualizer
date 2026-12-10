# visualizer
Generic visualisation component: draw images, masks, boxes, point clouds, planes and poses for humans to inspect (not vision-specific)

把 vision pipeline 的輸出（影像、分割 mask、bbox、mask 比對、點雲、平面、姿態、姿態比對）畫成 [Rerun](https://rerun.io) 的顯示物件，用瀏覽器就能看（D51）。
visualizer 只負責顯示：**不修改、也不回傳任何資料給 pipeline**；不是 pipeline 的一個步驟，不需要排程器整合（D43）。
不做使用者帳號或存取控制：網址對能連到這台主機的人都是公開的。

規格：ycpss91255-lab/visualizer#1。標示 **[暫定]** 的項目是暫時的選擇，之後可能會改。

## 架構

```
ROS 2 topic ──(ROS 外層，待範本)──▶ 核心輸入型別 ──scene──▶ LogItem ──rerun_log──▶ RecordingStream ──serve──▶ 瀏覽器
```

核心 crate `core/`（`visualizer_core`）**不依賴 ROS**（D9），分兩層：

| 層 | 模組 | 內容 |
|---|---|---|
| Scene | `scene`（`image`、`comparison`、`spatial`、`paths`）、`style`、輸入型別 | 純函式 `輸入 → Vec<LogItem>`。`LogItem` = entity path + `Primitive`，每個 `Primitive` 一對一對應同名的 Rerun archetype。不依賴任何 crate，所有「數量與位置」的單元測試都在這層。 |
| Rerun 對映 | `rerun_log` | `log_items(&RecordingStream, &[LogItem])`：把 primitive 轉成 `rerun::*` archetype 並記錄。只有這層（與 `serve`）依賴 `rerun`（鎖定 `=0.45.0`）。 |
| 網頁伺服器 | `serve` | 在容器內啟動 Rerun gRPC 資料伺服器（`serve_grpc`）與網頁 viewer（`serve_web_viewer`），可同時錄製 `.rrd`。 |

輔助模組（不依賴 ROS）：`timeline`（request_id → 時間點）、`show`（顯示開關）。一次請求的流程：

```
items = *_items(root, 輸入…)                    // scene
items = show::filter_items(items, &show)         // 顯示開關
index = timeline.index(&request_id)              // request_id → 序號
rerun_log::log_items_at(rec, "request", index, &items)
```

輸入型別（`Frame`、`Segmentation`、`MaskComparison`、`ObjectGeometry`、`ObjectPose`、`PoseComparison`）是自己的型別，對應 vision_interfaces#1；ROS 外層只負責訂閱並轉成這些型別。

## 網址與 port

```sh
source ~/vision_ws/env.sh
just serve                       # 示範：每秒送出一組合成資料
just web_port=8080 serve         # 覆蓋 port
PUBLIC_HOST=192.168.1.20 just serve
```

啟動後會印出 `viewer_url`，從**另一台電腦**的瀏覽器開啟即可看到即時畫面：

```
http://{public_host}:{web_port}/?url={percent-encoded grpc_url}
grpc_url = rerun+http://{public_host}:{grpc_port}/proxy
```

例：`http://192.168.1.20:9090/?url=rerun%2Bhttp%3A%2F%2F192.168.1.20%3A9876%2Fproxy`

| 設定 | 預設 [暫定] | 說明 |
|---|---|---|
| web port | `9090` | 網頁 viewer（HTTP） |
| gRPC port | `9876` | Rerun 資料串流 |
| `PUBLIC_HOST` | 主機的第一個 IP（`hostname -I`） | **瀏覽器**用來連線的主機名或 IP；不能用 `localhost`，因為瀏覽器在另一台電腦上 |
| bind IP | `0.0.0.0` | 容器內監聽的位址 |
| memory limit | `25%` | 伺服器端緩衝，讓晚加入的瀏覽器也看得到先前的資料 |

**為什麼是兩個 port：** Rerun 0.45 的網頁 viewer 是靜態網頁（web port），載入後再依 `?url=` 連到另一個 gRPC port 取資料。issue 寫的是「一個 HTTP port」，這個落差已回報（規格缺口 6），目前先做成兩個可設定的 port。devel 容器用 host 網路（`setup.toml` 的 `[network] mode = "host"`），兩個 port 直接開在主機上。

示範程式 `core/examples/demo.rs` 只從環境變數讀設定（程式內沒有預設值）：`VIZ_BIND_IP`、`VIZ_PUBLIC_HOST`、`VIZ_WEB_PORT`、`VIZ_GRPC_PORT`、`VIZ_MEMORY_LIMIT`、`VIZ_TIMELINE`，以及選用的 `VIZ_RECORD_PATH`，由 `just serve` 設定。

## 可顯示的資料與 entity path [暫定]

`root` 由呼叫端決定（ROS 層／參數），核心沒有寫死。示範程式用 `camera/image`（2D）與 `scene`（3D）。

| 輸入 | Entity path | Rerun archetype |
|---|---|---|
| `Frame` | `{root}` | `Image`（Rgb8→RGB、Bgr8→BGR、Mono8→L，位元組原樣傳遞） |
| `Segmentation`（每個 instance） | `{root}/instances/{id}` | `AnnotationContext`（class 1 的標籤與顏色；只在有 mask 時） |
| | `{root}/instances/{id}/mask` | `SegmentationImage`（非 0 → 1；只在有 mask 時） |
| | `{root}/instances/{id}/bbox` | `Boxes2D`（一個框，含標籤；面積為 0 時不送） |
| `MaskComparison` | `{root}/comparisons/{a_id}-{b_id}/centroids` | `Points2D`（A、B 兩個質心，標籤 `A #{a_id}`、`B #{b_id}`） |
| | `…/link` | `LineStrips2D`（A→B 連線，標籤 `{distance:.1} px`） |
| | `…/summary` | `TextDocument`（dx、dy、distance、boundary_distance、non_overlap_pixels，未提供的省略） |
| `ObjectGeometry` | `{root}/objects/{id}/points` | `Points3D`（點雲，instance 顏色） |
| | `{root}/objects/{id}/center` | `Points3D`（中心點，標籤 `#{id}`） |
| | `{root}/objects/{id}/plane/outline` | `LineStrips3D`（中心投影到平面上的正方形外框） |
| | `{root}/objects/{id}/plane/normal` | `Arrows3D`（法向量） |
| `ObjectPose` | `{root}/objects/{id}/pose` | `Arrows3D`（x／y／z 軸，紅／綠／藍） |
| `PoseComparison` | `{root}/pose_comparisons/{id}/target` | `Arrows3D`（目標姿態軸，半透明） |
| | `…/actual` | `Arrows3D`（實際姿態軸，不透明） |
| | `…/offset` | `LineStrips3D`（目標→實際連線，黃色，標籤 `{distance:.3} m`） |
| | `…/summary` | `TextDocument`（dx、dy、dz、distance，單位 m） |

座標：2D 是影像像素（原點左上、y 向下）；3D 是相機光學座標系（REP 103/105：x 右、y 下、z 前），單位公尺。
每個 instance／物件是獨立的 entity，所以重疊的 mask 都看得到，也可以個別開關。

## 顯示規則 [暫定]

**標籤與數字格式**
- instance 標籤：`"{label} {confidence:.2}"`，例 `cup 0.87`；label 為空 → `#{id} 0.87`。
- 信心值非有限（NaN、±inf）→ `?`；有限值**不 clamp**（負值或大於 1 照原樣顯示，方便看出上游錯誤）。
- 像素距離 `{:.1} px`、公尺距離 `{:.3} m`；非有限 → `?`。
- 四捨五入後為 0 的數字不帶負號：`-0.00001` → `0.0 px`／`0.000 m`／信心值 `0.00`。

**顏色**
- instance／物件顏色：固定 10 色調色盤 `PALETTE[id % 10]`（不透明），同一個 id 在每一幀、每種輸入都同色。
- mask 比對：A 質心 `[255,64,64]`、B 質心 `[64,160,255]`；連線用 Rerun 預設色。
- 姿態軸：x 紅、y 綠、z 藍；姿態比對的目標軸 alpha 128，連線黃色。

**略過與防護**
- bbox 的 `w == 0 || h == 0`（空 mask 的 bbox 全為 0）→ 不送 bbox，mask 仍送出。
- mask 與原始影像同尺寸（vision_interfaces doc/msg/Instance.md）；核心不檢查。
- 點雲中任一座標非有限的點會被丟掉；全部丟掉時不送 points。
- `ObjectGeometry.center` 非有限 → 不送 center 與平面；`Plane.d` 非有限，或法向量為 0／非有限 → 不送平面。
- `ObjectPose.position` 非有限，或四元數為 0／非有限 → 不送 pose。四元數會先正規化，且不會因分量過大而溢位。
- `PoseComparison`：target／actual 的 position 非有限 → 不送該組軸與 offset 線，summary 照送（非有限數字顯示 `?`）。
- `MaskComparison`：質心 a 或 b 非有限 → 不送 centroids 與 link，summary 照送；三個指標都是 None → 不送 summary。
- f64 → f32 溢位成 ±inf 也算非有限。
- labels／colors 為空時不送該 component（Rerun 用預設值）。

**輸入契約（不檢查，由呼叫端保證）**
- 同一則訊息內 id 唯一：instance id、mask 比對的 (a_id, b_id)、姿態比對 id。重複時 entity path 會相撞，後者蓋掉前者。
- `geometry_items` 與 `pose_items` 共用 `{root}/objects/{id}`，兩者要給同一個 root，同一物件的幾何和姿態才會在同一個 entity 下。

## request_id 時間對齊 [暫定]

同一次請求（同一個 `request_id`）的所有輸出都記錄在 sequence timeline 的**同一個時間點**（D14），在 Rerun 裡拖時間軸時會一起出現。

- `RequestTimeline::new(capacity)`：第一次看到的 request_id 依序得到 0、1、2…；再看到同一個 id 回傳同一個序號。
- 只記得最近 `capacity` 個 id（先進先出）。被忘掉的 id 再出現時會得到**新的**序號，序號不重複使用。`capacity` 為 0 → `TimelineError`。
- 空的 request_id → 沒有序號：`log_items_at(.., None, ..)` 會關掉這條 timeline，只用 log time 記錄。
- timeline 名稱是參數（示範與 `just serve` 用 `request`），核心沒有寫死。
- 所有輸入型別都有 `request_id`，ROS 層用它查序號。

| 參數 | 暫定預設 | 說明 |
|---|---|---|
| timeline 名稱 | `request` | Rerun sequence timeline 名稱（`just serve` 的 `timeline` 變數 → `VIZ_TIMELINE`） |
| timeline capacity | `64` | 記得幾個 request_id；要大於「同一請求的輸出最晚多久才全部到齊」期間會出現的請求數 |

## 顯示開關 ShowConfig [暫定]

`show::filter_items(items, &show)` 在記錄前依種類過濾，保持原本順序；認不出種類的 item 一律保留。種類由 entity path 判斷（規則和產生路徑的程式同在 `scene/paths.rs`），影像則依 primitive 判斷。**預設全部開啟**（`ShowConfig` 沒有 `Default`，預設值寫在這裡，之後放 param.yaml）。

| 欄位 | 預設 | 控制的 item |
|---|---|---|
| `image` | `true` | `Frame` 影像 |
| `masks` | `true` | `instances/{id}`（AnnotationContext）與 `instances/{id}/mask` |
| `boxes` | `true` | `instances/{id}/bbox` |
| `mask_comparisons` | `true` | `comparisons/{a}-{b}/` 下的 centroids、link、summary |
| `point_clouds` | `true` | `objects/{id}/points` |
| `centers` | `true` | `objects/{id}/center` |
| `planes` | `true` | `objects/{id}/plane/outline`、`plane/normal` |
| `poses` | `true` | `objects/{id}/pose` |
| `pose_comparisons` | `true` | `pose_comparisons/{id}/` 下的 target、actual、offset、summary |

## `.rrd` 錄製 [暫定]

`serve::start_with_recording(app_id, &cfg, &RecordConfig { enabled, path })`：開啟時，同一條 recording stream 同時送到 gRPC（即時畫面）和 `.rrd` 檔。

- `path` 的上層目錄必須已存在，否則回傳 `ServeError::Record`（不會 panic）；關閉時與 `start` 完全相同，不建立檔案。
- `Server` 被 drop 時會 flush 並關閉檔案。示範程式每次請求後都會 `flush_blocking()`，因為 Ctrl+C 會直接結束行程，不會執行 drop。
- 錄製沒有檔案大小上限，長時間錄製請留意磁碟空間。

用 `just serve` 錄製：`RECORD_PATH` 是**容器內**的路徑，repo 掛載在 `/src/ros_node-rs`：

```sh
mkdir -p recordings
RECORD_PATH=/src/ros_node-rs/recordings/demo.rrd just serve    # 檔案在 repo 的 recordings/demo.rrd
```

`RECORD_PATH` 沒設或為空 → 不錄製。`*.rrd` 已列在 `.gitignore`。

**用 Rerun 網頁 viewer 回放：**
- 打開 Rerun 網頁 viewer（<https://rerun.io/viewer>，版本要和 `rerun` crate 的 `0.45.0` 相容），把 `.rrd` 檔拖進頁面，或用左上角選單開啟檔案。（驗收關卡：這一步需人工確認。）
- 或在有安裝 Rerun 0.45 的電腦執行 `rerun recordings/demo.rrd`。
- 回放時拖 `request` 時間軸，即可逐一查看每次請求的完整輸出。

## 參數與暫定預設值

核心的 config／style struct **沒有 `Default`**（D50）：預設值之後放在 `config/visualizer.param.yaml`（待 ros_node-rs 範本），由 ROS 層載入並傳進核心。下表的預設值是暫定的，目前只用在示範程式與 `just serve`。

`Style3D`（3D 顯示大小，公尺；ROS 層載入參數時呼叫 `Style3D::validate()`，兩欄都必須是有限且 > 0）：

| 欄位 | 暫定預設 | 說明 |
|---|---|---|
| `plane_half_size` | `0.15` | 平面外框邊長的一半 |
| `axis_length` | `0.1` | 姿態軸與平面法向箭頭的長度 |

`ServeConfig`（網頁伺服器）：

| 欄位 | 暫定預設 | 說明 |
|---|---|---|
| `bind_ip` | `0.0.0.0` | 容器內監聽位址 |
| `public_host` | 主機第一個 IP | 瀏覽器連線用的主機名／IP |
| `web_port` | `9090` | 網頁 viewer port |
| `grpc_port` | `9876` | gRPC 資料 port |
| `memory_limit` | `25%` | 伺服器端緩衝上限 |

`RecordConfig`（`.rrd` 錄製）：

| 欄位 | 暫定預設 | 說明 |
|---|---|---|
| `enabled` | `false` | 是否錄製（`just serve`：`RECORD_PATH` 非空即開啟） |
| `path` | （無） | 輸出檔路徑，上層目錄必須存在 |

## ROS node 與 topic

ROS 2 外層是 ROS 套件 `node_ros`（`ros/`，來自範本 ros_node-rs）裡的 node `visualizer`：`ros2 launch node_ros visualizer.launch.xml`（可加 `deploy_param_file:=<部署參數檔>`）。

只有輸入 port，依語意命名：`frame`、`segmentation`、`mask_comparisons`、`object_geometries`、`object_poses`、`pose_comparisons`，沒有輸出 port；同一模組的 port 名稱在輸入與輸出之間不重複。每個 port 的 topic 名稱是參數 `topics.input.<port>`（預設 `~/input/<port>`），QoS 是 `qos.input.<port>.{reliability,durability,history,depth}`，預設值只在 `config/visualizer.param.yaml`，schema 是 `schema/visualizer.schema.json`。

訂閱本身（訊息型別與轉成核心型別）要等 ycpss91255-lab/vision_interfaces 的訊息型別，之後補上。

`request_id` 時間對齊、顯示開關、`.rrd` 錄製在核心已完成（見上方各節）；要接到 ROS 參數（param.yaml）則要等範本。

## 開發

全部在 Docker 內執行，主機不跑 cargo。映像由範本 ros_node-rs 的 `Dockerfile` 建立（ROS 2 Humble＋Rust，`setup.toml` 設定 `RUST_VERSION`）。

```sh
source ~/vision_ws/env.sh
just test     # devel-test 映像：test/bats/unit（含 cargo test --workspace）、repo、image 三組 bats
just lint     # devel 映像：cargo fmt --all --check + cargo clippy --workspace --all-targets --locked -- -D warnings
just build    # devel 映像：cargo build
just serve    # 示範伺服器（見「網址與 port」），在 devel 映像內執行
```

### CI gate

`.github/workflows/main.yaml` 來自範本：base 的 build-worker 建置 `visualizer` 映像（linux/amd64、linux/arm64，`BASE_IMAGE` 與 `RUST_VERSION` 跟 `setup.toml` 相同），打 tag 時由 release-worker 發布。

- 觸發：`pull_request`、`merge_group`、push 到 `main`、tag `v*`。
- 必要 check 是 job **`gate`**：確認建置成功後，在 Docker 內跑 `just test` 與 `just lint`，跟本機完全相同。
- `test/bats/repo/` 檢查 workflow 的觸發條件、`gate` job 與 build args。

開發流程是嚴格 TDD（red → green → refactor），測試先於實作 commit。
