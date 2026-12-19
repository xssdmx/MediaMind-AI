import { useSettingsStore } from './stores';

export type Lang = 'zh' | 'en';

/**
 * UI strings. Chinese is the default language; English is kept in sync here.
 * Components read the current language through `useT`.
 *
 * Two lookup styles are supported:
 *  - semantic keys (`nav.allMedia`) for shared navigation strings
 *  - English source phrases (`t('All Media')`) for page-level copy
 */
const messages: Record<string, { zh: string; en: string }> = {
  // Navigation
  'nav.allMedia': { zh: '全部媒体', en: 'All Media' },
  'nav.search': { zh: 'AI 搜索', en: 'AI Search' },
  'nav.timeline': { zh: '时间线', en: 'Timeline' },
  'nav.favorites': { zh: '收藏', en: 'Favorites' },
  'nav.collections': { zh: '合集', en: 'Collections' },
  'nav.people': { zh: '人物', en: 'People' },
  'nav.duplicates': { zh: '重复项', en: 'Duplicates' },
  'nav.sources': { zh: '来源', en: 'Sources' },
  'nav.tasks': { zh: '任务中心', en: 'Task Center' },
  'nav.settings': { zh: '设置', en: 'Settings' },
  'nav.localFirst': { zh: '本地优先 · 私密安全', en: 'Local-first · Private by design' },
  'nav.workspace': { zh: '工作区', en: 'Workspace' },
  'nav.collapse': { zh: '收起侧边栏', en: 'Collapse sidebar' },
  'nav.expand': { zh: '展开侧边栏', en: 'Expand sidebar' },
  'nav.addSource': { zh: '添加来源', en: 'Add source' },

  // Feedback
  'feedback.entry': { zh: '反馈与建议', en: 'Feedback & ideas' },
  'feedback.title': { zh: '一起让 MediaMind 更好用', en: 'Help us make MediaMind better' },
  'feedback.subtitle': {
    zh: '在 GitHub 分享你的使用体验，不会附带任何媒体文件。',
    en: 'Share your experience on GitHub. No media files are ever attached.',
  },
  'feedback.issue': { zh: '问题反馈', en: 'Report an issue' },
  'feedback.issueHint': { zh: '告诉我们哪里出了问题', en: 'Tell us what went wrong' },
  'feedback.idea': { zh: '功能建议', en: 'Suggest a feature' },
  'feedback.ideaHint': { zh: '分享你的想法和期待', en: 'Share an idea or improvement' },
  'feedback.discussion': { zh: '社区讨论', en: 'Community discussions' },
  'feedback.discussionHint': { zh: '与其他用户交流使用经验', en: 'Connect with other users' },
  'feedback.version': { zh: '当前版本', en: 'Current version' },

  // Sidebar
  'sidebar.assets': { zh: '素材', en: 'Assets' },
  'sidebar.indexed': { zh: '已索引', en: 'Indexed' },
  'sidebar.sources': { zh: '来源', en: 'Sources' },
  'sidebar.noSources': { zh: '还没有添加来源', en: 'No sources added yet' },
  'sidebar.files': { zh: '个文件', en: 'files' },
  'sidebar.scanning': { zh: '扫描中…', en: 'Scanning…' },
  'sidebar.scanFinished': { zh: '扫描完成', en: 'Scan finished' },
  'sidebar.startingScan': { zh: '正在开始扫描…', en: 'Starting scan…' },
  'sidebar.scanFailed': { zh: '扫描失败', en: 'Scan failed' },
  'sidebar.scanTitle': { zh: '扫描 / 重新扫描此来源', en: 'Scan / rescan this source' },
  'sidebar.sourceEnabled': { zh: '已启用 — 点击禁用此来源', en: 'Enabled — click to disable' },
  'sidebar.sourceDisabled': { zh: '已禁用 — 点击启用此来源', en: 'Disabled — click to enable' },
  'sidebar.removeTitle': { zh: '移除来源', en: 'Remove source' },
  'sidebar.removeConfirm': {
    zh: '从媒体库移除来源「{name}」？\n\n磁盘上的文件不会被删除。',
    en: 'Remove source "{name}" from the library?\n\nFiles on disk are not deleted.',
  },

  // Common
  'common.systemDefault': { zh: '系统默认', en: 'System default' },
  'common.browse': { zh: '浏览…', en: 'Browse…' },
  'common.reset': { zh: '重置', en: 'Reset' },
  'common.save': { zh: '保存', en: 'Save' },

  // Settings
  'settings.title': { zh: '设置', en: 'Settings' },
  'settings.language': { zh: '界面语言', en: 'Language' },
  'settings.languageHint': {
    zh: '切换界面显示语言，立即生效并记住选择。',
    en: 'Change the interface language. Applies immediately and is remembered.',
  },
  'settings.defaultOpeners': { zh: '默认打开程序', en: 'Default Opening Programs' },
  'settings.defaultOpenersHint': {
    zh: '点击网格中的媒体时用什么程序打开。留空则使用系统默认应用。',
    en: 'What opens when you click a media item in the grid. Leave empty to use the system default application.',
  },
  'settings.openOnClick': { zh: '点击时打开文件', en: 'Open files when clicked' },
  'settings.openOnClickHint': {
    zh: '开启：点击缩略图用上面的程序打开文件。关闭：点击缩略图只显示详情。',
    en: 'On: clicking a thumbnail opens the file with the program above. Off: clicking shows details only.',
  },
  'settings.openImagesWith': { zh: '图片打开程序', en: 'Open images with' },
  'settings.openVideosWith': { zh: '视频打开程序', en: 'Open videos with' },
  'settings.privacy': { zh: '隐私', en: 'Privacy' },
  'settings.privacyBody': {
    zh: 'MediaMind AI 完全在你的电脑上运行。照片、视频和元数据不会上传到任何服务器，AI 模型通过 ONNX Runtime 在本地推理。',
    en: 'MediaMind AI runs entirely on your machine. Your photos, videos, and metadata are never uploaded to any server. AI models run locally using ONNX Runtime.',
  },

  // Search
  'search.heroHint': {
    zh: '可以搜索画面内容（如“海边日落”）、文件名、电影标题、演员或字幕原句。',
    en: 'Search by what you see (“sunset at the beach”), file name, movie title, actor, or an exact line of dialogue.',
  },
  'search.matchStrength': { zh: '匹配强度', en: 'Match strength' },
  'search.broad': { zh: '宽松', en: 'Broad' },
  'search.balanced': { zh: '均衡', en: 'Balanced' },
  'search.strict': { zh: '严格', en: 'Strict' },
  'search.type': { zh: '类型', en: 'Type' },
  'search.all': { zh: '全部', en: 'All' },
  'search.photos': { zh: '图片', en: 'Photos' },
  'search.videos': { zh: '视频', en: 'Videos' },
  'search.recent': { zh: '最近搜索', en: 'Recent searches' },
  'search.clearHistory': { zh: '清空', en: 'Clear' },
  'search.removeHistory': { zh: '从历史中移除', en: 'Remove from history' },
  'search.removeFilter': { zh: '移除该条件', en: 'Remove this filter' },
  'search.filter.date': { zh: '时间', en: 'Date' },
  'search.filter.type': { zh: '类型', en: 'Type' },
  'search.filter.folder': { zh: '目录', en: 'Folder' },
  'search.filter.subtitle': { zh: '含字幕', en: 'Has subtitles' },
  'search.hint': {
    zh: '可以这样搜：去年 海边的照片 · type:video 猫咪 · in:旅行 日落',
    en: 'Try: “去年 海边的照片” · “type:video cat” · “in:旅行 sunset”',
  },
  'search.noMatches': {
    zh: '没有匹配结果。可以换一个描述、电影标题、演员名或字幕原句。',
    en: 'No matches. Try a different description, a movie title or actor name, or an exact line from the subtitles.',
  },
  'search.keywordOnly': {
    zh: '仅关键词结果——AI 模型未安装。在 设置 → AI 模型 中安装后可启用语义搜索。',
    en: 'Keyword results only — the AI model is not installed. Install a model in Settings → AI Models to enable semantic search.',
  },
};

