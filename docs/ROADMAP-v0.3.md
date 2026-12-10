# MediaMind AI v0.3 路线图与执行计划

> 基线：v0.2.1（2026-12-10 发布）
> 产物：Windows `setup.exe` / `msi`（内置 AI 推理）、Linux `deb` / `AppImage`
> 周期：6 周（W1–W7，含 1 周缓冲）

## 0. 现有能力基线

| 域 | 已有 | 关键位置 |
| --- | --- | --- |
| 中文检索 | 语义 + 关键词混合；`asset_fts` 用 unicode61，`transcript_fts` 用 trigram | `search/hybrid.rs`、`db/schema.rs` |
| 模型 | 下载（断点续传/重试/SHA-256）、手动导入、缺失报错 | `ai/download.rs`、`ai/model.rs` |
| 评测 | 仅 Recall@K | `search/eval.rs` |
| 视频 | 关键帧 + `timestamp_ms` 已入库，电影元数据已提取 | `db/schema.rs`、`video/movie.rs` |
| 多盘 | `volume_id` 重解析挂载点 | `fs/volume.rs` |
| 打包 | deb/AppImage/exe/msi；无 updater、无签名 | `tauri.conf.json`、`release.yml` |
| 前端 | 搜索联想已有，历史未持久化；首启仅"无源时引导" | `components/SearchBar.tsx`、`App.tsx` |

## 1. 任务拆分

### W1 · P0-1 中文搜索准确性

| ID | 任务 | 产出 / 验收 | 涉及 |
| --- | --- | --- | --- |
| 1.1 | 建中文评测集 | 60 条 query→期望资产 ID（覆盖单字、词组、中英混合、口语化），JSON 入库 | `search/eval.rs`、`fixtures/` |
| 1.2 | 查询归一化 | 全/半角、标点、大小写、空白折叠统一处理，单测覆盖 | `search/hybrid.rs` |
| 1.3 | 中文分词补齐 | 评估 bigram 辅助索引，解决 unicode61 对中文不分词导致的长词漏召回 | `db/schema.rs`、`db/repository.rs` |
| 1.4 | 同义词/别名 | 可配置同义词表（海边↔沙滩↔日落），参与关键词打分 | `search/hybrid.rs` |

**验收**：评测集 Recall@10 ≥ 0.85，或相对当前基线 +15pt；单查询 P95 < 300ms。

### W1 · P0-2 AI 模型下载、初始化、异常恢复

| ID | 任务 | 产出 / 验收 | 涉及 |
| --- | --- | --- | --- |
| 2.1 | 模型状态机 | `not_installed/downloading/verifying/ready/error`，含错误原因，前端可见 | `ai/model.rs`、`commands/models.rs` |
| 2.2 | 下载健壮性 | 失败指数退避、镜像回退、进度事件推前端 | `ai/download.rs` |
| 2.3 | 校验与自愈 | SHA 不匹配/半包自动清理重下；连续失败给出可操作提示 | `ai/download.rs` |
| 2.4 | 加载失败降级 | ONNX session 创建失败不崩，自动降级为纯关键词搜索并 banner 提示 | `ai/mod.rs`、`search/hybrid.rs` |
| 2.5 | 首次启动引导 | 无模型时引导下载/导入，说明体积与耗时 | `App.tsx` |

**验收**：断网、半包、错误 SHA、损坏模型 4 种场景均不崩溃且可恢复；模型状态变化实时反映到 UI。

### W1–W2 · P0-3 图片搜索评测与排序优化

| ID | 任务 | 产出 / 验收 | 涉及 |
| --- | --- | --- | --- |
| 3.1 | 指标扩展 | Recall@K + MRR + nDCG@10，固定数据集可复现 | `search/eval.rs` |
| 3.2 | 离线评测 CLI | `cargo run --bin eval -- --dataset ...`，输出 JSON 对比基线 | 新增 `src/bin/eval.rs` |
| 3.3 | 融合权重可配 | keyword/semantic/subtitle 权重外置，网格搜参记录最优组合 | `search/hybrid.rs` |
| 3.4 | 分数归一化与 tie-break | 各通道 min-max 归一化；同分按时间/清晰度稳定排序 | `search/hybrid.rs` |

