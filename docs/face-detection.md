# MediaMind AI 人脸检测与人物聚类 需求文档

> 目标版本：v0.4
> 基线：v0.3.0
> 状态：需求评审通过，待实施
> 关联模块：`ai/`、`scanner/`、`thumbnail/`、`task/`、`db/`、`search/`、`App.tsx`

## 1. 背景与目标

现有能力已覆盖「按内容语义搜索素材」，但用户还有一个高频诉求：

- 「把手机里所有人的照片翻出来」
- 「这个人在哪些视频里出现过」
- 「找一下合影」

CLIP 语义向量能回答「有没有人」，但无法回答「是不是同一个人」，也无法把分散在数千个文件里的人脸归拢成组。

本功能在现有 AI 管线上增加**人脸检测 + 人物聚类**，产出一个可按人物浏览的相册，并让「含人脸」成为可筛选维度。

**不追求人脸身份识别**（不比对公开人脸库、不猜姓名），只做**同一台设备内的相似度归组**。

## 2. 范围

### 2.1 本期做

| 编号 | 需求 |
| --- | --- |
| F1 | 后台自动分析素材，检测人脸并提取特征，支持暂停、续跑、增量 |
| F2 | 侧边栏一级入口「人物」，网格展示自动聚类的人物分组 |
| F3 | 人物详情页展示该人物的全部图片与视频（视频定位到具体帧） |
| F4 | 全部媒体、搜索结果支持「含人脸」筛选 |
| F5 | 纠错：合并人物组、将人脸移出分组、忽略误检 |
| F6 | 详情页可显示人脸框与置信度 |

### 2.2 本期不做

| 不做项 | 原因 |
| --- | --- |
| 人脸身份识别 / 比对外部人脸库 | 涉及隐私与合规，产品定位为本地私有 |
| 自动推断真实姓名 | 不可靠且冒犯 |
| 年龄、性别、情绪等属性推断 | 非用户诉求，且有伦理风险 |
| 音频说话人分离 | 与本期目标无关 |

### 2.3 边界条件

- 素材必须已完成扫描（`media_asset` 有记录）。
- 视频只分析已抽取的关键帧（每视频 ≤ 100 帧，间隔 ≥ 2s），不为人脸单独解码视频。
- 人脸特征仅存于本地数据库，不上传。

## 3. 用户故事

| ID | 角色 | 故事 | 验收 |
| --- | --- | --- | --- |
| US-1 | 用户 | 我打开「人物」页，看到系统自动分好的人脸分组 | 页面上出现多个分组，每组有代表脸和素材数 |
| US-2 | 用户 | 我点开一个分组，看到这个人的所有照片和视频 | 网格展示，视频卡显示时间点 |
| US-3 | 用户 | 我能在全部媒体页只看「含人脸」的素材 | 打开开关后，无脸素材被过滤 |
| US-4 | 用户 | 系统把两个人分到一组时，我能把它们拆开 | 选中一条记录点击「移出此人」后生效 |
| US-5 | 用户 | 同一个人的两张脸被分成两组时，我能合并 | 点击「合并到…」并选择目标组后合并 |
| US-6 | 用户 | 海报上的假人脸被识别成人物时，我能忽略 | 标记忽略后不再出现在分组中 |

## 4. 功能需求

### 4.1 F1 自动分析任务

| 项 | 要求 |
| --- | --- |
| 触发 | 设置页开启「人脸分析」后启动；扫描完成后自动为新素材入队 |
| 任务类型 | 新增 `face_detect`（检测+特征）、`face_cluster`（聚类） |
| 可暂停 | 复用任务引擎的 `set_paused`，按 `task_type` 暂停 |
| 增量 | 已处理过的 `asset_id` 不重复处理；`model_id` 变化时重新处理 |
| 进度 | 通过 `scan-progress` 同级的 `face-progress` 事件推送，展示 已处理/总数 |
| 失败 | 单张失败不中断整体，记录到失败列表，支持重试（复用现有失败任务 UI） |

