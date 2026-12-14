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
| Scene | `scene`（`image`、`comparison`、`spatial`、`paths`）、`style`、輸入型別 | 純函式 `輸入 → Vec<LogItem>`。`LogItem` = entity path + `Primitive`，每個 `Primitive` 一對一對應同名的 Rerun archetype。只依賴 rerun 的路徑跳脫（`rerun::EntityPathPart`，用來組出與解析 entity path），不依賴其他 crate。所有「數量與位置」的單元測試都在這層。 |
| Rerun 對映 | `rerun_log` | `log_items(&RecordingStream, &[LogItem])`：把 primitive 轉成 `rerun::*` archetype 並記錄。`rerun` 的 archetype 與 `RecordingStream` 只在這層（與 `serve`）使用；scene 只用到路徑跳脫。`rerun` 鎖定 `=0.45.0`。 |
| 網頁伺服器 | `serve` | 在容器內啟動 Rerun gRPC 資料伺服器（`serve_grpc`）與網頁 viewer（`serve_web_viewer`），可同時錄製 `.rrd`。 |

輔助模組（不依賴 ROS）：`timeline`（request_id → 時間點）、`show`（顯示開關）。一次請求的流程：

```
items = *_items(root, 輸入…)                    // scene
items = show::filter_items(items, &show)         // 顯示開關
index = timeline.index(&request_id)              // request_id → 序號
rerun_log::log_items_at(rec, "request", index, &items)
```

輸入型別（`Frame`、`Segmentation`、`MaskComparison`、`ObjectGeometry`、`ObjectPose`、`PoseComparison`）是自己的型別，欄位對齊 vision_interfaces v0.1.0（`Segmentation` 對應 `SegmentationResult`）；ROS 外層只負責訂閱並轉成這些型別。物體由 (`prompt_name`, `instance_id`) 識別：`Segmentation` 帶一個 `prompt_name` 與多個 `Instance`（`instance_id`、`mask`、`bbox`、`confidence`），`ObjectGeometry`、`ObjectPose`、`PoseComparison` 各帶 `prompt_name`、`instance_id`，`MaskComparison` 的兩端是 `prompt_name_a`／`instance_id_a` 與 `prompt_name_b`／`instance_id_b`。`Frame` 只顯示 `color` 影像，depth 與 camera_info 在 v1 不顯示。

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

entity path 依 prompt 分組，有兩種寫法，都保證不同 prompt 不會共用同一個 path：

- **instance、object、pose comparison**：`{root}/{g}/instances/{id}`、`{root}/{g}/objects/{id}`、`{root}/{g}/pose_comparisons/{id}`。`prompt_name` 非空時 `{g}` 寫成 `prompts/{名稱}`；空名稱寫成 `unnamed_prompt`。兩者在不同的群組底下，名稱剛好是 `_` 或 `unnamed_prompt` 的 prompt 照常放在 `prompts/` 下，不會相撞。
- **mask comparison**：`{root}/comparisons/{sa}/{a}/{sb}/{b}`，`{a}`、`{b}` 是兩端的 `instance_id`。`prompt_name` 非空時 `{s}` 寫成 `prompt-{名稱}`；空名稱寫成 `unnamed_prompt`。非空名稱一定以 `prompt-` 開頭，所以兩者不會相撞。

`{名稱}` 用 Rerun entity path 的單段跳脫（`rerun::EntityPathPart`）：一般字元、`_`、中文原樣保留，只有 `/`、空白這類特殊字元加反斜線跳脫，Rerun 解析回來剛好是一段且等於原名。