/**
 * English source phrase → Chinese translation. Keyed by the exact English copy
 * used in the UI so new strings can be wrapped with `t('English text')` without
 * inventing a key. Placeholders use `{name}`.
 */
const zhPhrases: Record<string, string> = {
  // ---- Shared ----
  'All': '全部',
  'Photos': '图片',
  'Videos': '视频',
  'Photo': '图片',
  'Video': '视频',
  'All folders': '全部文件夹',
  '(root)': '（根目录）',
  'Filter by folder': '按文件夹筛选',
  'Date taken': '拍摄日期',
  'Date modified': '修改日期',
  'Date added': '添加日期',
  'File name': '文件名',
  'File size': '文件大小',
  'Folder': '文件夹',
  'Sort by': '排序方式',
  'Ascending': '升序',
  'Descending': '降序',
  '↑ Asc': '↑ 升序',
  '↓ Desc': '↓ 降序',
  'Clear source filter': '清除来源筛选',
  'Clear folder filter': '清除文件夹筛选',
  'Loading...': '加载中…',
  'Loading…': '加载中…',
  'Load more': '加载更多',
  'Save': '保存',
  'Cancel': '取消',
  'Create': '创建',
  'Rename': '重命名',
  'Remove': '移除',
  'Remove tag': '移除标签',
  'Add': '添加',
  'Back': '返回',
  'Next': '下一步',
  'Copy': '复制',
  'Copied': '已复制',
  'Unknown': '未知',
  'Unknown date': '未知日期',
  'Never': '从未',
  'Search': '搜索',
  'Favorite': '收藏',
  'Unfavorite': '取消收藏',
  'Export': '导出',
  'Working...': '处理中…',
  'Clear': '清除',
  'Refresh': '刷新',
  'Details': '详情',
  'Offline': '离线',
  'Online': '在线',
  'Ready': '就绪',
  'Missing': '缺失',
  'OK': '正常',
  'Yes': '是',
  'Pending': '待处理',
  'installed': '已安装',
  'not installed': '未安装',
  'Download': '下载',
  'Re-download': '重新下载',
  'Verify': '校验',
  'Import...': '导入…',
  'Importing...': '导入中…',
  'This build has no AI runtime — thumbnails only':
    '当前安装包未包含 AI 推理，只能生成缩略图',
  'AI models are not installed — keyword search only':
    '未安装 AI 模型，目前仅支持关键词搜索',
  'Download or import the models below to enable semantic search':
    '下载或导入下方模型后即可启用语义搜索',
  'AI runtime failed to start — keyword search only':
    'AI 推理初始化失败，已降级为关键词搜索',
  'AI unavailable — keyword search only': 'AI 不可用，仅关键词搜索',
  'Unknown error': '未知错误',
  'Rebuild with --features ai to enable local inference':
    '需要带 --features ai 重新构建才能启用本地推理',
  'Scan': '扫描',
  'Scanning...': '扫描中…',
  'paused': '已暂停',
  'Pause': '暂停',
  'Resume': '继续',
  'Running': '运行中',
  'starting': '准备中',
  'Source': '来源',
  'Status': '状态',
  'Progress': '进度',
  'Error': '错误',
  'Stage': '阶段',
  'Updated': '更新时间',
  'Name': '名称',
  'Path': '路径',
  'Assets': '素材',
  'Indexed': '已索引',
  'Last scan': '上次扫描',
  'Actions': '操作',
  'pending': '待处理',
  'running': '运行中',
  'completed': '已完成',
  'Completed': '已完成',
  'All queued tasks are done.': '所有排队任务已完成。',
  'failed': '失败',
  'cancelled': '已取消',
  'System': '系统',
  'Format': '格式',
  'Dimensions': '尺寸',
  'Size': '大小',
  'Duration': '时长',
  'Taken': '拍摄时间',
  'Location': '位置',
  'Unavailable': '不可用',
  'Movie': '影片',
  'Director: {name}': '导演：{name}',
  'Cast: {names}': '演员：{names}',

  // ---- All Media ----
  'All Media': '全部媒体',
  '{shown} of {total} items': '已显示 {shown} / {total} 项',
  '{n} search results': '{n} 条搜索结果',
  'Source: {name}': '来源：{name}',
  'Folder: {name}': '文件夹：{name}',
  'No media matches your search.': '没有符合搜索条件的媒体。',
  '{n} selected': '已选择 {n} 项',
  'Deselect all': '取消全选',
  'Select all loaded': '全选已加载',
  'Added to favorites': '已加入收藏',
  'Removed from favorites': '已取消收藏',
  'Failed to update favorites': '更新收藏失败',
  'Exported {n}': '已导出 {n} 项',
  '{n} failed': '{n} 项失败',
  'Export failed': '导出失败',
  'Your photos and videos, searchable.': '你的照片和视频，一搜即得。',
  'MediaMind AI indexes your media entirely on this machine — nothing is uploaded.':
    'MediaMind AI 完全在本机为你的媒体建立索引，不会上传任何内容。',
  'Supports JPG, PNG, HEIC, WebP, BMP, TIFF, AVIF and MP4, MOV, AVI, MKV, WEBM.':
    '支持 JPG、PNG、HEIC、WebP、BMP、TIFF、AVIF 以及 MP4、MOV、AVI、MKV、WEBM。',
  '+ Add your first folder': '+ 添加第一个文件夹',
  'Try searching for “sunset at the beach” or “photos from 2023”.':
    '试试搜索“海边日落”或“2023 年的照片”。',
  'No media found. Try adding a source from the sidebar.':
    '没有找到媒体。试试从侧边栏添加一个来源。',

  // ---- Search page ----
  'AI Search': 'AI 搜索',
  'Searching...': '搜索中…',
  '{n} results for "{q}"': '“{q}” 的 {n} 条结果',
  '{n} result for "{q}"': '“{q}” 的 {n} 条结果',
  "Try searching for something like 'sunset at the beach' or 'photos from 2023'":
    '试试搜索“海边日落”或“2023 年的照片”之类的内容',
  'Search for photos, videos, people, places...\nTry: sunset at the beach, my child playing in 2023':
    '搜索照片、视频、人物、地点…\n例如：海边日落、2023 年孩子玩耍',
  'Search your media library...': '搜索你的媒体库…',
  'sunset at the beach': '海边日落',
  'photos from 2023': '2023 年的照片',
  'videos of my child': '孩子的视频',
  'travel memories': '旅行回忆',
  'dog running in snow': '雪地里奔跑的狗',
  'Or browse your library': '或浏览你的媒体库',
  'All media': '全部媒体',
  'Try searching for': '试试搜索',
  'search.suggest1': '海边日落',
  'search.suggest2': '人物照片',
  'search.suggest3': '2024 年的视频',
  'search.suggest4': '风景',
  'search.suggest5': '宠物',
  'search.suggest6': '美食',

  // ---- Timeline ----
  'Timeline': '时间线',
  'Loading timeline...': '正在加载时间线…',
  '{n} items': '{n} 项',
  '+{n} more': '+{n} 项',

  // ---- Favorites ----
  'Favorites': '收藏',
  'No favorites yet. Click the heart icon on any item to add it here.':
    '还没有收藏。点击任意项目上的心形图标即可添加。',

  // ---- Collections ----
  'Collections': '合集',
  '+ New Collection': '+ 新建合集',
  'Collection name': '合集名称',
  'Collection': '合集',
  'Created {date}': '创建于 {date}',
  'No collections yet. Create one to organize your media.':
    '还没有合集。创建一个来整理你的媒体。',
  '← Collections': '← 合集',
  'Delete collection': '删除合集',
  'Delete collection "{name}"? The media files are not deleted.':
    '删除合集“{name}”？媒体文件不会被删除。',
  'This collection is empty. Open any asset and add it to this collection.':
    '这个合集是空的。打开任意素材并将其加入此合集。',
  'This collection is empty. Click "+ Add assets" to add media.':
    '这个合集是空的。点击"+ 添加素材"来添加媒体。',
  '+ Add assets': '+ 添加素材',
  'Add assets to collection': '添加素材到合集',
  'Filter by filename…': '按文件名筛选…',
  'Added': '已添加',
  'No assets found': '没有找到素材',
  'Add to collection': '加入合集',
  'All sources': '全部来源',
  '{n} loaded': '已加载 {n} 项',
  'New collection name': '新合集名称',
  'No collections yet. Create one below.': '还没有合集，在下方新建一个。',
  'Added {n} item(s) to “{name}”': '已将 {n} 项加入“{name}”',

  // ---- Smart collections ----
  'Smart collections': '智能集合',
  '+ New Smart Collection': '+ 新建智能集合',
  'Smart collection': '智能集合',
  'Smart collection name': '智能集合名称',
  'Saved rules that keep themselves up to date. Original files are never moved.':
    '按规则自动维护的集合，不会移动原始文件。',
  'No smart collections yet. Create one from a rule such as "travel photos 2020-2026".':
    '还没有智能集合。可以按「2020–2026 年的旅行照片」这样的规则创建一个。',
  'Manual collections': '手动合集',
  'Media type': '媒体类型',
  'Audio': '音频',
  'Tags': '标签',
  'Tags (comma separated)': '标签（用逗号分隔）',
  'Beach, Mountains, Sunset': '海滩, 山脉, 日落',
  'Require every tag (otherwise any tag matches)': '需同时包含全部标签（否则任一标签即可）',
  'Date from': '开始日期',
  'Date to': '结束日期',
  'Folder (optional)': '目录（可选）',
  'Travel/2023': '旅行/2023',
  'People (optional)': '人物（可选）',
  'Auto update': '自动更新',
  'On: rules are re-evaluated every time the collection is opened. Off: matches are saved as a snapshot.':
    '开启：每次打开时按规则重新匹配。关闭：保存时生成快照。',
  'Only assets with subtitles': '仅包含有字幕的素材',
  'Checking matches…': '正在匹配…',
  'Matches {n} assets right now': '当前匹配 {n} 个素材',
  'Auto': '自动',
  'Snapshot': '快照',
  'Edit rules': '编辑规则',
  'Delete': '删除',
  'Delete smart collection "{name}"? The media files are not deleted.':
    '删除智能集合“{name}”？媒体文件不会被删除。',
  'This is a view, not a copy: source files are never moved or duplicated.':
    '这里只是视图，不会移动或复制原始文件。',
  'No assets match these rules yet.': '还没有素材符合这些规则。',
  'Any': '不限',
  '{n} people selected': '已选 {n} 个人物',
  'With subtitles': '含字幕',

  // ---- Duplicates ----
  'Duplicates': '重复项',
  'Scanning for duplicates...': '正在扫描重复项…',
  'No exact duplicates found. Great!': '没有发现完全重复的文件，很好！',
  'Found {n} groups of duplicate files. Original files are never automatically deleted.':
    '发现 {n} 组重复文件。原始文件永远不会被自动删除。',
  'Found {n} group of duplicate files. Original files are never automatically deleted.':
    '发现 {n} 组重复文件。原始文件永远不会被自动删除。',
  'Group {n} ({m} copies)': '第 {n} 组（{m} 个副本）',
  'No preview': '无预览',
  'Suggested keep': '建议保留',
  'Reveal in folder': '在文件夹中显示',

  // ---- Sources ----
  'Sources': '来源',
  'Folders indexed by MediaMind AI': '由 MediaMind AI 建立索引的文件夹',
  '+ Add Source': '+ 添加来源',
  'No sources added yet.': '还没有添加来源。',
  'Remove source "{name}"? Files on disk are not deleted.':
    '移除来源“{name}”？磁盘上的文件不会被删除。',

  // ---- Task Center ----
  'File scan': '文件扫描',
  'Thumbnails': '缩略图',
  'Metadata': '元数据',
  'AI image index': 'AI 图像索引',
  'Video keyframes': '视频关键帧',
  'Transcription': '转写',
  'Task Center': '任务中心',
  'Processing in background': '后台处理中',
  'Idle': '空闲',
  'Start indexing': '开始索引',
  'Cancel queue': '取消队列',
  'Retry failed': '重试失败',
  'Retry all': '全部重试',
  'Dismiss all': '全部忽略',
  'Dismiss': '忽略',
  'Retry': '重试',
  'Retry this task': '重试此任务',
  'Dismiss — remove from the failure list': '忽略 — 从失败列表中移除',
  'Dismissed all failed tasks': '已忽略所有失败任务',
  'Discovering files…': '正在发现文件…',
  'Scanning: {done}/{total}': '扫描中：{done}/{total}',
  'Scanning source…': '正在扫描来源…',
  'Queued {n} tasks': '已排队 {n} 个任务',
  'Re-queued {n} failed tasks': '已重新排队 {n} 个失败任务',
  'No failed tasks to retry': '没有可重试的失败任务',
  'ffmpeg was not found on PATH — video keyframe extraction is disabled. Install ffmpeg and restart MediaMind to index videos.':
    '未在 PATH 中找到 ffmpeg——视频关键帧提取已禁用。请安装 ffmpeg 并重启 MediaMind 以索引视频。',
  'No AI model installed — only thumbnails will be generated. Install a model in Settings → AI Models to enable semantic search and video frame embeddings.':
    '未安装 AI 模型——只会生成缩略图。在 设置 → AI 模型 中安装模型以启用语义搜索和视频帧向量。',
  'Current activity': '当前活动',
  '{done} done · {pending} pending · {running} running · {failed} failed':
    '已完成 {done} · 待处理 {pending} · 运行中 {running} · 失败 {failed}',
  'asset #{id}': '素材 #{id}',
  'last update {time}': '最后更新 {time}',
  'Worker is running but no task is claimed yet — waiting for the queue…':
    '工作线程正在运行，但还没有领取任务——正在等待队列…',
  'No task running. Click “Start indexing” to begin.':
    '没有运行中的任务。点击“开始索引”开始。',
  'No tasks': '无任务',
  '{done} / {total} done': '已完成 {done} / {total}',
  ' · {n} failed': ' · {n} 失败',
  ' · {n} running': ' · {n} 运行中',
  ' · {n} pending': ' · {n} 待处理',
  'Recent tasks': '最近任务',
  'No tasks yet.': '还没有任务。',
  'Pause stops the queue but keeps pending tasks; Cancel removes pending tasks. Completed indexing is never discarded.':
    '暂停会停止队列但保留待处理任务；取消会移除待处理任务。已完成的索引结果永远不会被丢弃。',

  // ---- Settings ----
  'Settings': '设置',
  'Media library': '媒体库',
  'Manage your media, privately and effortlessly.': '轻松管理本地媒体，让每一份回忆都能找到。',
  '+ Add source': '+ 添加来源',
  'Search shortcut': '搜索快捷键',
  'Feedback & ideas': '反馈与建议',
  'Checking...': '检查中…',
  'Available': '可用',
  'Not installed': '未安装',
  'Required for video thumbnails, keyframe extraction and subtitle search. Install a managed build without leaving the app, or use your package manager.':
    '视频缩略图、关键帧提取和字幕搜索需要它。可以直接在应用内安装托管版本，也可以使用系统的包管理器。',
  'Install FFmpeg': '安装 FFmpeg',
  'Installing…': '正在安装…',
  'Re-check': '重新检查',
  'Install manually instead': '改为手动安装',
  'Video Indexing': '视频索引',
  'Controls how frames are sampled from videos. Changes apply to newly indexed or manually re-indexed videos; existing videos keep their current frames until re-indexed.':
    '控制从视频中采样帧的方式。更改会应用于新索引或手动重新索引的视频；已有视频在重新索引前保持当前帧。',
  'Balanced': '均衡',
  'High precision': '高精度',
  'Save space': '节省空间',
  'Sampling mode': '采样模式',
  'Fast (even sampling)': '快速（均匀采样）',
  'Scene detection (slower)': '场景检测（较慢）',
  'Max frames per video': '每个视频最大帧数',
  'Minimum interval (seconds)': '最小间隔（秒）',
  'Frame width': '帧宽度',
  '240 px (smallest)': '240 px（最小）',
  '320 px (recommended)': '320 px（推荐）',
  '480 px (sharper previews)': '480 px（更清晰预览）',
  'Duplicate threshold (0–32)': '去重阈值（0–32）',
  'Scene threshold (0.05–0.95)': '场景阈值（0.05–0.95）',
  'Keep frame previews': '保留帧预览',
  'Low-priority indexing': '低优先级索引',
  '≈ {frames} frames · ≈ {mb} MB per 2-hour movie':
    '约 {frames} 帧 · 每 2 小时视频约 {mb} MB',
  ' · scene detection needs a full decode': ' · 场景检测需要完整解码',
  'Saving…': '保存中…',
  'AI Models': 'AI 模型',
  'AI models': 'AI 模型',
  'Download the bundled CLIP model once (about 580 MB) to enable semantic search. Downloads are resumable and SHA-256 verified; everything runs offline afterwards.':
    '下载一次内置的 CLIP 模型（约 580 MB）即可启用语义搜索。下载支持断点续传并进行 SHA-256 校验，之后完全离线运行。',
  'Manifest URL (optional)': 'Manifest 地址（可选）',
  'Fetch manifest': '获取 Manifest',
  'Licenses & notices': '许可证与声明',
  'No download URL in manifest': 'Manifest 中没有下载地址',
  '{n} file': '{n} 个文件',
  '{n} files': '{n} 个文件',
  ' · installed': ' · 已安装',
  'No downloadable models in the manifest. You can still import files manually below.':
    'Manifest 中没有可下载的模型。你仍可在下方手动导入文件。',
  'Models Directory': '模型目录',
  'Tokenizer': '分词器',
  'Without these files, search falls back to keywords and metadata:':
    '缺少这些文件时，搜索将回退到关键词和元数据匹配：',
  'Library Stats': '媒体库统计',
  'Total Assets': '素材总数',
  'Coverage': '覆盖率',
  'Storage & Privacy': '存储与隐私',
  'Everything MediaMind AI stores lives under this folder. You can safely delete orphaned thumbnails / vectors from here.':
    'MediaMind AI 存储的所有内容都在此文件夹下。你可以在此安全删除孤立的缩略图 / 向量。',
  'Clean orphaned data': '清理孤立数据',
  'Cleaning…': '清理中…',
  'Deletes cache files and DB rows whose asset no longer exists on disk':
    '删除素材已不在磁盘上的缓存文件和数据库记录',
  'Data folder': '数据目录',
  'SQLite database': 'SQLite 数据库',
  'Thumbnail cache': '缩略图缓存',
  'Config file': '配置文件',
  'Loading storage paths…': '正在加载存储路径…',
  'No media files are ever deleted by MediaMind. AI embeddings, thumbnails, and subtitles can be re-generated from the originals at any time.':
    'MediaMind 绝不会删除任何媒体文件。AI 向量、缩略图和字幕随时可以从原始文件重新生成。',
  '✨ AI model is installed': '✨ AI 模型已安装',
  'MediaMind can now run semantic search. Start indexing to generate vectors for your library.':
    'MediaMind 现在可以运行语义搜索。开始索引以为你的媒体库生成向量。',
  'Click to copy full path': '点击复制完整路径',
  'copied': '已复制',
  'Downloading a static FFmpeg build — this can take a few minutes…':
    '正在下载静态 FFmpeg 构建包——这可能需要几分钟…',
  'Installed to {path}': '已安装到 {path}',
  'Install failed: {err}': '安装失败：{err}',
  'Cleaned up: {list}': '已清理：{list}',
  'Nothing to clean up.': '没有需要清理的内容。',
  'Cleanup failed: {err}': '清理失败：{err}',
  '{n} frame rows': '{n} 条帧记录',
  '{n} embedding rows': '{n} 条向量记录',
  '{n} transcript rows': '{n} 条字幕记录',
  '{n} movie meta rows': '{n} 条影片元数据记录',
  '{n} orphan thumbnail files': '{n} 个孤立缩略图文件',
  '{n} completed task rows': '{n} 条已完成任务记录',
  'Saved. Re-index a video (or start indexing) to apply.':
    '已保存。重新索引视频（或开始索引）以应用。',
  'Save failed: {err}': '保存失败：{err}',
  'Model imported. Restart indexing to generate embeddings.':
    '模型已导入。重新开始索引以生成向量。',
  'Import failed: {err}': '导入失败：{err}',
  'Tokenizer imported.': '分词器已导入。',
  'Download complete. Restart indexing to use the model.':
    '下载完成。重新开始索引即可使用该模型。',
  'Download failed: {err}': '下载失败：{err}',
  'Model files removed.': '模型文件已移除。',
  'Remove failed: {err}': '移除失败：{err}',
  'Verification failed: {files}': '校验失败：{files}',
  'All files verified (SHA-256 OK).': '所有文件校验通过（SHA-256 正常）。',
  'Verification error: {err}': '校验出错：{err}',
  'Manifest reloaded.': 'Manifest 已重新加载。',
  'Manifest load failed: {err}': 'Manifest 加载失败：{err}',
  'Queued {n} tasks for indexing.': '已排队 {n} 个索引任务。',
  'Failed: {err}': '失败：{err}',

  // ---- Licenses ----
  '← Back': '← 返回',
  'Licenses & Notices': '许可证与声明',
  'Model Licenses': '模型许可证',
  'Each model carries its own license, independent of the application license.':
    '每个模型都有自己的许可证，与应用本身的许可证无关。',
  'No models described in the manifest.': 'Manifest 中未描述任何模型。',
  'see upstream': '见上游',
  'License:': '许可证：',
  'License text': '许可证文本',
  'Model card': '模型卡',
  '(not provided)': '（未提供）',
  'Third-Party Software': '第三方软件',
  '— MIT License. Used for local inference when the AI feature is enabled.':
    '— MIT 许可证。启用 AI 功能时用于本地推理。',
  '— model implementation and weights are licensed by their respective authors; see the model card.':
    '— 模型实现和权重的许可见其各自作者；详情请参阅模型卡。',
  '— invoked as an external program for video thumbnails and keyframes. Its license depends on the installed build (LGPL/GPL); FFmpeg is not bundled or redistributed by this app.':
    '— 作为外部程序调用，用于视频缩略图和关键帧。其许可证取决于所安装的构建版本（LGPL/GPL）；本应用不捆绑也不重新分发 FFmpeg。',
  '— MIT/Apache-2.0; full dependency notices are available in the repository.':
    '— MIT/Apache-2.0；完整的依赖声明可在代码仓库中查看。',
  'ONNX Runtime': 'ONNX Runtime',
  'OpenCLIP / CLIP': 'OpenCLIP / CLIP',
  'FFmpeg': 'FFmpeg',
  'Rust crates & Tauri': 'Rust crates 与 Tauri',
  'Model Distribution': '模型分发',
  'Models are downloaded from the manifest and verified with SHA-256 before installation. Model files are never uploaded; inference runs entirely on this machine. If a model is missing or fails to download, search automatically falls back to keyword and metadata matching.':
    '模型从 Manifest 下载，并在安装前进行 SHA-256 校验。模型文件从不上传，推理完全在本机运行。如果模型缺失或下载失败，搜索会自动回退到关键词和元数据匹配。',
  'Manifest: {path}': 'Manifest：{path}',

  // ---- Add Source ----
  'Add Media Source': '添加媒体来源',
  'Step 1 · Select a folder': '第 1 步 · 选择文件夹',
  'Step 2 · Confirm import': '第 2 步 · 确认导入',
  'Browse to a folder...': '浏览文件夹…',
  'OR': '或',
  'Directory path': '目录路径',
  'Display name (optional)': '显示名称（可选）',
  'My Vacation Photos': '我的度假照片',
  'Please select or enter a valid directory path': '请选择或输入有效的目录路径',
  'Failed to add source': '添加来源失败',
  'Full path': '完整路径',
  'Unnamed source': '未命名来源',
  'Images: JPG, PNG, HEIC, WebP, BMP, TIFF, AVIF':
    '图片：JPG、PNG、HEIC、WebP、BMP、TIFF、AVIF',
  'Videos: MP4, MOV, AVI, MKV, WEBM, M4V': '视频：MP4、MOV、AVI、MKV、WEBM、M4V',
  'Subfolders are included; hidden files and system directories are skipped.':
    '包含子文件夹；跳过隐藏文件和系统目录。',
  'Original files are read-only — never moved or modified.':
    '原始文件只读——绝不会被移动或修改。',
  'Adding...': '添加中…',
  'Add & Scan': '添加并扫描',

  // ---- Indexing status bar ----
  'Start AI Indexing': '开始 AI 索引',
  '{n} pending': '{n} 待处理',
  'No AI model — thumbnails only': '无 AI 模型——仅生成缩略图',
  'Install a model in Settings → AI Models': '在 设置 → AI 模型 中安装模型',
  'Open the Task Center for per-file progress and errors':
    '打开任务中心查看每个文件的进度和错误',
  'No task running — press Start AI Indexing': '没有运行中的任务——请点击“开始 AI 索引”',
  'AI Indexing in progress': 'AI 索引进行中',
  'Retry any previously-failed tasks': '重试之前失败的任务',
  'FAILED: {err}': '失败：{err}',

  // ---- Media card ----
  'Properties': '属性',
  'Select': '选择',

  // ---- Asset detail ----
  'Thumbnail': '缩略图',
  'AI embedding': 'AI 向量',
  'Video frames': '视频帧',
  'Previous (←)': '上一个（←）',
  'Next (→)': '下一个（→）',
  'Jumped to {time}': '已跳转到 {time}',
  'No preview available': '无可用预览',
  'Open': '打开',
  'Show in file manager': '在文件管理器中显示',
  'Reveal': '显示',
  'Download (copy to folder)': '下载（复制到文件夹）',
  'Re-index video (frames, subtitles, metadata)': '重新索引视频（帧、字幕、元数据）',
  'Regenerate thumbnail and AI tag': '重新生成缩略图和 AI 标签',
  'This file is offline. Reconnect the drive containing it, then rescan the source.':
    '此文件已离线。请重新连接所在磁盘，然后重新扫描来源。',
  'AI Indexing & Tags': 'AI 索引与标签',
  'Queue thumbnail, embedding and (for video) frame extraction for this file':
    '为此文件排队缩略图、向量以及（视频）关键帧提取',
  'Queuing…': '排队中…',
  'Re-index video': '重新索引视频',
  'Start AI indexing': '开始 AI 索引',
  'Not indexed yet. Click “Start AI indexing” to queue this file.':
    '尚未索引。点击“开始 AI 索引”将此文件加入队列。',
  'AI indexing complete — this file is searchable.':
    'AI 索引完成——此文件可被搜索。',
  'Thumbnail ready, but no AI embedding was produced. Install an AI model in Settings to enable visual search.':
    '缩略图已生成，但未生成 AI 向量。请在设置中安装 AI 模型以启用视觉搜索。',
  'Image vectors': '图像向量',
  'Keyframes': '关键帧',
  'Subtitle cues': '字幕条目',
  'No tags yet': '还没有标签',
  'Add a tag and press Enter': '添加标签后按回车',
  'Queued {n} tasks. Progress is shown under AI Tags.':
    '已排队 {n} 个任务。进度显示在“AI 标签”下。',
  'Nothing to re-index for this file (it may already be queued).':
    '此文件没有需要重新索引的内容（可能已在队列中）。',
  'Re-index failed: {err}': '重新索引失败：{err}',
  'Saving tags failed: {err}': '保存标签失败：{err}',
  'Could not open the file.': '无法打开文件。',
  'Could not reveal the file in the file manager.': '无法在文件管理器中显示该文件。',
  'Exported {n}, failed {m}.': '已导出 {n} 项，失败 {m} 项。',
  'Exported to {dir}': '已导出到 {dir}',
  'Export failed.': '导出失败。',
  'Task log': '任务日志',
  'Engine and ffmpeg output — use this to diagnose failures.':
    '索引引擎与 ffmpeg 输出——用于排查失败原因。',
  '{n} warnings/errors': '{n} 条警告/错误',
  'Info': '信息',
  'Warn': '警告',
  'Auto-scroll': '自动滚动',
  'Expand': '展开',
  'Collapse': '收起',
  'No log output yet. Start indexing to see progress and errors here.':
    '暂无日志输出。开始索引后，这里会显示进度和错误。',
  'Failed items': '失败项',
  'No failed items.': '没有失败项。',
  '(no error message recorded)': '（未记录错误信息）',

  // Face analysis / people
  'People': '人物',
  'Analyzed {faces} faces · {people} people': '已分析 {faces} 张人脸 · {people} 个人物',
  'Start analysis': '开始分析',
  'Re-analyze': '重新分析',
  'Re-cluster': '重新聚类',
  'Person {n}': '人物 {n}',
  'Has faces': '含人脸',
  'Only show assets with detected faces': '仅显示检测到人脸的素材',
  'Face models are not installed. Download them in Settings › Models.':
    '人脸模型未安装，请到「设置 › 模型」中下载。',
  'Face analysis is off. Enable it in Settings to scan your library.':
    '人脸分析未开启。到「设置」开启后会扫描素材库。',
  'No faces detected yet.': '还没有检测到人脸。',
  'Analyzing faces…': '正在分析人脸…',
  'Clustering faces…': '正在聚类…',
  'Back to people': '返回人物',
  'Move up': '上移',
  'Move down': '下移',
  '{assets} assets · {faces} faces': '{assets} 个素材 · {faces} 张人脸',
  'Performance': '性能',
  'How many CPU cores indexing uses. Eco keeps the machine responsive, Turbo uses nearly every core for the fastest analysis.':
    '控制索引使用多少 CPU 核心。节能模式保持电脑流畅，极速模式几乎用满所有核心以获得最快分析速度。',
  '{cores} logical cores detected': '检测到 {cores} 个逻辑核心',
  'Eco': '节能',
  'Turbo': '极速',
  'workers': '个工作线程',
  'The worker pool restarts immediately so the new mode applies right away.':
    '工作线程池会立即重启，新模式即刻生效。',
  'Face analysis': '人脸分析',
  'Face detection': '人脸检测',
  'Face clustering': '人物聚类',
  'Analyze photos and video key frames locally to group faces into people.':
    '在本地分析照片与视频关键帧，把同一张脸归到同一个人物下。',
  'Enable face analysis': '启用人脸分析',
  'Face models are required before analysis can start.':
    '开始分析前需要先下载人脸模型。',
  'Queued {n} assets for face analysis.': '已加入 {n} 个素材等待人脸分析。',
  'Analyzing…': '分析中…',
  'Preparing…': '准备中…',
  '{n} assets not analyzed yet': '还有 {n} 个素材未分析',
  '{n} assets failed. Retry them in the Task Center.':
    '{n} 个素材分析失败，可在任务中心重试。',
  'No faces detected yet. Start analysis to scan your library.':
    '还没有检测到人脸，点击「开始分析」扫描素材库。',
  // AI auto-tagging (0.7.0)
  'AI auto-tagging': 'AI 自动标签',
  'Zero-shot CLIP labels your indexed photos with tags like “风景” or “美食”, fully offline. These tags power smart collections and search.':
    '用零样本 CLIP 在本地为已索引的照片打上「风景」「美食」等标签，完全离线。这些标签可用于智能集合与搜索。',
  'Enable AI auto-tagging': '启用 AI 自动标签',
  'Minimum similarity': '最低相似度',
  'Max tags per asset': '单个素材最多标签数',
  'Lower = more tags (noisier); higher = fewer, stricter tags.':
    '越低标签越多（更杂）；越高标签越少、更严格。',
  'Candidates': '候选词',
  'Add candidate': '添加候选词',
  'Label': '标签名',
  'Prompt (English)': '提示词（英文）',
  'Remove candidate': '删除候选词',
  'No candidates — add at least one.': '还没有候选词，至少添加一个。',
  'Label is the tag stored; prompt is the English text embedded by CLIP (empty falls back to the label).':
    '标签名是写入素材的标签；提示词是 CLIP 用于生成向量的英文文本（留空则使用标签名）。',
  'Tagging in progress…': '正在打标…',
  'Last run: {done} done, {failed} failed.': '上次运行：完成 {done}，失败 {failed}。',
  'Save settings': '保存设置',
  'Saved.': '已保存。',
  'Start auto-tagging': '开始自动打标',
  'Running…': '运行中…',
  'Regenerate all': '全部重新生成',
  'Re-tagging all {n} image(s) from scratch…': '正在从头重新为 {n} 张图片打标…',
  'Tagging {n} image(s) that still have no AI tags…': '正在为 {n} 张尚无 AI 标签的图片打标…',
  'A tagging pass is already running.': '已有一次打标任务在运行。',
  'Drop existing AI tags and re-tag the whole library': '清除已有 AI 标签并为整个素材库重新打标',
  'Start failed: {err}': '启动失败：{err}',
  'AI-generated tag': 'AI 生成的标签',
  'Manual tag': '手动标签',
  'Regenerate AI tags': '重新生成 AI 标签',
  'Regenerating…': '重新生成中…',
  'Regenerated {n} AI tag(s) for this file.': '已为此文件重新生成 {n} 个 AI 标签。',
  'No AI tags matched — try lowering the threshold in Settings.':
    '没有匹配的 AI 标签，可在设置中降低阈值后重试。',
  'Regenerating tags failed: {err}': '重新生成标签失败：{err}',
  'Violet chips are AI-generated; you can remove or override them.':
    '紫色标签由 AI 生成，可删除或手动覆盖。',
  'Re-run AI tagging for this file with the current settings': '用当前设置为此文件重新运行 AI 打标',
};

export type I18nKey = keyof typeof messages;

/** Returns a translator bound to the current UI language. */
export function useT() {
  const lang = useSettingsStore((s) => s.language);
  return (key: string, vars?: Record<string, string | number>) => {
    const entry = messages[key];
    let text = entry
      ? entry[lang]
      : lang === 'zh'
        ? (zhPhrases[key] ?? key)
        : key;
    if (vars) {
      for (const [name, value] of Object.entries(vars)) {
        text = text.replace(
          new RegExp(`\\{${name}\\}`, 'g'),
          () => String(value),
        );
      }
    }
    return text;
  };
}