### 4.2 F2 人物页

| 项 | 要求 |
| --- | --- |
| 入口 | 侧边栏一级导航，位置在「合集」之后、「重复项」之前，图标 `Users` |
| 布局 | 响应式网格，每格显示代表脸缩略图、`人物 N` 标签、素材数角标 |
| 排序 | 默认按素材数降序 |
| 空态 | 未开启分析时提示「开启人脸分析」；分析中显示进度；完成但无结果显示「未检测到人脸」 |
| 分页 | 每页 40 组，滚动加载更多 |

### 4.3 F3 人物详情页

| 项 | 要求 |
| --- | --- |
| 路由 | `/people/:personId` |
| 内容 | 该人物的全部 `media_face` 对应的素材去重后以网格展示 |
| 视频标识 | 视频卡显示命中时间点 `mm:ss`，点击跳转到详情页对应帧 |
| 操作 | 「合并到…」「移出此人」「忽略此脸」 |
| 返回 | 面包屑返回人物列表 |

### 4.4 F4 人脸筛选

| 页面 | 交互 |
| --- | --- |
| 全部媒体 | 筛选栏新增「含人脸」开关，与「全部/图片/视频」并列；启用时仅显示 `EXISTS (media_face)` 的素材 |
| 搜索结果 | 结果上方新增「仅含人脸」复选框，前端过滤 |
| 人物筛选（可选扩展） | 侧边栏人物条目可直接作为筛选条件跳转到全部媒体 |

### 4.5 F5 纠错

| 操作 | 行为 |
| --- | --- |
| 移出此人 | 将该 `media_face.person_id` 置空，重新计入未归组 |
| 合并到… | 将源分组全部人脸改挂到目标分组，源分组删除，`face_count` 重算 |
| 忽略此脸 | `ignored = 1`，从分组与筛选中排除 |
| 撤销 | 以上操作记录到 `app_config` 的最近操作，支持 5 秒内撤销（P2 可选） |

### 4.6 F6 详情页人脸框

| 项 | 要求 |
| --- | --- |
| 展示 | 图片上叠加人脸框，悬停显示置信度 |
| 开关 | 详情页工具条开关，状态持久化到 `app_config` |
| 视频 | 仅在命中的关键帧上绘制 |

## 5. 数据模型

### 5.1 新增表

```sql
CREATE TABLE IF NOT EXISTS media_face (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    asset_id INTEGER NOT NULL,
    frame_id INTEGER,              -- NULL = 图片本身；非空 = 视频帧
    x REAL NOT NULL,               -- 归一化坐标，取值 0..1
    y REAL NOT NULL,
    w REAL NOT NULL,
    h REAL NOT NULL,
    det_score REAL NOT NULL,
    embedding BLOB,                -- 512 × f32，L2 归一化；NULL = 仅检测未提特征
    person_id INTEGER,             -- NULL = 未归组
    ignored INTEGER NOT NULL DEFAULT 0,
    model_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    FOREIGN KEY(asset_id) REFERENCES media_asset(id) ON DELETE CASCADE,
    FOREIGN KEY(frame_id) REFERENCES media_frame(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_face_asset  ON media_face(asset_id);
CREATE INDEX IF NOT EXISTS idx_face_person ON media_face(person_id);
CREATE INDEX IF NOT EXISTS idx_face_frame  ON media_face(frame_id);

CREATE TABLE IF NOT EXISTS person (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT,                     -- v0.4 不启用命名，UI 显示「人物 N」
    cover_face_id INTEGER,
    face_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_person_count ON person(face_count DESC);
```

### 5.2 Schema 迁移

- `SCHEMA_VERSION` 由 4 升到 5。
- 迁移使用 `CREATE TABLE IF NOT EXISTS`，对已有库幂等。
- 不修改既有表结构，避免影响已发布版本的数据库。

### 5.3 索引使用场景