| 輸入 | Entity path | Rerun archetype |
|---|---|---|
| `Frame` | `{root}` | `Image`（`color` 影像；Rgb8→RGB、Bgr8→BGR、Mono8→L，位元組原樣傳遞） |
| `Segmentation`（每個 instance） | `{root}/{g}/instances/{id}` | `AnnotationContext`（class 1 的標籤與顏色） |
| | `…/instances/{id}/mask` | `SegmentationImage`（非 0 → 1） |
| | `…/instances/{id}/bbox` | `Boxes2D`（一個框，含標籤；面積為 0 時不送） |
| `MaskComparison` | `{root}/comparisons/{sa}/{a}/{sb}/{b}/centroids` | `Points2D`（兩個質心，標籤 `{prompt_name} #{id}`，各自物體的顏色） |
| | `…/link` | `LineStrips2D`（A→B 連線，標籤 `{centroid_distance:.1} px`） |
| | `…/summary` | `TextDocument`（dx、dy、distance、hausdorff、gap、non_overlap、overlap、a_pixels、b_pixels，只列出有計算的指標） |
| `ObjectGeometry` | `{root}/{g}/objects/{id}/points` | `Points3D`（點雲，物體顏色） |
| | `…/objects/{id}/center` | `Points3D`（`centroid`，標籤 `{prompt_name} #{id}`） |
| | `…/objects/{id}/plane/outline` | `LineStrips3D`（中心投影到平面上的正方形外框，標籤 `inliers {plane_inlier_ratio:.2} rmse {plane_rmse:.3} m`） |
| | `…/objects/{id}/plane/normal` | `Arrows3D`（平面法向量，物體顏色） |
| `ObjectPose` | `{root}/{g}/objects/{id}/pose` | `Arrows3D`（x／y／z 軸，紅／綠／藍） |
| | `…/objects/{id}/pose/normal` | `Arrows3D`（`normal` 箭頭，物體顏色，無標籤） |
| `PoseComparison` | `{root}/{g}/pose_comparisons/{id}/target` | `Points3D`（目標位置 = 量測位置 − (dx, dy, dz)，物體顏色 alpha 128，標籤 `target`） |
| | `…/actual` | `Points3D`（量測位置，取自同一請求、同一 (`prompt_name`, `instance_id`) 的第一個 `ObjectPose`，物體顏色，標籤 `actual`） |
| | `…/offset` | `LineStrips3D`（目標→量測連線，黃色，標籤 `{distance:.3} m`） |
| | `…/summary` | `TextDocument`（dx、dy、dz、distance，單位 m） |

範例（`root` 為 `camera/image` 或 `scene`；測試 `core/tests/readme_paths.rs` 確認每一行都由對應的 scene 函式產生）：

```entity-path-examples
camera/image/prompts/cup/instances/1
camera/image/prompts/cup/instances/1/mask
camera/image/prompts/杯子/instances/2/bbox
camera/image/prompts/a\/b/instances/4/bbox
camera/image/unnamed_prompt/instances/3/mask
camera/image/comparisons/prompt-cup/1/prompt-bowl/2/centroids
camera/image/comparisons/prompt-cup/1/unnamed_prompt/3/link
camera/image/comparisons/unnamed_prompt/3/prompt-bowl/2/summary
scene/prompts/cup/objects/1/points
scene/prompts/cup/objects/1/center
scene/prompts/cup/objects/1/plane/outline
scene/prompts/cup/objects/1/plane/normal
scene/prompts/cup/objects/1/pose
scene/prompts/cup/objects/1/pose/normal
scene/unnamed_prompt/objects/3/pose
scene/prompts/cup/pose_comparisons/1/target
scene/prompts/cup/pose_comparisons/1/actual
scene/prompts/cup/pose_comparisons/1/offset
scene/unnamed_prompt/pose_comparisons/3/summary
```

座標：2D 是影像像素（原點左上、y 向下）；3D 是相機光學座標系（REP 103/105：x 右、y 下、z 前），單位公尺。
每個 instance／物件是獨立的 entity，所以重疊的 mask 都看得到，也可以個別開關。

## 顯示規則 [暫定]

**標籤與數字格式**
- instance 標籤：`{prompt_name} #{id} {confidence:.2}`；`prompt_name` 為空時寫成 `#{id} {confidence:.2}`，前面不留空格。例（測試確認由 `segmentation_items` 產生）：

```label-examples
cup #1 0.87
red cup #2 0.50
#3 0.87
```

- 物體標籤（mask 比對的質心、`ObjectGeometry` 的 center）：`{prompt_name} #{id}`，空名稱 → `#{id}`。
- 信心值非有限（NaN、±inf）→ `?`；有限值**不 clamp**（負值或大於 1 照原樣顯示，方便看出上游錯誤）。
- 像素距離 `{:.1} px`、公尺距離 `{:.3} m`；非有限 → `?`。
- 四捨五入後為 0 的數字不帶負號：`-0.00001` → `0.0 px`／`0.000 m`／信心值 `0.00`。

**顏色**
- instance／物件顏色：固定 10 色調色盤 `PALETTE`（不透明），依 (`prompt_name`, `instance_id`) 決定，同一個物體在每一幀、每種輸入都同色。
- mask 比對：兩個質心各用自己物體的顏色（和該 instance 的 mask／bbox 一致）；連線用 Rerun 預設色。
- 姿態軸：x 紅、y 綠、z 藍；`pose/normal` 箭頭用物體顏色。姿態比對：actual 用物體顏色，target 同色 alpha 128，連線黃色。

