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
| 網頁伺服器 | `serve` | 在容器內啟動 Rerun gRPC 資料伺服器（`serve_grpc`）與網頁 viewer（`serve_web_viewer`）。 |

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

**為什麼是兩個 port：** Rerun 0.45 的網頁 viewer 是靜態網頁（web port），載入後再依 `?url=` 連到另一個 gRPC port 取資料。issue 寫的是「一個 HTTP port」，這個落差已回報（規格缺口 6），目前先做成兩個可設定的 port。兩個 port 都要從容器對外開放（`just serve` 已加上 `-p`）。

示範程式 `core/examples/demo.rs` 只從環境變數讀設定（程式內沒有預設值）：`VIZ_BIND_IP`、`VIZ_PUBLIC_HOST`、`VIZ_WEB_PORT`、`VIZ_GRPC_PORT`、`VIZ_MEMORY_LIMIT`，由 `just serve` 設定。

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

## ROS 訂閱與 topic（待範本）

ROS 2 外層（rclrs 訂閱，轉成核心型別）要等 ycpss91255-lab/ros_node-rs#1（node 範本）與 ycpss91255-lab/vision_interfaces#1（訊息型別）完成後才會加入。
預計訂閱的訊息：`Frame`、`SegmentationResult`、`MaskComparison`、`ObjectGeometry`、`ObjectPose`、`PoseComparison`；topic 名稱依 node 規範（ros_node-rs#2）可覆蓋，確定後補在這裡。

尚未實作（issue 的後續切片）：以 `request_id` 對齊同一次請求的輸出到同一時間點（D14）、錄製 `.rrd`（路徑與開關由參數決定）、由參數選擇要顯示的內容（D38）。

## 開發

全部在 Docker 內執行，主機不跑 cargo。映像 `visualizer-dev:interim` 由 `docker/dev.Dockerfile` 建立（`rust:1-bookworm` + rustfmt／clippy），範本完成前暫用。

```sh
source ~/vision_ws/env.sh
just test     # cargo test --workspace（核心單元測試，不需 ROS）
just lint     # cargo fmt --all --check + cargo clippy --workspace --all-targets -- -D warnings
just serve    # 示範伺服器（見「網址與 port」）
```

`just build-image` 會被上述 recipe 自動呼叫（Docker 有快取）。
開發流程是嚴格 TDD（red → green → refactor），測試先於實作 commit。
