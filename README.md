<p align="center">
  <img src="src-tauri/icons/icon.png" alt="MediaMind AI" width="80" />
</p>

# MediaMind AI

> Local-first AI Media Search & Management
> 本地优先的 AI 图片/视频搜索与管理桌面软件

[![Tauri](https://img.shields.io/badge/Tauri-2.12-blue)](https://tauri.app/)
[![React](https://img.shields.io/badge/React-19-cyan)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-6-blue)](https://www.typescriptlang.org/)
[![Rust](https://img.shields.io/badge/Rust-1.92-orange)](https://www.rust-lang.org/)
[![SQLite](https://img.shields.io/badge/SQLite-FTS5-green)](https://www.sqlite.org/)
[![License](https://img.shields.io/badge/License-Apache%202.0-blue)](LICENSE)

## 一句话定位

**在你所有硬盘里，用自然语言找到任何一张照片或视频。**

> "找我 2023 年在海滩看日落的照片"
> "帮我放孩子在草地上跑的视频"

MediaMind AI 是一款完全本地运行的桌面应用。你的素材、元数据和 AI 索引 **永远不会上传到任何服务器**。

---

## 📥 下载安装

最新安装包见 [Releases](https://github.com/xssdmx/MediaMind-AI/releases)：

| 平台 | 安装包 | 说明 |
|---|---|---|
| Windows 10/11 | `.msi` / `.exe` | 内置 AI 运行时，支持语义搜索、人脸、自动标签 |
| macOS (Apple Silicon) | `.dmg` | 内置 AI 运行时 |
| Linux (x86_64) | `.deb` / `.AppImage` | 不含 AI 运行时，需自行以 `--features ai` 构建 |

AI 模型不随安装包分发，首次使用请在 `Settings → AI Models` 一键下载（支持断点续传与
SHA-256 校验）。

---

## ✨ 核心特性

### 🔍 AI 搜索
- **自然语言搜索**: 用一句话描述你想找的内容
- **前缀语法**: `type:video after:2024-01 in:旅行 has:subtitle`，中英文别名均可（`文件夹:` / `目录:`）
- **混合排序**: CLIP 语义 0.60 + 关键词 0.25 + 元数据 0.15 联合评分，结果附带分项分数
- **中英文字幕检索**: 命中台词直接定位到视频时间点
- **搜索历史**: 最近 100 条，去重 + 同前缀输入自动合并
- **More-like-this**: 基于向量找相似照片/视频

### 👤 人脸与人物（0.6.0）
- 本地人脸检测（SCRFD-500M）+ MobileFaceNet 512 维特征，全程离线
- DBSCAN 自动聚类成「人物」，可命名、合并、移出某张脸、忽略误检、拖拽排序
- 人物可作为搜索与智能集合的条件（例如「某人的全部视频」）

### 🏷️ AI 自动标签（0.7.0）
- **零样本 CLIP 打标**: 直接复用索引阶段已存的图片向量，不重复推理
- **可编辑词表**: 16 个内置中英候选词（风景 / 美食 / 人像 / 建筑…），支持增删改提示词
- **可调节**: 相似度阈值（0.05–0.6）与单个素材最多标签数（1–12）
- **AI / 手动标签共存**: 同表存储、互不覆盖，详情页可单条删除或按当前设置重新生成

### 🧩 智能集合（0.6.0）
- 规则驱动：媒体类型、标签（任一 / 全部）、日期区间、目录、人物、是否含字幕
- 打开即实时求值，新素材自动归入，无需手动维护

### 💾 多硬盘管理
- 加一块硬盘就能搜一块硬盘
- 拔掉的硬盘自动标记 offline，重新插入恢复
- 硬盘 ID 稳定识别，不丢失索引

### 🏗️ 零侵入索引
- **原始文件永不移动、永不复制、永不删除**
- 只存 SQLite 索引 + 缩略图
- 支持 100,000+ 图片 / 10,000+ 视频
- 增量扫描：只处理新文件
- 性能模式：节能 / 均衡 / 极速，按机器负载切换并发

### 📸 元数据 & 去重
- EXIF: 相机型号/ISO/光圈/快门/焦距/GPS
- 感知哈希: 精确去重 (SHA-256) + 相似图 (pHash/dHash)
- 视频: ffprobe 分辨率/时长/帧率/编码
- 关键帧提取: 视频自动抽帧用于语义搜索
- 电影信息: 文件名 / 容器 tags / `.nfo` 解析标题、年份、导演、演员

### 🎯 界面
- **时间轴**: 按日期瀑布流浏览
- **收藏 & 集合**: 打星 / 自建素材集合
- **重复检测**: 一键清理重复文件
- **批量导出**: 复制选中素材到目标目录

### 🛡️ 隐私优先
- **100% 本地运行** — 无云端依赖
- **AI 模型本地推理** — ONNX Runtime 跑在你的机器上
- **纯开源栈** — Tauri/Rust/SQLite，不藏黑盒

---

## 🧱 技术架构

```
┌─────────────────────────────────────────────────────────┐
│                   Frontend (React 19)                   │
│  ┌───────────┐ ┌──────────┐ ┌────────────────────┐    │
│  │ Zustand   │ │ Router   │ │ 13 Routes + 11 Cmp │    │
│  │ 7 stores  │ │ v7       │ │ (Tailwind + Lucide)│    │
│  └───────────┘ └──────────┘ └────────────────────┘    │
│            Tauri IPC (invoke)           Window Events  │
├─────────────────────────────────────────────────────────┤
│                Backend (Rust / Tauri 2)                 │
│  ┌───────────────────────────────────────────────────┐ │
│  │                  Commands (100+)                   │ │
│  │ sources/assets/search/tasks/collections/faces/tags │ │
│  └─────────────┬─────────────────────────────────────┘ │
│                │                                        │
│  ┌─────────────▼────┐  ┌──────────────┐  ┌───────────┐ │
│  │   QueryParser    │  │  TaskEngine  │  │  Scanner  │ │
│  │ natural language │  │ queue+worker │  │ walkdir+  │ │
│  │ + prefix filters │  │ progress+pause│  │ increment │ │
│  └─────────────┬────┘  └──────┬───────┘  └─────┬─────┘ │
│  ┌─────────────▼──────────────▼──────────────────▼─────┐│
│  │        HybridSearch (semantic + keyword + meta)      ││
│  └────────────────────────┬───────────────────────────┘│
│  ┌────────────────────────▼───────────────────────────┐│
│  │      ai / metadata / thumbnail / subtitle           ││
│  │  CLIP (search + auto-tag) / SCRFD + MobileFaceNet   ││
│  │  EXIF / pHash / dHash / FFmpeg keyframe / SRT-ASS   ││
│  └────────────────────────┬───────────────────────────┘│
│  ┌────────────────────────▼───────────────────────────┐│
│  │           SQLite (WAL + FTS5 + trigram)             ││
│  │  media_asset / media_frame / media_embedding        ││
│  │  media_face / person / tag / smart_collection       ││
│  │  search_history / media_task / ai_model             ││
│  └────────────────────────────────────────────────────┘│
└─────────────────────────────────────────────────────────┘
```

### 技术栈

| 层 | 技术 | 说明 |
|---|---|---|
| 前端框架 | React 19 + Vite 8 | SPA + Hot Module Reload |
| UI | Tailwind CSS 3 | 深色主题 + 响应式网格 |
| 图标 | lucide-react | 现代线框风格 |
| 状态管理 | Zustand 5 | 零 boilerplate |
| 路由 | react-router-dom v7 | 13 个路由 |
| Rust 框架 | Tauri 2.12 | 单二进制 / 体积 < 20MB |
| 异步 | Tokio | 任务引擎 + 文件扫描 |
| 数据库 | SQLite + rusqlite | WAL + 事务 + FTS5 / trigram |
| 图片处理 | image 0.25 + exif 0.5 | EXIF + resize + pHash |
| AI 推理 | ONNX Runtime | CLIP ViT-B/32（图文向量、自动标签） |
| 人脸 | ONNX Runtime | SCRFD-500M 检测 + MobileFaceNet 512 维 |
| 聚类 | 自实现 DBSCAN | 人脸按余弦距离聚类成人物 |
| 视频 | FFmpeg (CLI sidecar) | 关键帧抽取 + 字幕提取 |

---

## 📂 目录结构

```
MediaMind-AI/
├── src-tauri/                   # Rust 后端
│   ├── src/
│   │   ├── lib.rs               # Tauri 入口 + AppState + invoke_handler
│   │   ├── main.rs              # main 二进制入口
│   │   ├── error.rs             # MediaMindError 统一错误
│   │   ├── db/                  # SQLite 层
│   │   │   ├── schema.rs        # 建表 SQL (19 表, schema v8)
│   │   │   ├── models.rs        # 类型定义
│   │   │   ├── database.rs      # 连接/事务/备份
│   │   │   └── repository.rs    # Repository 数据访问
│   │   ├── scanner/             # 文件扫描
│   │   ├── metadata/            # EXIF + 感知哈希
│   │   ├── thumbnail/           # 缩略图生成
│   │   ├── fs/                  # 多硬盘卷管理
│   │   ├── ai/                  # CLIP 向量 / 人脸 / 自动标签
│   │   │   ├── embedding.rs     # 图文向量
│   │   │   ├── face.rs          # 人脸检测 + 特征
│   │   │   ├── cluster.rs       # DBSCAN 人物聚类
│   │   │   ├── tagger.rs        # 零样本自动标签
│   │   │   └── tag_settings.rs  # 标签词表与阈值
│   │   ├── search/              # 查询解析 + 混合检索
│   │   ├── video/               # 抽帧 / 字幕 / 电影信息
│   │   ├── task/                # 后台任务队列
│   │   └── commands/            # Tauri IPC (100+)
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── capabilities/default.json
│
├── src/                         # React 前端
│   ├── App.tsx                  # 主路由 + 13 个路由
│   ├── api/index.ts             # 100+ Tauri invoke 封装
│   ├── stores/index.ts          # Zustand 状态 (7 个 store)
│   ├── types/index.ts           # TypeScript 类型
│   ├── components/              # 11 个 UI 组件
│   ├── hooks/                   # 自定义 hooks
│   └── main.tsx
│
├── public/                      # 静态资源
├── LICENSE                      # Apache-2.0
└── README.md
```

---

## 🚀 快速开始

### 前置条件

| 项目 | 最低版本 | 安装方式 |
|---|---|---|
| Node.js | ≥ 18 | [nodejs.org](https://nodejs.org/) |
| npm | ≥ 9 | 随 Node.js |
| Rust | ≥ 1.77 | [rustup.rs](https://rustup.rs/) |
| FFmpeg | 可选（视频支持） | 见下方 |

**Linux (Debian/Ubuntu)** — Tauri 必需:
```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev libssl-dev pkg-config
```

**macOS**: 自动安装 WebKit，只需 Xcode Tools
```bash
xcode-select --install
```

**Windows**: WebView2 Runtime (Win11 已预装，Win10 需手动安装)

### 安装

```bash
# 1. Clone
git clone https://github.com/xssdmx/MediaMind-AI.git
cd MediaMind-AI

# 2. 安装前端依赖
npm install

# 3. 开发模式 (同时启动前端 + 后端)
npm run tauri:dev

# 4. 生产构建
npm run tauri:build
```

### 启用视频支持 (可选)

```bash
# macOS
brew install ffmpeg

# Ubuntu/Debian
sudo apt-get install ffmpeg

# Windows (winget)
winget install Gyan.FFmpeg
```

### 启用 AI 搜索 (可选)

模型是**独立资源**，不打包进安装包。应用内置了可直接一键下载的模型清单，无需手动找文件：

| 模型 | 用途 | 体积 |
|---|---|---|
| CLIP ViT-B/32（OpenAI, MIT） | 语义搜索、AI 自动标签 | 约 608 MB |
| SCRFD-500M（InsightFace） | 人脸检测 | 约 2.4 MB |
| MobileFaceNet（InsightFace buffalo_s） | 人脸特征 | 约 13 MB |

1. **一键下载（推荐）**：打开 `Settings → AI Models`，点 `Download` 即可。下载支持
   断点续传、自动重试、SHA-256 校验与原子安装，进度实时显示；可随时 Verify / Remove。
   清单中的 URL 固定到 Hugging Face 的不可变 commit，并带镜像回退。
2. **手动导入**：点 `Import...` 选择 `.onnx` 与 `tokenizer.json`，会复制到模型目录。
3. **自定义清单**：在 `Settings → AI Models` 填写 manifest 地址并 Fetch，
   可替换为自建模型源。

模型目录：`~/.local/share/MediaMind-AI/models/`（macOS 为
`~/Library/Application Support/MediaMind-AI/models/`）。
目录内的 `manifest.json` 优先于内置清单，可独立更新，无需重新发布客户端：

```json
{
  "schema_version": 1,
  "models": [
    {
      "id": "clip-vit-b32",
      "version": "1.0.0",
      "display_name": "CLIP ViT-B/32",
      "files": [
        {
          "name": "vision_model.onnx",
          "filename": "clip_vit_b32_image.onnx",
          "url": "https://example.com/vision_model.onnx",
          "mirror_url": "https://mirror.example.com/vision_model.onnx",
          "sha256": "<64位SHA256>",
          "size": 350000000
        }
      ],
      "license": "MIT",
      "license_url": "https://...",
      "source_url": "https://...",
      "model_card_url": "https://..."
    }
  ]
}
```

SHA-256 必须针对**最终发布的 ONNX 文件**计算，不能沿用原始 `.pt` 的哈希。
正式版本建议对 manifest 做数字签名。许可证与第三方声明见应用内
`Settings → Licenses & notices`。

启用本地推理需使用 `ai` feature 构建：

```bash
npm run tauri:dev -- --features ai
npm run tauri:build -- --features ai
```

未启用 `ai` feature、模型缺失或下载失败时，应用正常运行，语义搜索自动回退到
关键词 + 元数据匹配（搜索结果页会明确提示）。

### 视频索引（长电影优化）

视频抽帧不再是固定 30 帧。`Settings → Video Indexing` 可配置：

| 设置 | 默认 | 说明 |
|---|---|---|
| 采样模式 | 快速 | 快速=均匀定位；场景检测=单次完整解码后按切镜抽帧 |
| 每片最大帧数 | 240 | 30–600，直接决定存储与耗时 |
| 最小采样间隔 | 2 秒 | 短视频不会抽得过密 |
| 帧宽度 | 320px | CLIP 输入为 224px，320 保留余量 |
| 去重阈值 | 5 | dHash 汉明距离，越大去重越激进 |
| 保留帧图片 | 开 | 关闭后只存向量与时间戳，节省空间 |
| 低优先级 | 开 | 每 10 帧让出一次，长电影不阻塞缩略图任务 |

2 小时电影默认约 240 帧、5~6MB（缩略图 + 向量），快速模式通常 1–3 分钟；
场景检测需要完整解码，约 5–20 分钟，因此不是默认选项。

视频任务运行在独立 worker 中，不会阻塞照片缩略图/向量任务；进度会在顶部状态条
实时显示。详情页可对单个视频手动 **Re-index**。

同时会本地提取：

- **字幕**：同目录 `.srt/.ass/.ssa/.vtt` 外挂字幕，以及内嵌文本字幕轨；写入
  `media_transcript` 并建立 FTS5（trigram，支持中文），搜索命中后直接返回时间点。
- **电影信息**：从文件名（`Inception.2010.1080p...`）、内嵌容器 tags、Kodi/Jellyfin
  风格 `.nfo` 提取标题、年份、导演和演员；全部本地解析，不请求在线服务。

---

## 🔤 搜索语法与排序

搜索框同时接受**自然语言**和**前缀语法**，解析结果会在输入框下方以条件 chip 展示，
可单独删除某个条件。

| 写法 | 含义 |
|---|---|
| `2024` / `2024年` | 指定年份 |
| `3月` | 任意年份的 3 月 |
| `去年` / `上周` / `3天前` | 相对时间区间 |
| `after:2024-01-01` / `since:` | 晚于该时间 |
| `before:2024-06` / `until:` | 早于该时间 |
| `type:video` / `video` / `photos` | 媒体类型 |
| `in:旅行` / `folder:` / `文件夹:` / `目录:` | 目录片段 |
| `has:subtitle` | 仅含有字幕的素材 |
| `字幕:台词` | 在字幕文本中检索 |

排序采用联合评分，语义只在能带来更强命中时占主导，关键词结果不会被语义结果挤掉：

```
最终得分 = max( 0.60×语义 + 0.25×关键词 + 0.15×元数据 , 语义 , 0.9×关键词 )
关键词分 = max(文件名/路径命中, 字幕命中)
```

每条结果同时返回 `semantic_score` / `text_score` / `metadata_score`，可在界面上查看
分数构成。字幕命中会附带视频时间点，点击即可跳转播放。

### 搜索历史

最近查询记录在 `search_history` 表（上限 100 条，`query` 唯一索引去重）。输入即搜索时，
若新查询是旧查询的扩展前缀，会合并为一条而不是刷屏。历史可在搜索框下拉中一键复现或删除。

---

## 👤 人脸与人物

在 `Settings → Face analysis` 中开启后，任务引擎会按 `face_detect → face_cluster`
顺序处理整个素材库：

- **检测**：SCRFD-500M（约 2.4 MB），输出人脸框与 5 个关键点；置信度低于 0.6 的丢弃
- **特征**：MobileFaceNet，512 维，L2 归一化
- **聚类**：自实现 DBSCAN，按余弦距离聚类成人；`eps` 默认 0.4、`min_samples` 默认 2，
  可在设置中调整后重新聚类

`People` 页面支持：命名、合并两个人物、把某张脸移出人物、忽略误检、调整人物排序、
查看某人全部素材。人物 ID 可直接作为搜索和智能集合的条件。

> 人脸模型通过 `Settings → AI Models` 下载，需使用 `--features ai` 构建；
> 未就绪时该功能自动隐藏，不影响其他功能。

---

## 🧩 智能集合

智能集合保存一组规则，打开时实时求值，因此新素材入库后会自动出现在合适的集合里。

| 规则字段 | 说明 |
|---|---|
| `media_types` | 图片 / 视频 |
| `tags` + `tag_match_all` | 标签条件：任一命中或全部命中（不区分大小写） |
| `date_from` / `date_to` | 拍摄时间闭区间 |
| `folder` | 来源内的相对目录前缀 |
| `person_ids` | 含指定人物任一张脸 |
| `has_subtitles` | 仅含字幕素材 |

多个条件之间为 AND 关系，直接编译成一条 SQL 查询，不缓存结果集，避免集合内容过期。

---

## 🏷️ AI 自动标签

`Settings → AI 自动标签` 提供本地零样本打标，用来让智能集合和搜索真正「有标签可用」。

**为什么很快**：图片向量在索引阶段已写入 `media_embedding`（`clip_vit_b32`），打标时
只把候选词嵌入一次，然后对已有向量逐个算余弦相似度，无需重新解码图片或跑图像推理。

| 设置 | 默认 | 说明 |
|---|---|---|
| 启用 | 关 | 关闭时 `tag_auto` 任务直接跳过 |
| 候选词 | 16 个 | 中文标签 + 英文提示词（CLIP 文本编码器为英文训练） |
| 最低相似度 | 0.22 | 0.05–0.6，越低标签越多越杂 |
| 每素材最多标签 | 5 | 1–12 |

打分规则：每个候选词取该素材所有向量（视频为多关键帧）中的最高分，过滤掉低于阈值的，
再按分数从高到低截断到 `max_tags`。

**AI 标签与手动标签的编辑契约**（同存于 `tag` / `asset_tag`，用 `asset_tag.source` 区分）：

| 操作 | 影响范围 |
|---|---|
| 素材详情「添加标签」 | 只替换 `manual` 标签，AI 标签保留 |
| 删除单条标签 | 按名称删除，不限来源 |
| 「重新生成 AI 标签」（单个素材） | 只替换该素材的 `ai` 标签 |
| 「全部重新生成」 | 先清空全库 `ai` 标签，再整库重打 |

界面上 AI 标签为紫色 chip 并带 `AI` 角标，手动标签为蓝色；悬停可看到来源说明。
批量打标在后台任务中执行（`tag_auto`），设置页实时显示进度与上次运行结果。

> 需要 `--features ai` 构建并已下载 CLIP 模型；未就绪时按钮置灰并提示。

---

## 📦 数据库 schema 概览

```
media_source ──┬── media_asset ──┬── media_embedding
                │                 ├── media_frame ── media_embedding
                │                 ├── media_transcript      (字幕, FTS5 trigram)
                │                 ├── media_movie_meta      (标题/年份/导演/演员)
                │                 ├── media_face ── person  (人脸 → 人物)
                │                 └── asset_tag ── tag       (source: ai | manual)
                │
                ├── collection ── collection_item ── asset_id
                ├── smart_collection ── smart_collection_item ── asset_id
                └── favorite ── asset_id

media_task ─── (后台队列: scan / thumbnail / embedding / frame_extraction
                          / face_detect / face_cluster / tag_auto)
asset_fts ─── FTS5 全文 (filename + relative_path)
search_history ── 搜索历史 (query / filters / result_count, 上限 100)
ai_model ── 模型注册与 SHA-256 校验
app_config ── key-value
schema_migration ── 版本追踪 (当前 v8)
```

**默认路径**: `~/.local/share/MediaMind-AI/mediamind.db`
**WAL 模式**: 支持多线程读写，断电安全

---

## 🎯 检索实现细节

打分公式见上文「搜索语法与排序」。实现上还有几条约束，用来避免「搜得越智能、结果越少」：

- **候选集取并集**：语义 Top-K、FTS5 全文命中、字幕命中、元数据命中分别产生候选，去重后
  统一排序；任何一路的命中都不会被另一路覆盖掉。
- **只命中过滤条件的结果**保留，给固定分 0.4（高于界面的均衡阈值 0.3），因此
  `2023` 这类纯条件查询不会返回空列表。
- **不做时间衰减降权**：老照片不会仅因年代久远被压到后面。
- **离线来源**默认排除，可在界面上勾选包含。

---

## 📊 性能指标 (目标)

| 指标 | 目标 |
|---|---|
| 支持资产数 | 100,000+ 图片 / 10,000+ 视频 |
| 索引方式 | 不复制原始文件 |
| 搜索 P95 | < 2s |
| Top-10 命中率 | ≥ 80% (模型就绪后) |
| 增量扫描 | 只处理修改时间变化的文件 |
| 应用体积 | < 20MB (Tauri release) |
| 内存占用 | < 200MB 空闲 |

---

## ✅ 当前实现状态（请以本节为准）

README 其余章节描述的是产品能力边界。为避免把规划当成已验证能力，下面区分「无需模型即可用」
「需要 AI 模型」与「未交付」。

### 已实现并可用（不需要模型）

| 能力 | 状态 |
|---|---|
| 多目录/多硬盘源管理（添加、删除、重连保留索引、在线/离线状态） | ✅ |
| 增量扫描（按修改时间跳过已扫描文件） | ✅ |
| SQLite 索引 + FTS5 全文（文件名/相对路径） | ✅ |
| 缩略图与图片预览（无缩略图时回退原图） | ✅ |
| 搜索：自然语言 + 前缀语法、条件 chip、搜索历史 | ✅ |
| 字幕检索（外挂 + 内嵌轨），命中带时间点跳转 | ✅ |
| 任务队列（pending/running/failed/completed）+ 崩溃恢复 + 失败重试 | ✅ |
| 性能模式（节能 / 均衡 / 极速） | ✅ |
| 收藏、集合、时间轴、重复检测、批量导出 | ✅ |
| 智能集合（媒体类型/标签/日期/目录/人物/字幕规则） | ✅ |
| 视频：ffprobe 信息、抽帧、`.nfo` 电影信息 | ✅ |

### 需要 AI 模型（`--features ai` + 模型下载）

| 能力 | 状态 |
|---|---|
| AI 模型注册与版本管理、SHA-256 校验、断点续传下载 | ✅ |
| CLIP ONNX 图片/文本向量，按 model_id 隔离存储 | ✅ |
| 混合检索打分（语义 + 关键词 + 元数据） | ✅ |
| 视频关键帧语义搜索 + 时间点跳转 | ✅ |
| 人脸检测（SCRFD-500M）+ 特征（MobileFaceNet）+ DBSCAN 聚类 | ✅ |
| 人物命名 / 合并 / 移出 / 忽略 / 排序 | ✅ |
| AI 自动标签（零样本 CLIP，可编辑词表）+ 标签编辑 | ✅ |
| 中文语义检索的真实召回效果 | 🚧 待标注集评测验证 |

### 未交付

| 能力 | 状态 |
|---|---|
| 100,000+ 素材性能压测 | ⏳ 未压测 |
| OCR / 语音转写（ASR） | ❌ 暂不开发 |
| 云同步 | ❌ 暂不开发 |
| 自动更新 / 签名公证安装包 | ⏳ 规划 v1.0 |

> 没有 AI 模型时，应用可正常浏览与关键词/元数据搜索；语义、人脸、自动标签入口会明确提示
> 不可用，不会伪装为已启用。

---

## 🗺️ 开发路线图

```
v0.2 工程稳定性                                            ✅ 已发布
├── 扫描 / 数据库 / 任务队列 / 多硬盘索引可靠性
├── 崩溃恢复、任务去重、暂停与重试
└── Windows / macOS CI 构建与自动测试

v0.3 AI 搜索闭环                                           ✅ 已发布
├── OpenCLIP ViT-B/32 ONNX 集成（图片 + 文本）
├── 向量写入 SQLite，按 model_id 管理
├── 混合检索：语义 + 关键词 + 元数据（老照片不降权）
└── Recall@K 离线评测工具

v0.4 视频搜索                                             ✅ 已发布
├── FFprobe 信息 + 镜头切分 / 稀疏抽帧
├── 关键帧去重 + 每帧 embedding
├── 结果按视频聚合，点击跳转时间点
└── 字幕（外挂 + 内嵌）与 .nfo 电影信息

v0.5 检索体验                                             ✅ 已发布
├── 自然语言 + 前缀语法解析、条件 chip
├── 搜索历史（去重 / 前缀合并）
└── 语义 / 关键词 / 元数据联合排序 + 分项分数

v0.6 人物与智能集合                                        ✅ 已发布
├── 人脸检测 + MobileFaceNet + DBSCAN 聚类
├── 人物命名 / 合并 / 移出 / 忽略 / 排序
└── 规则驱动的智能集合

v0.7 AI 自动标签                                          ✅ 当前版本
├── 零样本 CLIP 打标（复用索引期向量）
├── 可编辑词表 / 相似度阈值 / 标签数量
└── AI 与手动标签共存与编辑

v1.0 正式发布                                             ⏳ 规划中
├── 10 万素材压测、自动更新与签名安装包
├── 官网、用户反馈闭环
└── 暂不开发 OCR / ASR / 云同步
```

### 各阶段 Go / No-Go 验收线

| 阶段 | 必须达到 | 未达到时 |
|---|---|---|
| 工程验收 | 1 万素材连续扫描无数据丢失 | 暂停新功能 |
| AI 集成 | 1 万张图片完成向量索引 | 先解决推理吞吐 |
| 图片搜索 | Recall@10 ≥ 80% | 继续调模型与检索 |
| 视频搜索 | 能搜到目标片段并正确跳转 | 暂不扩展 ASR |
| 性能测试 | 10 万图片 + 1 万视频稳定运行 | 优化内存与索引 |
| Alpha 测试 | 10–20 人完成真实素材搜索 | 按反馈调整定位 |

> 上述数字为项目验收线，最终以实测结果为准；README 中的 Top-K 命中率与耗时为 **目标值，非已测成绩**。

---

## 📝 更新日志

完整安装包见 [Releases](https://github.com/xssdmx/MediaMind-AI/releases)。

### v1.0.0
- 首个 1.0 正式版：桌面端升级为统一的黑紫视觉系统与现代化玻璃质感界面
- 重构侧边栏、媒体卡片、搜索页、详情抽屉与各类弹窗，优化空状态和操作反馈
- 新增侧栏反馈入口，可直接前往 GitHub 提交问题、功能建议或参与社区讨论
- 新增 `Ctrl/Cmd + K` 快捷搜索、`Ctrl/Cmd + B` 收起侧栏，并记忆侧栏状态
- 完善键盘操作、焦点状态、减少动态效果偏好和响应式布局

### v0.7.1
- 修复老库升级时 `idx_asset_tag_source` 先于迁移建索引导致的启动崩溃
  （`no such column: source`）；新库/老库升级均幂等

### v0.7.0
- 新增 **AI 自动标签**：零样本 CLIP 打标，复用索引期已存的图片向量
- 新增 **标签编辑**：AI / 手动标签同表共存、单条删除、单素材重新生成
- `asset_tag` 增加 `source` 列（schema v8，存量标签按 `manual` 处理）

### v0.6.0
- 新增 **人物**：人脸检测 + MobileFaceNet 特征 + DBSCAN 聚类，支持命名/合并/移出/忽略/排序
- 新增 **智能集合**：媒体类型 / 标签 / 日期 / 目录 / 人物 / 字幕规则，实时求值
- 新增性能模式：节能 / 均衡 / 极速

### v0.5.0
- 搜索支持自然语言时间词与前缀语法，条件以 chip 展示并可单独移除
- 新增搜索历史（上限 100，去重 + 同前缀输入合并）
- 排序改为语义 / 关键词 / 元数据联合评分，结果附带分项分数

---

## 🤝 贡献

欢迎 Issue / PR / 讨论方向。

### Git 提交规范

本仓库按功能模块分步提交 (atomic commits)，每个 commit 覆盖一个可独立理解的功能单元：

```
d368090 chore: 项目骨架初始化
7d577be feat(db): SQLite 数据库层 (FTS5 + Repository 模式)
79ba17c feat(core): 文件扫描 + 元数据提取 + 缩略图生成 + 多硬盘支持
bc19368 feat(ai): CLIP 模型管理 + 混合搜索引擎 + 后台任务队列
22d59fd feat(commands): Tauri lib.rs + 30+ IPC commands 暴露前端 API
e9e2eab feat(ui): React 19 + Tailwind 前端 UI (7 个页面 + 13 个组件)
```

---

## 🔒 隐私 & 安全

- **核心功能不联网**: 索引、搜索、人脸、自动标签全部本地完成，唯一的外网访问是你主动触发的模型下载
- **素材不上传**: 图片/视频、向量、人脸特征都只存在本机数据库
- **数据库本地**: `~/.local/share/MediaMind-AI/`
- **原始文件不变**: 只读扫描，永不移动/复制/删除
- **AI 推理本地**: ONNX Runtime 跑在你的 CPU
- **透明可审计**: 全开源代码

本项目暂无云同步计划，也不会上传任何用户数据。

---

## 📄 License

[Apache-2.0](LICENSE)

```
Copyright 2025 MediaMind AI

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

    http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```

---

Made with ❤️ — **Find anything in your media library.**