| 索引 | 用途 |
| --- | --- |
| `idx_face_asset` | 详情页查某素材的人脸、`EXISTS` 筛选 |
| `idx_face_person` | 人物详情页拉取人脸 |
| `idx_face_frame` | 视频帧定位与清理 |
| `idx_person_count` | 人物页按素材数排序 |

## 6. 技术方案

### 6.1 模型选型

| 用途 | 模型 | 体积 | 输入 | 输出 |
| --- | --- | --- | --- | --- |
| 检测 | SCRFD-500M | ~2.5 MB | 640×640 | bbox + 5 landmark + score |
| 特征 | MobileFaceNet (w600k_mbf) | ~13 MB | 112×112 RGB | 512 维向量 |
| 对齐 | 相似变换（5 点） | 无模型 | 原图 + landmark | 112×112 对齐脸 |

选型理由：

- 两者均来自 InsightFace 生态，ONNX 导出成熟，CPU 推理快。
- 合计约 15 MB，远小于现有 CLIP 的 608 MB，下载负担小。
- 不新增 Rust 依赖，复用现有 `ort` 运行时。

模型通过现有 `manifest.json` 分发：新增两个 `ManifestModel` 条目，`id` 分别为 `face_det_scrfd500m` 与 `face_embed_mbf`，包含 `url` / `mirror_url` / `sha256` / `size`。校验值在实施时从模型源实测填入。

### 6.2 处理链路

```
扫描完成
  │
  ├─ 图片：读取原图 → 长边缩放到 1024 → 检测
  └─ 视频：读取已抽关键帧 JPEG（≤100 帧）→ 检测
        │
        ├─ score < 0.6 丢弃
        ├─ 人脸短边 < 40px 标记低质量（仍入库，不参与聚类）
        │
        ├─ 5 点 landmark 相似变换对齐到 112×112
        ├─ MobileFaceNet 提取 512 维 → L2 归一化
        └─ 写入 media_face
              │
              └─ 全量或增量达阈值 → face_cluster 任务
                    └─ DBSCAN(余弦距离, eps=0.4, min_samples=2)
                          ├─ 形成 person 分组
                          └─ 噪声点 person_id 保持 NULL
```

### 6.3 聚类算法

- 使用余弦距离矩阵做 DBSCAN（`eps = 0.4`，`min_samples = 2`）。
- 自行实现约 80 行，不引入新依赖。
- 复杂度 O(n²) 内存；按 5 万人脸上限设计，超过则分块处理。
- 聚类阈值写入 `app_config`，允许高级用户调整。
- 重聚类仅在「人脸总数变化超过 10%」或用户手动触发时执行，避免频繁抖动。

### 6.4 性能指标

| 场景 | 目标 |
| --- | --- |
| 单张图片（检测+特征） | P50 < 40ms，P95 < 120ms |
| 单个视频帧 | < 30ms |
| 首次全量（7000 素材 + 1.8 万帧，单线程） | < 15 分钟 |
| 首次全量（4 线程） | < 5 分钟 |
| 增量处理 100 个新素材 | < 10 秒 |
| 人物页首屏加载 | < 500ms |
| 数据库增量 | < 40 MB / 万张人脸 |

### 6.5 并发与资源

- 检测任务使用独立线程池，默认 4 线程，可在设置中调整。
- 与 AI 索引任务共用时降低并发到 2，避免 CPU 打满。
- 单张图片处理时限制内存：先缩放再检测，避免 4K 原图直接进模型。

## 7. 接口设计

### 7.1 Tauri 命令