**略過與防護**
- bbox 的 `w == 0 || h == 0`（空 mask 的 bbox 全為 0）→ 不送 bbox，mask 仍送出。
- mask 與原始影像同尺寸（vision_interfaces doc/msg/Instance.md）；核心不檢查。
- 點雲中任一座標非有限的點會被丟掉；全部丟掉時不送 points。
- `ObjectGeometry.center` 非有限 → 不送 center 與平面；`Plane.d` 非有限，或法向量為 0／非有限 → 不送平面。
- `ObjectPose.position` 非有限，或四元數為 0／非有限 → 不送 pose。四元數會先正規化，且不會因分量過大而溢位。
- `PoseComparison`：找不到對應的 `ObjectPose`、量測位置非有限，或 target 超出 f32 範圍 → 只送 summary（非有限數字顯示 `?`）。dx、dy、dz 有限但 distance 非有限 → 照樣畫點和線，標籤 `? m`。
- `MaskComparison`：質心 a 或 b 非有限 → 不送 centroids 與 link，summary 照送；質心有限但 `centroid_distance` 非有限 → link 標籤 `? px`。未計算的值（長度為 NaN、像素數為 −1）不列入 summary；全部未計算時 summary 為 `(no metrics)`。
- f64 → f32 溢位成 ±inf 也算非有限。
- labels／colors 為空時不送該 component（Rerun 用預設值）。

**輸入契約（不檢查，由呼叫端保證）**
- 同一則訊息內物體識別唯一：(`prompt_name`, `instance_id`)、mask 比對的兩端組合、姿態比對的 (`prompt_name`, `instance_id`)。重複時 entity path 會相撞，後者蓋掉前者。
- `geometry_items` 與 `pose_items` 共用 `{root}/{g}/objects/{id}`，兩者要給同一個 root，同一物件的幾何和姿態才會在同一個 entity 下。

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
| `masks` | `true` | `…/instances/{id}`（AnnotationContext）與 `…/instances/{id}/mask` |
| `boxes` | `true` | `…/instances/{id}/bbox` |
| `mask_comparisons` | `true` | `comparisons/{sa}/{a}/{sb}/{b}/` 下的 centroids、link、summary |
| `point_clouds` | `true` | `…/objects/{id}/points` |
| `centers` | `true` | `…/objects/{id}/center` |
| `planes` | `true` | `…/objects/{id}/plane/outline`、`plane/normal` |
| `poses` | `true` | `…/objects/{id}/pose`、`pose/normal` |
| `pose_comparisons` | `true` | `…/pose_comparisons/{id}/` 下的 target、actual、offset、summary |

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

核心的 config／style struct **沒有 `Default`**（D50）：預設值只在 `config/visualizer.param.yaml`（`serve.*`、`record.*`、`timeline.*`、`show.*`、`style.*`），型別與範圍由 `schema/visualizer.schema.json` 檢查；node 讀取這些參數並建出核心 struct 的部分隨 ROS 訂閱層加入。參數檔只放範例值（`public_host: localhost`、`record.dir: /tmp/visualizer`），實際部署的主機名或 IP 放在部署參數檔或用 `-p` 覆寫。下表的預設值是暫定的。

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

參數 `record.*`：`enabled` 與 `dir`。`dir` 是錄製目錄，必須是非空的絕對路徑，schema 拒絕相對路徑與舊的 `record.path`；範例值 `/tmp/visualizer` 只是範例。node 每次啟動在 `dir` 下建立 `visualizer-<UTC 時間 YYYYmmddTHHMMSSZ>.rrd`，當作 `RecordConfig.path`：重開錄製不會因為檔案已存在而失敗，也不依賴 node 的工作目錄；核心「檔案已存在就拒絕」的規則不變。node 讀取參數並組出檔名隨 ROS 訂閱層加入。

## ROS node 與 topic

ROS 2 外層是 ROS 套件 `node_ros`（`ros/`，來自範本 ros_node-rs）裡的 node `visualizer`：`ros2 launch node_ros visualizer.launch.xml`（可加 `deploy_param_file:=<部署參數檔>`）。