**验收**：nDCG@10 相对基线 +10%；权重变更可在不改代码的前提下调参。

### W2 · P0-4 视频搜索结果与时间点跳转

| ID | 任务 | 产出 / 验收 | 涉及 |
| --- | --- | --- | --- |
| 4.1 | 结果卡展示时间点 | 显示 `mm:ss` + 命中关键帧缩略图 | `App.tsx`、`components/` |
| 4.2 | 点击跳转 | 内置播放器 `seek(timestamp_ms)`；无内置则外部播放器带 `--start` 参数 | 新增播放器组件 |
| 4.3 | 字幕命中高亮 | 结果摘要高亮命中的字幕片段 | `video/subtitles.rs`、前端 |

**验收**：任一视频结果点击后定位到命中帧 ±1s；无字幕/无关键帧的资产降级不报错。

### W3 · P0-5 大素材库性能、内存优化

| ID | 任务 | 产出 / 验收 | 涉及 |
| --- | --- | --- | --- |
| 5.1 | 压测基线 | 10 万资产合成库：搜索 P50/P95、索引吞吐、RSS 峰值，写入 `docs/perf-baseline.md` | 脚本 |
| 5.2 | 向量检索优化 | 避免全量载入内存：分块扫描 + top-K 堆；按 model 过滤下推 SQL | `search/vector_store.rs` |
| 5.3 | 写库批处理 | 扫描写入事务化 + WAL + 必要索引补齐，消除逐资产提交 | `db/repository.rs`、`task/engine.rs` |
| 5.4 | 缩略图缓存限额 | LRU 上限 + 磁盘配额 + 清理策略 | `thumbnail/thumbnail.rs` |

**验收**：10 万资产搜索 P95 < 500ms；索引峰值内存 < 1.5GB；无 OOM。

### W3 · P0-6 多硬盘断开、重连、增量扫描

| ID | 任务 | 产出 / 验收 | 涉及 |
| --- | --- | --- | --- |
| 6.1 | 卷标识稳定化 | 用卷 GUID/序列号而非盘符生成 `volume_id` | `fs/volume.rs` |
| 6.2 | 离线状态与 UI | 源不可达标记 `offline`，结果中灰显并可重试 | `db/schema.rs`、前端 |
| 6.3 | 重连补偿扫描 | 差集扫描 + mtime/size 判定，不重复索引、不误删离线资产 | `scanner/` |
| 6.4 | 扫描可续跑 | checkpoint 落库，中断后从断点继续 | `scanner/`、`task/engine.rs` |

**验收**：拔盘→重插后自动识别并只索引新增/变更；离线资产不被删除；中断任务可续跑。

### W4 · P0-7 Windows / macOS 安装包与升级

| ID | 任务 | 产出 / 验收 | 涉及 |
| --- | --- | --- | --- |
| 7.1 | 应用内更新 | 接入 tauri-plugin-updater + 签名密钥 + release endpoint | `tauri.conf.json`、`release.yml` |
| 7.2 | 升级不丢数据 | DB migration 版本化，0.2.1→0.3.0 实测 | `db/schema.rs` |
| 7.3 | macOS 可发布 | 修复 `continue-on-error` 的 macOS job：通用二进制 + 公证（或先出未签名 dmg 并写清 Gatekeeper 绕过） | `release.yml` |
| 7.4 | 安装包冒烟清单 | 覆盖安装/升级/卸载残留/AI 模型目录，形成 checklist | `docs/` |

**验收**：应用内从 0.2.1 升级到 0.3.0 成功且库数据完整；macOS 至少能稳定产出 dmg。

### W4 · P1-8 搜索历史、搜索建议

- 历史持久化（本地 store，去重、上限 50、可清空）
- 建议来源合并：历史 + 资产标签 + 文件名前缀
- 验收：输入 2 字符内有建议；历史仅在本地存储。

