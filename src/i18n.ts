import { useSettingsStore } from './stores';

export type Lang = 'zh' | 'en';

/**
 * UI strings. Chinese is the default language; English is kept in sync here.
 * Components read the current language from the settings store through `useT`.
 */
const messages: Record<string, { zh: string; en: string }> = {
  // Navigation
  'nav.allMedia': { zh: '全部媒体', en: 'All Media' },
  'nav.search': { zh: 'AI 搜索', en: 'AI Search' },
  'nav.timeline': { zh: '时间线', en: 'Timeline' },
  'nav.favorites': { zh: '收藏', en: 'Favorites' },
  'nav.collections': { zh: '合集', en: 'Collections' },
  'nav.duplicates': { zh: '重复项', en: 'Duplicates' },
  'nav.sources': { zh: '来源', en: 'Sources' },
  'nav.tasks': { zh: '任务中心', en: 'Task Center' },
  'nav.settings': { zh: '设置', en: 'Settings' },
  'nav.localFirst': { zh: '本地优先搜索', en: 'Local-first Search' },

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
  'search.noMatches': {
    zh: '没有匹配结果。可以换一个描述、电影标题、演员名或字幕原句。',
    en: 'No matches. Try a different description, a movie title or actor name, or an exact line from the subtitles.',
  },
  'search.keywordOnly': {
    zh: '仅关键词结果——AI 模型未安装。在 设置 → AI 模型 中安装后可启用语义搜索。',
    en: 'Keyword results only — the AI model is not installed. Install a model in Settings → AI Models to enable semantic search.',
  },
};

export type I18nKey = keyof typeof messages;

/** Returns a translator bound to the current UI language. */
export function useT() {
  const lang = useSettingsStore((s) => s.language);
  return (key: I18nKey, vars?: Record<string, string>) => {
    const entry = messages[key];
    let text = entry ? entry[lang] : String(key);
    if (vars) {
      for (const [name, value] of Object.entries(vars)) {
        text = text.replace(new RegExp(`\\{${name}\\}`, 'g'), value);
      }
    }
    return text;
  };
}