只有輸入 port，依語意命名：`frame`、`segmentation`、`mask_comparisons`、`object_geometries`、`object_poses`、`pose_comparisons`，沒有輸出 port；同一模組的 port 名稱在輸入與輸出之間不重複。每個 port 的 topic 名稱是參數 `topics.input.<port>`（預設 `~/input/<port>`），QoS 是 `qos.input.<port>.{reliability,durability,history,depth}`，預設值只在 `config/visualizer.param.yaml`，schema 是 `schema/visualizer.schema.json`。

訂閱本身（訊息型別與轉成核心型別）要等 ycpss91255-lab/vision_interfaces 的訊息型別，之後補上。

`request_id` 時間對齊、顯示開關、`.rrd` 錄製在核心已完成（見上方各節），對應的參數（`timeline.*`、`show.*`、`record.*`）已在 `config/visualizer.param.yaml` 與 schema 中；node 宣告並讀取這些參數隨 ROS 訂閱層加入。

## 程式說明（依模組）

程式碼不留註解；原本寫在 doc comment 的說明整理在這裡，修改的理由寫在 commit 訊息。

### `lib.rs`

visualizer 核心：把 vision 輸出（自己的輸入型別，不依賴 ROS，D9）轉成 Rerun 顯示物件。`input` 與 `vec3` 不公開，輸入型別由 crate 根目錄重新匯出。

### `input`：輸入型別

對應 vision_interfaces#1，ROS 外層負責把訊息轉成這些型別。

- `PixelFormat`：彩色影像接受的 `sensor_msgs/Image` encoding（`Rgb8`、`Bgr8`、`Mono8`），各有固定的每像素位元組數。
- `InputError`：輸入 buffer 被拒的原因。`DataLength`：`data.len()` 不等於 `width * height * channels`；`Overflow`：`width * height * channels` 超出 `usize`。長度檢查一律用 checked arithmetic。
- `ColorImage::new`：驗證過、緊密排列（沒有 row padding）的彩色或單色影像；`data.len() == width * height * channels(format)` 才成功。
- `Mask::from_mono8`：驗證過的 mono8 mask，0 = 背景、非 0 = 前景；`data.len() == width * height` 才成功。
- `BBox`：軸對齊的框，單位像素，原點左上，x = 欄、y = 列。
- `Instance`：`Segmentation` 中的一個物件，欄位為 `instance_id`、`mask`、`bbox`、`confidence`（對應 vision_interfaces v0.1.0）。`instance_id` 與所屬 `Segmentation` 的 `prompt_name` 一起決定 entity path、標籤與顏色；`mask` 必填，是 mono8，值為 0／255。
- `Frame`：一張相機影像（對應 vision_interfaces `Frame`），影像在 `color` 欄位。
- `Segmentation`：一個 prompt 在一次請求中的分割結果（對應 vision_interfaces `SegmentationResult`），`prompt_name` 可為空。同一次請求的不同 prompt 可以有相同的 `instance_id`。
- `Point2`：像素座標（影像座標，y 向下）。
- `CentroidDelta`：mask A、B 的質心與位移，正負號 = B − A。
- `MaskComparison`：兩個 instance 的 mask 比對（對應 `mask_compare_core::Comparison`），兩端各以 (`prompt_name_*`, `instance_id_*`) 識別。長度類指標（`f64`）為 NaN、像素數（`i64`）為負值，表示該指標沒有計算。
- `Plane`：平面 `normal · p + d = 0`（相機光學座標系，公尺）。
- `ObjectGeometry`：物件點雲、中心與選用的擬合平面（相機光學座標系，公尺）。
- `ObjectPose`：物件姿態，位置（公尺）、四元數 `[x, y, z, w]` 與 `normal` 向量。
- `PoseComparison`：一個物件的目標與實際位置差，`dx`／`dy`／`dz` = `actual − target`（公尺，只算 xyz），`distance` 是距離。
- 每個輸出型別的 `request_id` 是它所屬的請求，同一次請求的所有輸出 id 相同。

### `scene`：Scene 層

純函式，把輸入轉成 `LogItem`（entity path + primitive）。每個 `Primitive` 一對一對應同名的 Rerun archetype，由 `rerun_log` 負責對映；scene 只用到 rerun 的路徑跳脫與解析（`paths`），不使用 archetype 或 `RecordingStream`。子模組依輸入分：`image`（Frame、SegmentationResult）、`comparison`（MaskComparison）、`spatial`（ObjectGeometry、ObjectPose、PoseComparison）；entity path 佈局 [暫定] 在 `paths`。

