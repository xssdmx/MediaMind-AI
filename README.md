<p align="center">
  <img src="src-tauri/icons/icon.png" alt="MediaMind AI" width="80" />
</p>

# MediaMind AI

> Local-first AI Media Search & Management
> 本地优先的 AI 图片/视频搜索与管理桌面软件

[![Tauri](https://img.shields.io/badge/Tauri-2.12-blue)](https://tauri.app/)
[![React](https://img.shields.io/badge/React-19-cyan)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5-blue)](https://www.typescriptlang.org/)
[![Rust](https://img.shields.io/badge/Rust-1.92-orange)](https://www.rust-lang.org/)
[![SQLite](https://img.shields.io/badge/SQLite-FTS5-green)](https://www.sqlite.org/)
[![License](https://img.shields.io/badge/License-Apache%202.0-blue)](LICENSE)

## 一句话定位

**在你所有硬盘里，用自然语言找到任何一张照片或视频。**

> "找我 2023 年在海滩看日落的照片"
> "帮我放孩子在草地上跑的视频"

MediaMind AI 是一款完全本地运行的桌面应用。你的素材、元数据和 AI 索引 **永远不会上传到任何服务器**。

---

## ✨ 核心特性

### 🔍 AI 搜索
- **自然语言搜索**: 用一句话描述你想找的内容
- **混合检索**: 向量相似度 + 元数据过滤 + FTS5 全文搜索
- **日期/类型/来源过滤**: `2023 beach photo` / `videos from my trip`
- **More-like-this**: 找相似照片/视频

### 💾 多硬盘管理
- 加一块硬盘就能搜一块硬盘
- 拔掉的硬盘自动标记 offline，重新插入恢复
- 硬盘 ID 稳定识别，不丢失索引

### 🏗️ 零侵入索引
- **原始文件永不移动、永不复制、永不删除**
- 只存 SQLite 索引 + 缩略图
- 支持 100,000+ 图片 / 10,000+ 视频
- 增量扫描：只处理新文件

### 📸 元数据 & 去重
- EXIF: 相机型号/ISO/光圈/快门/焦距/GPS
- 感知哈希: 精确去重 (SHA-256) + 相似图 (pHash/dHash)
- 视频: ffprobe 分辨率/时长/帧率/编码
- 关键帧提取: 视频自动抽帧用于语义搜索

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
│  │ Zustand   │ │ Router   │ │ 7 Pages + 13 Cmp    │    │
│  │ Stores    │ │ v7       │ │ (Tailwind + Lucide)│    │
│  └───────────┘ └──────────┘ └────────────────────┘    │
│            Tauri IPC (invoke)           Window Events  │
├─────────────────────────────────────────────────────────┤
│                Backend (Rust / Tauri 2)                 │
│  ┌───────────────────────────────────────────────────┐ │
│  │                   Commands (30+)                    │ │
│  │ sources / assets / search / tasks / collections    │ │
│  └─────────────┬─────────────────────────────────────┘ │
│                │                                        │
│  ┌─────────────▼────┐  ┌──────────────┐  ┌───────────┐ │
│  │    HybridSearch  │  │  TaskEngine  │  │  Scanner  │ │
│  │  vec+fts+meta+   │  │ queue+worker │  │ walkdir+  │ │
│  │  recency+quality │  │ progress+pause│  │ increment │ │
│  └─────────────┬────┘  └──────┬───────┘  └─────┬─────┘ │
│                │              │                  │       │
│  ┌─────────────▼──────────────▼──────────────────▼─────┐│
│  │                 ai / metadata / thumbnail            ││
│  │  CLIP ONNX Runtime (image + text)                   ││
│  │  EXIF / pHash / dHash / FFmpeg keyframe             ││
│  └────────────────────────┬───────────────────────────┘│
│                           │                             │
│  ┌────────────────────────▼───────────────────────────┐│
│  │           SQLite (WAL + FTS5 + index)               ││
│  │  media_source / media_asset / media_frame          ││
│  │  media_embedding / media_transcript / media_task    ││
│  │  collection / favorite / tag                        ││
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
| 路由 | react-router-dom v7 | 7 个页面 |
| Rust 框架 | Tauri 2.12 | 单二进制 / 体积 < 20MB |
| 异步 | Tokio | 任务引擎 + 文件扫描 |
| 数据库 | SQLite + rusqlite | WAL + 事务 + FTS5 |
| 图片处理 | image 0.25 + exif 0.5 | EXIF + resize + pHash |
| AI 推理 | ONNX Runtime (预留) | CLIP ViT-B/32 |
| 视频 | FFmpeg (CLI sidecar) | 关键帧抽取 |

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
│   │   │   ├── schema.rs        # 建表 SQL (8+ 表)
│   │   │   ├── models.rs        # 类型定义
│   │   │   ├── database.rs      # 连接/事务/备份
│   │   │   └── repository.rs    # Repository 数据访问
│   │   ├── scanner/             # 文件扫描
│   │   ├── metadata/            # EXIF + 感知哈希
│   │   ├── thumbnail/           # 缩略图生成
│   │   ├── fs/                  # 多硬盘卷管理
│   │   ├── ai/                  # CLIP embedding
│   │   ├── search/              # 混合搜索引擎
│   │   ├── task/                # 后台任务队列
│   │   └── commands/            # Tauri IPC (30+)
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── capabilities/default.json
│
├── src/                         # React 前端
│   ├── App.tsx                  # 主路由 + 7 页面
│   ├── api/index.ts             # 30+ Tauri invoke 封装
│   ├── stores/index.ts          # Zustand 状态 (5 个 store)
│   ├── types/index.ts           # TypeScript 类型
│   ├── components/              # 13 UI 组件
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

模型是**独立资源**，不打包进安装包。应用内置了可直接一键下载的模型清单
（CLIP ViT-B/32，OpenAI，MIT，约 608 MB），无需手动找文件：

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

## 📦 数据库 schema 概览

```
media_source ──┬── media_asset ──┬── media_embedding
                │                 ├── media_frame ── media_embedding
                │                 ├── media_transcript
                │                 └── media_asset_tag ── tag
                │
                ├── collection ── collection_item ── asset_id
                └── favorite ── asset_id

media_task ─── (后台队列: scan/thumbnail/embedding/frame_extraction)
asset_fts ─── FTS5 全文 (filename + relative_path)
app_config ── key-value
schema_migration ── 版本追踪
```

**默认路径**: `~/.local/share/MediaMind-AI/mediamind.db`
**WAL 模式**: 支持多线程读写，断电安全

---

## 🎯 搜索算法 (混合检索)

> 下列权重是 **初始基线，不是最终算法**。语义 / 关键词 / 日期 / 类型 / 质量应分开评估后再定权重，
> 且历史照片不应仅因时间久远被降权。

```
最终得分 = 0.65 × 语义相似度 (CLIP cosine)
        + 0.15 × 全文匹配 (关键词)
        + 0.10 × 元数据匹配 (关键词/扩展名)
        + 0.05 × 质量分 (分辨率 megapixels sigmoid)
        + 0.05 × 新旧分 (5 年指数衰减)
```

**Filter 解析**:
- `2023` → 自动添加 YEAR(2023) filter
- `video` / `photos` → MEDIA_TYPE filter
- `before: 2024-01-01` → 范围 filter
- `after: 2022` → 范围 filter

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

---

## ✅ 当前实现状态（请以本节为准）

README 其余章节描述的是产品目标与规划。为避免把规划当成已验证能力，下面区分「已实现」与「规划中」。

### 已实现并可用

| 能力 | 状态 |
|---|---|
| 多目录/多硬盘源管理（添加、删除、重连保留索引） | ✅ |
| 增量扫描（按修改时间跳过已扫描文件） | ✅ |
| SQLite 索引 + FTS5 全文（文件名/相对路径） | ✅ |
| 缩略图与图片预览（无缩略图时回退原图） | ✅ |
| 基础搜索：文件名/路径关键词 + 元数据过滤（年份/类型） | ✅ |
| 任务队列表（pending/running/failed/completed）+ 崩溃恢复 | ✅ |
| 收藏、集合、时间轴、重复检测 | ✅ |

### 规划中 / 未交付

| 能力 | 状态 |
|---|---|
| AI 模型注册与版本管理（`ai_model` 表、model_id/embedding_dim/预处理版本） | ✅ |
| 模型文件 SHA-256 校验与防覆盖安装 | ✅ |
| 向量存储抽象 + SQLite 暴力检索（按 model_id 隔离） | ✅ |
| 混合检索打分（语义 + 关键词，老照片不降权） | ✅ |
| Recall@K 评测工具（离线标注集） | ✅ |
| CLIP ONNX 推理（图片/文本向量） | 🚧 代码就绪，需 `--features ai` + 模型文件 |
| 中文自然语言语义检索（真实模型效果） | 🚧 待模型与评测集验证 |
| 视频关键帧语义搜索 + 时间点跳转 | ✅ 代码就绪（抽帧需 ffmpeg；帧向量需 `--features ai` + 模型文件） |
| 100,000+ 素材性能验证 | ⏳ 未压测 |
| 人脸/OCR/ASR/云同步 | ❌ 暂不开发 |

> 没有 AI 模型时，应用可正常浏览与基础搜索；语义搜索不可用时不会伪装为已启用。

---

## 🗺️ 开发路线图

```
v0.2 工程稳定性
├── 扫描 / 数据库 / 任务队列 / 多硬盘索引可靠性
├── 崩溃恢复、任务去重、暂停与重试
└── Windows / macOS CI 构建与自动测试

v0.3 AI 搜索闭环 —— 真正能"找到"素材
├── OpenCLIP ViT-B/32 ONNX 集成（图片 + 文本）
├── 向量生成写入 SQLite，按 model_id / 版本管理
├── 混合检索：语义 + 关键词 + 元数据（老照片不降权）
├── 中文检索
└── Recall@10/20 评测集与报告

v0.4 视频搜索（差异化重点）
├── FFprobe 信息 + 镜头切分 / 稀疏抽帧
├── 关键帧去重 + 每帧 embedding
├── 结果按视频聚合，点击跳转时间点
└── （暂不做语音转录 ASR）

v0.5 商业化 Beta
├── 性能（1万/5万/10万素材压测）、多硬盘断连恢复
├── 安装包、模型下载、授权与免费试用
└── 10–20 名真实用户 Alpha 验证

v1.0 正式发布
├── 收费、官网、自动更新、用户反馈闭环
└── 暂不开发人脸/OCR/ASR/云同步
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

- **无任何网络请求**: 核心功能不连外网
- **数据库本地**: `~/.local/share/MediaMind-AI/`
- **原始文件不变**: 只读扫描，永不移动/复制/删除
- **AI 推理本地**: ONNX Runtime 跑在你的 CPU
- **透明可审计**: 全开源代码

如果未来加入可选同步功能 (v0.5)，会采用 **端到端加密 + 用户密钥**，密钥永远不上传。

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