| 命令 | 入参 | 返回 | 说明 |
| --- | --- | --- | --- |
| `start_face_analysis` | `{ force?: boolean }` | `{ queued: number }` | 入队待处理素材 |
| `get_face_stats` | — | `{ total_faces, assets_with_faces, person_count, pending, failed }` | 概览 |
| `list_people` | `{ limit, offset }` | `PersonSummary[]` | 人物列表 |
| `get_person` | `{ person_id }` | `PersonDetail` | 人物详情 |
| `get_person_assets` | `{ person_id, limit, offset }` | `MediaAsset[]` | 人物素材 |
| `merge_people` | `{ source_id, target_id }` | `void` | 合并 |
| `remove_face_from_person` | `{ face_id }` | `void` | 移出 |
| `ignore_face` | `{ face_id }` | `void` | 忽略 |
| `get_asset_faces` | `{ asset_id }` | `FaceBox[]` | 详情页人脸框 |
| `recluster_faces` | — | `{ person_count }` | 手动重聚类 |

### 7.2 事件

| 事件 | 载荷 |
| --- | --- |
| `face-progress` | `{ processed, total, current_file, phase }` |
| `face-completed` | `{ person_count, total_faces }` |

### 7.3 查询扩展

`get_assets`、`get_asset_count` 增加可选参数 `hasFace?: boolean`，SQL 追加：

```sql
AND EXISTS (SELECT 1 FROM media_face f WHERE f.asset_id = a.id AND f.ignored = 0)
```

## 8. UI 设计

### 8.1 导航结构

```
全部媒体
搜索
时间线
收藏
合集
人物        ← 新增
重复项
来源
任务
设置
```

### 8.2 人物页布局

```
┌──────────────────────────────────────────┐
│ 人物            已分析 1,284 张脸 / 37 人 │
│ [开始分析] [重新聚类]                     │
├──────────────────────────────────────────┤
│ ┌────┐ ┌────┐ ┌────┐ ┌────┐              │
│ │ 😀 │ │ 😀 │ │ 😀 │ │ 😀 │              │
│ │人物1│ │人物2│ │人物3│ │人物4│            │
│ │ 128 │ │ 96  │ │ 64  │ │ 52  │           │
│ └────┘ └────┘ └────┘ └────┘              │
└──────────────────────────────────────────┘
```

### 8.3 交互细节

| 场景 | 反馈 |
| --- | --- |
| 分析进行中 | 顶部进度条 + 当前文件名，侧边栏人物项显示进度点 |
| 无模型 | 引导下载，显示体积与预计耗时 |
| 空结果 | 「未检测到人脸，可能是素材中没有清晰人脸」 |
| 合并操作 | 二次确认，显示将要合并的人脸数量 |
| 大分组 | 网格虚拟滚动，避免一次渲染上千项 |

## 9. 任务拆分与验收

### P0 · 地基（可独立交付）

| ID | 任务 | 验收 | 涉及 |
| --- | --- | --- | --- |
| 0.1 | 模型清单新增 SCRFD + MobileFaceNet | 设置页可见、可下载、SHA 校验通过 | `models/manifest.json` |
| 0.2 | Schema v5 迁移建表 | 旧库升级不丢数据，新库建表成功 | `db/schema.rs` |
| 0.3 | 检测器封装 | 单图返回 bbox/landmark/score，单测覆盖 | 新增 `ai/face.rs` |
| 0.4 | `face_detect` 任务 | 7000 张图片可完整跑完，失败可重试 | `task/engine.rs`、`scanner/` |
| 0.5 | 「含人脸」筛选 | 全部媒体开关生效，计数正确 | `db/repository.rs`、`App.tsx` |

**P0 验收**：开启分析后能完整扫描素材并在「全部媒体」中筛出含人脸素材。

### P1 · 人物聚类

| ID | 任务 | 验收 | 涉及 |
| --- | --- | --- | --- |
| 1.1 | 特征提取与对齐 | 同一人不同照片余弦相似度 > 0.5 | `ai/face.rs` |
| 1.2 | DBSCAN 聚类 | 1 万人脸聚类 < 3 秒 | 新增 `ai/cluster.rs` |
| 1.3 | 人物页与详情页 | 分组可浏览，视频显示时间点 | `App.tsx`、`Sidebar.tsx` |
| 1.4 | 进度事件 | 分析过程实时可见 | `commands/face.rs` |