- `Rgba`：顏色 `[r, g, b, a]`。
- `LogItem`：要記錄什麼（`primitive`）與記錄在哪裡（`path`，Rerun entity path）。
- `ColorModel`：`Image` primitive 的通道排列（Rerun `ColorModel`），`L` 是單通道亮度。
- `Primitive` 各變體：
  - `Image`：影像位元組原樣傳遞。
  - `SegmentationImage`：0 = 背景、1 = 這個 instance。
  - `AnnotationContext`：替下層的 `SegmentationImage` 上色、加標籤。
  - `Boxes2D`：每個框一筆，像素座標，原點左上。
  - `Points2D`、`LineStrips2D`：每個點／每條線一筆，像素座標。
  - `TextDocument`：純文字。
  - `Points3D`、`LineStrips3D`：每個點／每條線一筆，公尺，相機光學座標系。
  - `Arrows3D`：每個箭頭一筆（`origins[i]` + `vectors[i]`），公尺。
  - `labels`／`colors`：每個元素一筆，或只給一筆套用到全部元素，或為空表示用 Rerun 預設值。

#### `scene::image`：2D 影像

- `frame_items`：在 `root` 送出一個 `Image`。
- `segmentation_items`：依輸入順序，每個 instance 一定送 annotation context 與 mask，再送 bbox（只在面積非 0 時；空 mask 的 bbox 全為 0，沒有東西可畫）。標籤用 `style::label_text`，顏色用 `style::object_color`，兩者都以 `(prompt_name, instance_id)` 決定。
- instance 的像素在它自己的 `SegmentationImage` 裡是 class 1（0 = 背景）。
- bbox 座標用 `u32 as f32`，只在 2^24 以內是精確值。

#### `scene::comparison`：mask 比對

- `comparison_items`：依輸入順序，每組比對先送質心與連線（只在 `centroid_a`、`centroid_b` 都是有限值時），再一定送 summary。
- 質心標籤用 `style::object_text`，顏色用 `style::object_color`，兩端各以自己的 `(prompt_name, instance_id)` 決定；連線標籤是 `style::px_text(centroid_distance)`。
- 像素位置轉成 f32；非有限（含 f64 → f32 溢位）視為沒有該點。
- summary 每個有計算的指標一行，順序固定（dx、dy、distance、hausdorff、gap、non_overlap、overlap、a_pixels、b_pixels）；長度為 NaN、像素數為負值的指標省略，全部省略時寫 `(no metrics)`。

#### `scene::spatial`：3D 輸入

相機光學座標系，公尺。

- `geometry_items`：依輸入順序，每個物件送點雲（濾掉非有限的點後還有點時）、中心、平面外框與法向量（平面有效時）。中心非有限 → 不送中心也不送平面，因為平面外框是以中心定位。顏色用 `style::object_color`，中心標籤用 `style::object_text`；平面外框標籤為 `inliers {plane_inlier_ratio:.2} rmse {plane_rmse:.3} m`。
- 平面外框：把中心投影到平面上，畫一個正方形外框，加上法向量箭頭。平面退化（法向量為 0／非有限，或 `d` 非有限）→ 不送。外框四角為 `c + h·(su·u + sv·v)`。
- 平面內的正交基底 `(u, v)`：對單位法向量 `n`，`u = normalize(n × X̂)`；當 `n` 與 X̂ 夾角在約 25° 以內（`|n·X̂| > 0.9`）改用 `n × Ŷ`，所以外積不會退化（單位 `n` 時 `|n × helper| ≥ sqrt(1 − 0.9²) > 0`，正規化不會失敗）。
- `pose_items`：依輸入順序，每個姿態把 x／y／z 三軸送成一個 `Arrows3D`（`pose`），長度 `style.axis_length`，四元數為 0／非有限或位置非有限 → 不送；位置有限且 `normal` 可正規化時，另送一個 `normal` 箭頭（`pose/normal`，物體顏色，長度 `style.axis_length`）。
- `pose_comparison_items(root, comparisons, poses)`：依輸入順序，每組比對以同一 `request_id`、同一 (`prompt_name`, `instance_id`) 的第一個 `ObjectPose` 為量測位置，目標位置 = 量測位置 − (dx, dy, dz)。兩者都是有限值時送目標點（物體顏色經 `style::target_color` 變半透明，標籤 `target`）、量測點（物體顏色，標籤 `actual`）與 offset 線（`POSE_OFFSET_COLOR`，標籤 `style::metres_text(distance)`）；找不到量測姿態或位置非有限時三者都不送。summary（dx、dy、dz、distance，單位 m）一定送。