### W4 · P1-9 高级筛选、批量选择与导出优化

- 筛选维度：类型/时间/分辨率/时长/来源/是否有字幕
- 批量选择：全选当前筛选集、Shift 连选
- 导出：清单 CSV/JSON 流式导出，大批量不阻塞 UI
- 验收：1 万条筛选结果批量导出 < 5s。

### W5 · P1-10 新手引导、首次索引体验

- 首启向导：选目录 → 说明索引耗时 → 实时进度 → 完成后引导首次搜索
- 空态与错误态文案补齐（中英）
- 验收：全新用户 3 步内完成首次索引并搜到结果。

### W5–W6 · P1-11 Alpha 用户反馈与问题修复

- 预留 30% 工时；建立问题分级（P0 阻断 / P1 严重 / P2 体验）
- 每轮内测后 48h 内修复全部 P0
- 验收：内测 P0 清零，P1 收敛到 ≤5 条。

### W7 · P1-12 官网、产品介绍、文档

- 官网单页：能力介绍、下载、更新日志、隐私说明（纯本地）
- 用户文档：安装、模型说明、索引原理、FAQ、故障排查
- 验收：链接可访问，下载页指向最新 Release。

## 2. 排期

| 周 | P0 | P1 |
| --- | --- | --- |
| W1 | 中文搜索（1.1–1.4）、模型健壮性（2.1–2.5）、评测基线（3.1–3.2） | — |
| W2 | 排序优化（3.3–3.4）、视频时间点（4.1–4.3） | — |
| W3 | 性能内存（5.1–5.4）、多盘可靠性（6.1–6.4） | — |
| W4 | 安装包与升级（7.1–7.4） | 搜索历史（8）、筛选导出（9） |
| W5 | — | 新手引导（10）、Alpha 修复（11） |
| W6 | — | Alpha 修复（11） |
| W7 | — | 官网与文档（12） |

**里程碑**
- M1（W2 末）：中文检索达标 + 视频可跳转，发 `v0.3.0-beta.1`
- M2（W3 末）：10 万库性能达标 + 多盘可靠，发 `v0.3.0-rc.1`
- M3（W4 末）：可应用内升级，发 `v0.3.0`
- M4（W7 末）：官网与文档上线

## 3. 执行机制

- **分支**：`feat/<任务ID>-<简述>`，一任务一 PR。
- **DoD**：`cargo check` + `cargo check --features ai` + `cargo fmt --check` + `tsc --noEmit` + `vite build` 全绿；含验收数据或测试。
- **回归**：每个 P0 合并后跑一次评测 CLI，指标下降 >3% 阻断合并。
- **发布**：M1–M3 打预发布 tag（`prerelease: contains(ref_name,'-')` 已生效）。
- **风险登记**
  1. macOS 内置 AI 需动态 `libonnxruntime.dylib` 打包与公证，W4 前需验证可行性；
  2. 模型文件不随安装包分发，首次使用依赖下载，需在 2.x/10 中把体验做顺；
  3. 中文评测集标注质量决定 1.x 与 3.x 的结论可信度，需尽早冻结。

## 4. 本周立即执行（W1 Day 1–2）

1. 冻结评测集 schema，先落 20 条 query 的种子数据（1.1）
2. `eval` 子命令跑通，输出 JSON 基线（3.2）
3. 模型状态机与错误枚举落地，前端能看到状态（2.1）
4. 查询归一化 + 单测（1.2）

### 评测用法

```bash
# 1) 从本机素材库自动合成种子集（合成后需人工复核 query）
npm run eval -- --generate --out fixtures/search-eval.zh.json --seed-count 60

# 2) 打分，输出 Recall@10/20、MRR、nDCG@10 及每条 query 的命中位次
npm run eval -- --dataset fixtures/search-eval.zh.json --top-k 20 --limit 50
```

`--db` 默认取系统数据目录下的 `MediaMind-AI/mediamind.db`；换了库或用测试库时显式指定。
合成集只覆盖「文件名/标签 → 自身」的可召回性，属于回归基线，不等同于真实用户 query 质量。