**P1 验收**：用户能看到自动分组的人物相册，点进去能看到该人物全部素材。

### P2 · 纠错

| ID | 任务 | 验收 | 涉及 |
| --- | --- | --- | --- |
| 2.1 | 合并人物 | 合并后源组消失，人脸数正确 | `db/repository.rs` |
| 2.2 | 移出 / 忽略 | 操作即时生效且持久化 | 同上 |
| 2.3 | 操作确认与撤销 | 误操作可回退 | `App.tsx` |

**P2 验收**：聚类错误可被用户修正，且修正结果在重聚类后保留。

### P3 · 增强

| ID | 任务 | 验收 | 涉及 |
| --- | --- | --- | --- |
| 3.1 | 详情页人脸框 | 图片上框准确，可开关 | `AssetDetail.tsx` |
| 3.2 | 按人物筛选素材 | 点击人物跳转全部媒体并过滤 | `App.tsx` |
| 3.3 | 聚类阈值设置 | 高级设置可调，附说明文案 | 设置页 |

## 10. 风险与对策

| 风险 | 影响 | 对策 |
| --- | --- | --- |
| 聚类串人 / 分裂 | 体验差，用户不信任 | 必须提供合并与移出；阈值可调；文档说明局限 |
| 侧脸、遮挡、小脸漏检 | 覆盖不全 | 降低 score 阈值下限并把低质量脸单列；UI 说明 |
| 误检（海报、雕像、屏幕） | 产生假人物 | 忽略操作；`min_samples=2` 让单张噪声不成组 |
| 大图内存峰值 | 崩溃 | 检测前缩放到长边 1024 |
| 首次分析耗时长 | 用户以为卡死 | 进度事件 + 可暂停 + 预计剩余时间 |
| 模型下载失败 | 功能不可用 | 复用镜像与重试；失败给出可操作提示 |
| 隐私顾虑 | 用户不开启 | 明确文案：分析完全本地、不上传；提供一键清除人脸数据 |
| 数据库膨胀 | 磁盘占用 | 每万张人脸约 40 MB；提供清理入口 |

## 11. 度量指标

| 指标 | 目标 |
| --- | --- |
| 人脸检测召回率（测试集） | ≥ 0.90 |
| 聚类纯度（人工抽检 100 组） | ≥ 0.85 |
| 首次全量分析耗时 | < 15 分钟（单线程） |
| 编辑距离类纠错操作数 | 平均每人 ≤ 2 次 |
| 崩溃率 | 0 |

## 12. 开放问题

| 编号 | 问题 | 待定 |
| --- | --- | --- |
| Q1 | 是否允许用户给人物命名（C 方案） | v0.5 再评估 |
| Q2 | 是否支持跨设备同步人脸数据 | 不做，违背本地优先 |
| Q3 | 视频是否需要更密的抽帧用于人脸 | 先复用现有 100 帧上限，看召回再定 |
| Q4 | 低质量人脸是否参与展示 | 默认展示但标记，不参与聚类 |

## 13. 附：与现有模块的衔接

| 现有模块 | 衔接方式 |
| --- | --- |
| `ai/runtime.rs` | 复用 ONNX session 管理与错误降级 |
| `ai/model.rs` | 模型清单新增条目，复用校验与导入 |
| `ai/download.rs` | 复用断点续传与镜像回退 |
| `task/engine.rs` | 新增 `face_detect` / `face_cluster` 任务类型 |
| `db/schema.rs` | Schema v5 迁移 |
| `db/repository.rs` | 新增 `FaceRepository`、`PersonRepository` |
| `search/hybrid.rs` | 可选：人脸筛选参与结果过滤 |
| `App.tsx` | 新增路由 `/people`、`/people/:id` |
| `Sidebar.tsx` | 新增一级导航项 |
| `AssetDetail.tsx` | 人脸框 overlay |