#### `scene::paths`：entity path 佈局 [暫定]

scene 層送出的每個 path 都在這裡組出，`kind_of_path` 也在這裡把它解析回來，所以佈局只需改一處。`root` 一律由呼叫端決定。

- `instance`、`object`、`pose_comparison`：`{root}/{g}/instances/{id}`、`{root}/{g}/objects/{id}`、`{root}/{g}/pose_comparisons/{id}`。
  - 非空 `prompt_name` → `{g}` = `prompts/{escaped}`。`{escaped}` 是 `rerun::EntityPathPart::escaped_string()` 的單段跳脫：一般字元與非 ASCII 字元原樣保留，`/`、空白、`%` 等標點加反斜線，Rerun 解析回來剛好是一段且等於原名。結尾的 `\` 改寫成 `\u{005C}`，因為 Rerun 0.45 的 tokenizer 在跳脫過的 `\\` 之後會把下一個 byte 也當成被跳脫，吃掉後面的 `/`。
  - 空 `prompt_name` → `{g}` = `unnamed_prompt`；名稱是 `_` 或 `unnamed_prompt` 的 prompt 照常放在 `prompts/` 下，不會衝突。
- `comparison`：`{root}/comparisons/{sa}/{a}/{sb}/{b}`，`{a}`、`{b}` 是兩端的 `instance_id`；非空 `prompt_name` → `{s}` = `prompt-{名稱}` 整段跳脫，空名稱 → `unnamed_prompt`。非空名稱一定以 `prompt-` 開頭，所以兩者不會相撞。
- 葉段（接在 `{id}` 段或 comparison 的 `{b}` 段後）：`mask`、`bbox`、`centroids`、`link`、`summary`、`points`、`center`、`plane/outline`、`plane/normal`、`pose`、`pose/normal`、`target`、`actual`、`offset`。
- `child(base, leaf)` = `{base}/{leaf}`。
- `kind_of_path`：依上述佈局由 path 判斷種類（用 `rerun::EntityPath` 解析、取回未跳脫的段），從尾端讀起所以任何 `root` 都適用；會試一段與兩段的葉（`plane/outline`、`pose/normal`）。comparison 認 `comparisons/{sa}/{a}/{sb}/{b}/{centroids|link|summary}`。`instances/{id}` 本身是 mask 的 annotation context，歸為 mask。instance 只從尾端解析 `instances/{id}[/mask|/bbox]`，不受 prompt 名稱內容影響，所以看起來像 path 段的 prompt 名稱也不會判斷錯誤。不是這個模組組出的 path → `None`；影像 item 就在 `root`，沒有可辨認的 path，由呼叫端依 primitive 判斷。

### `vec3`：向量與四元數輔助

scene 層用的最小 f64 三維向量／四元數函式，不依賴外部 crate。

- `normalize`：單位向量；`a` 為 0 或非有限 → `None`。`normalize_with_norm` 另外回傳 `|a|`。可以拿來除的 norm 必須是有限且非 0。
- `to_f32`：窄化轉型，超出 f32 範圍變成 ±inf；`to_finite_f32`：轉型後任一分量非有限（NaN、±inf、超出 f32 範圍）→ `None`。
- `quat_axes`：四元數 `[x, y, z, w]` 先正規化，回傳旋轉矩陣的三個 column（x̂、ŷ、ẑ 的像）；四元數為 0 或非有限 → `None`。正規化前先除以最大分量的絕對值，平方時才不會溢位（例如分量為 1e200）。

### `style`：顯示樣式 [暫定]

顏色、標籤與數字格式、3D 大小集中在一處，方便修改。

- `PALETTE`：固定調色盤（不透明）。
- `object_color(prompt_name, id)`：物體的顏色，用於 segmentation instance、mask 比對兩端的質心、`ObjectGeometry`（點雲、中心、平面）、姿態 `normal` 箭頭與姿態比對。以 `prompt_name` 的 FNV-1a 雜湊決定調色盤起點，再依 id 依序取色：同一個 `(prompt, id)` 在每一幀都同色，同一 prompt 下連續 id 顏色不同。先在 u32 取餘數，索引不受 `usize` 寬度影響。
- `target_color(color)`：同色、alpha 改為 128，用於姿態比對的目標點。
- `AXIS_COLORS`：姿態軸 x、y、z 的顏色（紅、綠、藍）；`POSE_OFFSET_COLOR`：目標 → 實際連線（黃）。
- `POSE_TARGET_LABEL`／`POSE_ACTUAL_LABEL`：姿態比對目標點與量測點的標籤（`target`、`actual`）。
- `AXIS_LABELS`：姿態軸標籤，順序同 `AXIS_COLORS`。
- `id_text`：`"#{id}"`，物件與 instance 名稱中的 id 部分。
- `object_text(prompt_name, id)`：`"{prompt_name} #{id}"`；`prompt_name` 為空 → `"#{id}"`。用於 mask 比對的質心標籤與 3D 中心標籤。
- `label_text(prompt_name, id, confidence)`：`object_text` 後接 `fixed_text(confidence, 2)`，例 `cup #3 0.87`；`prompt_name` 為空 → `"#{id} {confidence:.2}"`；信心值非有限 → `?`；有限值不 clamp。
- `px_text`：`"{value:.1} px"`，非有限 → `"? px"`；`metres_text`：`"{value:.3} m"`，非有限 → `"? m"`。
- `fixed_text`：`decimals` 位小數，非有限 → `?`；四捨五入後為 0 的值不帶負號（`-0.00001` → `0.0`）。
- `Style3D`：3D 顯示大小（公尺），沒有 `Default`，值來自參數（預設值見「參數與暫定預設值」）。`plane_half_size` 是平面外框邊長的一半，`axis_length` 是姿態軸、平面法向箭頭與姿態 `normal` 箭頭的長度。`validate()`：兩欄都必須是有限且 > 0，否則 `StyleError` 指出第一個不合格的欄位。

### `show`：顯示開關 [暫定]

依種類過濾 scene item 的開關（D38），在記錄前套用。

- `ShowConfig`：每種 item 一個開關，沒有 `Default`，值來自參數（預設全開）。`shows(kind)` 回傳該種類是否顯示。
- `ItemKind`：scene item 的種類，與 `ShowConfig` 的開關一一對應；`Mask` 包含 mask 影像與替它上色的 annotation context。
- `kind_of`：影像依 primitive 判斷（它在呼叫端的 `root`），其他依 `scene::paths` 的 entity path 佈局判斷；認不出 → `None`。
- `filter_items`：保留開啟種類的 item，維持原順序；認不出種類的 item 一律保留。

### `timeline`：request_id 時間點 [暫定]

request_id → sequence index，讓同一次請求的所有輸出共用一個時間點（D14）。

- `RequestTimeline::new(capacity)`：`capacity` 是記得幾個 request id，必須 > 0，否則 `TimelineError::ZeroCapacity`。
- `index(request_id)`：第一次看到 → 下一個序號（0、1、2…），再看到 → 同一個序號；空 id → `None`，不消耗序號。
- 最多記得 `capacity` 個 id，最早看到的先忘（FIFO）；被忘掉的 id 再出現會拿到新序號，序號不重複使用。

### `rerun_log`：Rerun 對映層

把 scene 的 `LogItem` 轉成 `rerun::*` archetype 並記錄到 `RecordingStream`。`rerun` 的 archetype 與 `RecordingStream` 只在這層與 `serve` 使用；scene 只用到 rerun 的路徑跳脫與解析（見 `scene::paths`）。

- `log_items`：依序把每個 item 在它的 entity path 記成一列；遇到第一個失敗就停止。
- `log_items_at`：同 `log_items`，但全部記在 sequence `timeline` 的同一點：`Some(i)` → 值 `i`；`None` → 這些 item 關閉該 timeline，只用 log time 記錄。Rerun 的 sequence 值是 i64，超過 `i64::MAX` 的序號實務上不會出現，飽和到 `i64::MAX`。
- 每個 item 一次 `rec.log`，`Primitive` 中每個非空欄位都會送出；共用的 `labels`／`colors` 對每個有這兩欄的變體都以同樣方式附加，空向量就不送該 component（Rerun 改用預設值）。
- `LogError`：`Item` = 在 `path` 記錄 item 失敗；`Timeline` = timeline 名稱不合法（例如空字串）。

### `serve`：網頁伺服器

Rerun gRPC 資料伺服器（`serve_grpc`）+ 網頁 viewer（`serve_web_viewer`），兩個 port [暫定]。瀏覽器先從 web port 載入 viewer，再連到 `?url=` 給的 gRPC URL。

- `ServeConfig`：沒有 `Default`（D50），值來自參數。`bind_ip` 是容器內監聽位址（例 `"0.0.0.0"`）；`public_host` 是**瀏覽器**用的主機名／IP（另一台電腦不能用 `localhost`）；`web_port` 是網頁 viewer HTTP port；`grpc_port` 是 Rerun gRPC 資料 port；`memory_limit` 是給晚加入的瀏覽器用的伺服器端緩衝，例 `"25%"` 或 `"1GB"`。
- `grpc_url` = `rerun+http://{public_host}:{grpc_port}/proxy`；`viewer_url` = `http://{public_host}:{web_port}/?url={percent-encoded grpc_url}`。percent-encode 只保留 ASCII 英數字與 `-._~`（RFC 3986 unreserved）。
- `ServeError`：`AppId`（`app_id` 不是合法的 Rerun application id）、`MemoryLimit`（不合法的 memory limit）、`GrpcPort`（gRPC port 綁不到，例如已被占用）、`WebViewer`（網頁 viewer HTTP 伺服器啟動失敗）、`Grpc`（建立 gRPC recording stream 失敗）、`Record`（`.rrd` 檔無法建立：已存在或目錄不存在）、`Flush`（flush 到 sink 失敗）。
- `Server`：執行中的伺服器，drop 時停止。`recording()` 是要記錄的 stream，資料送到 gRPC 伺服器；`flush()` 阻塞到目前為止記錄的資料都到達每個 sink（含 `.rrd` 檔），不用 drop 伺服器就能讀到。
- `RecordConfig`：是否以及在哪裡把所有記錄寫成 `.rrd`，沒有 `Default`（D50）；`path` 的上層目錄必須已存在。
- `start`：啟動網頁 viewer 與 gRPC 資料伺服器。`start_with_recording`：同 `start`，`record.enabled` 時同一條 recording stream 也寫入 `RecordConfig.path`（gRPC 與檔案同時；node 由參數 `record.dir` 組出這個路徑，見「參數與暫定預設值」）；drop `Server` 時 flush 並關閉檔案。
- 啟動順序與防護：
  - 先檢查錄製檔不存在，任何東西啟動前就失敗；建立時再以 `create_new` 原子地檢查一次，永不覆寫。
  - rerun 的 gRPC sink 在背景執行緒綁 port，失敗只寫 log，所以這裡先試綁 port；試綁後釋放到 rerun 綁定之間有小小的 race，固定設定的 port 可接受。
  - 網頁 viewer 同步綁 port，被占用時在這裡就回報。
  - viewer 頁面從 web port 載入，所以 gRPC 伺服器要允許這個 origin（rerun 預設只允許 localhost／127.0.0.1／rerun.io）。
  - 錄製檔最後才建立，兩個伺服器都啟動後才建，啟動失敗不留檔案。
  - rerun 0.45 沒有以公開路徑匯出 `WebViewerServer` 型別，`Server` 持有它只是為了 drop。

### `core/examples/demo.rs`：示範程式

啟動 Rerun 網頁 viewer，每秒送一組合成的 vision 輸出（沒有單元測試）。設定只來自環境變數，程式內沒有預設值，由 `just serve` 設定：

- `VIZ_BIND_IP`、`VIZ_PUBLIC_HOST`、`VIZ_WEB_PORT`、`VIZ_GRPC_PORT`、`VIZ_MEMORY_LIMIT`。
- `VIZ_TIMELINE`：每次請求的輸出共用一個時間點的 sequence timeline。
- `VIZ_SHOW_<KIND>` = `0` | `1`，每個 `ShowConfig` 欄位一個：`VIZ_SHOW_IMAGE`、`VIZ_SHOW_MASKS`、`VIZ_SHOW_BOXES`、`VIZ_SHOW_MASK_COMPARISONS`、`VIZ_SHOW_POINT_CLOUDS`、`VIZ_SHOW_CENTERS`、`VIZ_SHOW_PLANES`、`VIZ_SHOW_POSES`、`VIZ_SHOW_POSE_COMPARISONS`；其他值或未設定都是錯誤。
- 選用 `VIZ_RECORD_PATH`：有設且非空時，所有內容也錄到這個 `.rrd`（目錄必須存在）。

3D 顯示大小與 timeline capacity 是示範專用的值。Ctrl+C 會直接結束行程、不執行 destructor，所以每次送出後都 flush，錄製檔才會完整到最後一次請求。合成資料：RGB 漸層影像（x 方向紅、y 方向綠、藍隨時間位移）、與 bbox 同範圍的全圖 mono8 mask、約 1 m 前方一個放在繞 x 軸傾斜平面上的物件，以及平面上 11×11 的點雲。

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
