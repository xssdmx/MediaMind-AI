import React from 'react';
import { X, Heart, Download, ExternalLink, Play, FileImage, FileVideo, Calendar, Folder, Hash, Maximize, Clock, RefreshCw, Plus, Layers } from 'lucide-react';
import { MediaAsset, MediaSourceInfo, MovieMeta, AssetIndexStatus, AssetTag } from '../types';
import {
  getAssetPath,
  fileUrl,
  thumbUrl,
  openPathWith,
  revealInFileManager,
  pickDirectory,
  exportAssets,
  getMovieMeta,
  queueSingleAsset,
  getAssetTags,
  setAssetTags,
  removeAssetTag,
  regenerateAutoTags,
  getAssetIndexStatus,
} from '../api';
import { useUIStore, useFavoritesStore, useSettingsStore } from '../stores';
import { useT } from '../i18n';
import CollectionPicker from './CollectionPicker';

const STAGE_LABEL: Record<string, string> = {
  thumbnail: 'Thumbnail',
  embedding: 'AI embedding',
  frame_extraction: 'Video frames',
  metadata: 'Metadata',
  scan: 'Scan',
};

function statusColor(status: string): string {
  switch (status) {
    case 'completed':
      return 'text-green-400';
    case 'running':
      return 'text-primary-400';
    case 'failed':
      return 'text-red-400';
    default:
      return 'text-surface-400';
  }
}

interface AssetDetailProps {
  asset: MediaAsset;
  source?: MediaSourceInfo;
  startTimeMs?: number | null;
  onPrev?: () => void;
  onNext?: () => void;
  hasPrev?: boolean;
  hasNext?: boolean;
}

const AssetDetail: React.FC<AssetDetailProps> = ({
  asset,
  source,
  startTimeMs = null,
  onPrev,
  onNext,
  hasPrev = false,
  hasNext = false,
}) => {
  const t = useT();
  const { closeAssetDetail } = useUIStore();
  const isFav = useFavoritesStore((s) => (asset.id ? s.ids.includes(asset.id) : false));
  const toggleFavorite = useFavoritesStore((s) => s.toggleFavorite);
  const [filePath, setFilePath] = React.useState<string>('');
  const [copied, setCopied] = React.useState(false);
  const [actionMsg, setActionMsg] = React.useState<string | null>(null);
  const videoRef = React.useRef<HTMLVideoElement>(null);
  const imageOpener = useSettingsStore((s) => s.imageOpener);
  const videoOpener = useSettingsStore((s) => s.videoOpener);

  React.useEffect(() => {
    if (asset.id) {
      getAssetPath(asset.id).then(setFilePath).catch(() => {});
    }
  }, [asset.id]);

  const handleToggleFavorite = React.useCallback(async () => {
    if (asset.id) {
      await toggleFavorite(asset.id).catch(() => {});
    }
  }, [asset.id, toggleFavorite]);

  const isVideo = asset.media_type === 'video';
  const opener = isVideo ? videoOpener : imageOpener;
  const [movieMeta, setMovieMeta] = React.useState<MovieMeta | null>(null);
  const [reindexBusy, setReindexBusy] = React.useState(false);
  const [tags, setTags] = React.useState<AssetTag[]>([]);
  const [tagInput, setTagInput] = React.useState('');
  const [tagsBusy, setTagsBusy] = React.useState(false);
  const [regenBusy, setRegenBusy] = React.useState(false);
  const [indexStatus, setIndexStatus] = React.useState<AssetIndexStatus | null>(null);
  const [showCollectionPicker, setShowCollectionPicker] = React.useState(false);

  React.useEffect(() => {
    if (!isVideo || !asset.id) {
      setMovieMeta(null);
      return;
    }
    getMovieMeta(asset.id).then(setMovieMeta).catch(() => setMovieMeta(null));
  }, [asset.id, isVideo]);

  const loadStatus = React.useCallback(() => {
    if (!asset.id) return;
    getAssetIndexStatus(asset.id)
      .then(setIndexStatus)
      .catch(() => {});
  }, [asset.id]);

  const loadTags = React.useCallback(() => {
    if (!asset.id) return;
    getAssetTags(asset.id)
      .then(setTags)
      .catch(() => {});
  }, [asset.id]);

  React.useEffect(() => {
    loadStatus();
    loadTags();
  }, [loadStatus, loadTags]);

  // While a stage is pending/running, poll so the panel reflects real progress
  // instead of staying frozen on the state it had when the panel opened.
  const hasActiveStage =
    indexStatus?.tasks.some((t) => t.status === 'pending' || t.status === 'running') ?? false;
  React.useEffect(() => {
    if (hasActiveStage) {
      const timer = setInterval(loadStatus, 2000);
      return () => clearInterval(timer);
    }
    // Stages just finished (or there are none): fetch the final state once so
    // the panel shows "completed" instead of freezing on the last running poll.
    loadStatus();
  }, [hasActiveStage, loadStatus]);

  const handleReindex = async () => {
    if (!asset.id) return;
    setReindexBusy(true);
    try {
      const queued = await queueSingleAsset(asset.id, true);
      setActionMsg(
        queued > 0
          ? t('Queued {n} tasks. Progress is shown under AI Tags.', { n: queued })
          : t('Nothing to re-index for this file (it may already be queued).'),
      );
      await loadStatus();
    } catch (e) {
      setActionMsg(t('Re-index failed: {err}', { err: String(e) }));
    } finally {
      setReindexBusy(false);
    }
  };

  const addTag = async () => {
    const value = tagInput.trim();
    if (!asset.id) return;
    if (!value || tags.some((t) => t.name === value)) {
      setTagInput('');
      return;
    }
    setTagsBusy(true);
    try {
      // Only the manual set is replaced; AI tags survive on the backend.
      const manual = tags.filter((t) => t.source === 'manual').map((t) => t.name);
      const next = await setAssetTags(asset.id, [...manual, value]);
      setTags(next);
      setTagInput('');
    } catch (e) {
      setActionMsg(t('Saving tags failed: {err}', { err: String(e) }));
    } finally {
      setTagsBusy(false);
    }
  };

  const removeTag = async (name: string) => {
    if (!asset.id) return;
    setTagsBusy(true);
    try {
      const next = await removeAssetTag(asset.id, name);
      setTags(next);
    } catch (e) {
      setActionMsg(t('Saving tags failed: {err}', { err: String(e) }));
    } finally {
      setTagsBusy(false);
    }
  };

  const regenerateTags = async () => {
    if (!asset.id) return;
    setRegenBusy(true);
    try {
      const n = await regenerateAutoTags(asset.id);
      setActionMsg(
        n > 0
          ? t('Regenerated {n} AI tag(s) for this file.', { n })
          : t('No AI tags matched — try lowering the threshold in Settings.'),
      );
      await loadTags();
    } catch (e) {
      setActionMsg(t('Regenerating tags failed: {err}', { err: String(e) }));
    } finally {
      setRegenBusy(false);
    }
  };

  const handleOpenFile = async () => {
    if (!filePath) return;
    try {
      await openPathWith(filePath, opener || null);
    } catch (e) {
      setActionMsg(t('Could not open the file.'));
    }
  };

  // "Open in Explorer" reveals the file in the OS file manager.
  const handleReveal = async () => {
    if (!filePath) return;
    try {
      await revealInFileManager(filePath);
    } catch (e) {
      setActionMsg(t('Could not reveal the file in the file manager.'));
    }
  };

  const handleExport = async () => {
    if (!asset.id) return;
    try {
      const dir = await pickDirectory();
      if (!dir) return;
      const res = await exportAssets([asset.id], dir);
      setActionMsg(
        res.failed > 0
          ? t('Exported {n}, failed {m}.', { n: res.exported, m: res.failed })
          : t('Exported to {dir}', { dir }),
      );
      setTimeout(() => setActionMsg(null), 3000);
    } catch (e) {
      setActionMsg(t('Export failed.'));
    }
  };

  // Keyboard shortcuts: Esc close, F favorite, Enter open, arrows navigate.
  React.useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') closeAssetDetail();
      else if (e.key === 'f' || e.key === 'F') handleToggleFavorite();
      else if (e.key === 'Enter' && filePath) handleOpenFile();
      else if (e.key === 'ArrowLeft' && hasPrev) onPrev?.();
      else if (e.key === 'ArrowRight' && hasNext) onNext?.();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [closeAssetDetail, handleToggleFavorite, filePath, hasPrev, hasNext, onPrev, onNext]);

  // Jump to the matched keyframe once the video metadata is available.
  const seekToStart = () => {
    if (startTimeMs != null && videoRef.current) {
      videoRef.current.currentTime = startTimeMs / 1000;
    }
  };
  React.useEffect(() => {
    seekToStart();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [startTimeMs]);

  // Photos use the large tier with graceful fallback; videos stream the file.
  const imageSources = [
    thumbUrl(asset, 'large'),
    thumbUrl(asset, 'medium'),
    filePath ? fileUrl(filePath) : '',
  ].filter((s, i, arr) => s && arr.indexOf(s) === i);
  const [imgIdx, setImgIdx] = React.useState(0);
  React.useEffect(() => {
    setImgIdx(0);
  }, [asset.id, filePath]);
  const imagePreview = imageSources[imgIdx] ?? '';
  const previewPath = isVideo ? (filePath ? fileUrl(filePath) : '') : imagePreview;

  return (
    <div className="fixed inset-0 z-50 flex">
      {/* Backdrop */}
      <div
        className="absolute inset-0 bg-black/60 backdrop-blur-sm"
        onClick={closeAssetDetail}
      />

      {/* Side panel */}
      <div className="relative ml-auto w-full max-w-xl h-full bg-surface-900 border-l border-surface-800 flex flex-col shadow-2xl animate-in slide-in-from-right">
        {/* Header */}
        <div className="flex items-center justify-between p-4 border-b border-surface-800">
          <div className="flex items-center gap-2">
            {isVideo ? (
              <FileVideo className="w-5 h-5 text-primary-400" />
            ) : (
              <FileImage className="w-5 h-5 text-primary-400" />
            )}
            <span className="text-white font-medium truncate max-w-xs" title={asset.filename}>
              {movieMeta?.title
                ? `${movieMeta.title}${movieMeta.year ? ` (${movieMeta.year})` : ''}`
                : asset.filename}
            </span>
          </div>
          <div className="flex items-center gap-1">
            <button
              onClick={onPrev}
              disabled={!hasPrev}
              className="p-2 rounded-lg hover:bg-surface-800 text-surface-400 hover:text-white disabled:opacity-30 transition-colors"
              title={t('Previous (←)')}
            >
              ‹
            </button>
            <button
              onClick={onNext}
              disabled={!hasNext}
              className="p-2 rounded-lg hover:bg-surface-800 text-surface-400 hover:text-white disabled:opacity-30 transition-colors"
              title={t('Next (→)')}
            >
              ›
            </button>
            <button
              onClick={closeAssetDetail}
              className="p-2 rounded-lg hover:bg-surface-800 text-surface-400 hover:text-white transition-colors"
            >
              <X className="w-5 h-5" />
            </button>
          </div>
        </div>

        {/* Preview area */}
        <div className="relative flex-1 bg-black flex items-center justify-center overflow-hidden">
          {previewPath ? (
            isVideo ? (
              <div className="relative w-full h-full flex items-center justify-center">
                <video
                  ref={videoRef}
                  src={previewPath}
                  controls
                  onLoadedMetadata={seekToStart}
                  className="max-w-full max-h-full object-contain"
                />
                {startTimeMs != null && (
                  <div className="absolute top-3 left-3 bg-black/70 text-white text-xs px-2 py-1 rounded backdrop-blur-sm">
                    {t('Jumped to {time}', { time: formatDuration(startTimeMs) })}
                  </div>
                )}
              </div>
            ) : (
              <img
                src={previewPath}
                alt={asset.filename}
                className="max-w-full max-h-full object-contain"
                onError={() => setImgIdx((i) => i + 1)}
              />
            )
          ) : (
            <div
              className="w-full h-full flex items-center justify-center"
              style={{
                background:
                  'linear-gradient(135deg, hsl(220, 40%, 15%), hsl(280, 30%, 12%))',
              }}
            >
              {isVideo ? (
                <div className="w-20 h-20 rounded-full bg-white/10 flex items-center justify-center">
                  <Play className="w-10 h-10 text-white ml-2" />
                </div>
              ) : (
                <div className="text-surface-600 text-sm">{t('No preview available')}</div>
              )}
            </div>
          )}
        </div>

        {/* Actions */}
        <div className="flex items-center gap-2 p-4 border-b border-surface-800">
          <button
            onClick={handleOpenFile}
            className="flex-1 flex items-center justify-center gap-2 bg-primary-600 hover:bg-primary-500 text-white py-2.5 rounded-lg font-medium transition-colors"
          >
            <ExternalLink className="w-4 h-4" />
            {t('Open')}
          </button>
          <button
            onClick={handleReveal}
            className="flex items-center justify-center gap-2 bg-surface-800 hover:bg-surface-700 text-white px-3 py-2.5 rounded-lg font-medium transition-colors"
            title={t('Show in file manager')}
          >
            <Folder className="w-4 h-4" />
            {t('Reveal')}
          </button>
          <button
            onClick={handleToggleFavorite}
            className={
              'p-2.5 rounded-lg transition-colors ' +
              (isFav
                ? 'bg-red-500/20 text-red-400 hover:bg-red-500/30'
                : 'bg-surface-800 text-surface-400 hover:text-white hover:bg-surface-700')
            }
          >
            <Heart className={'w-5 h-5 ' + (isFav ? 'fill-current' : '')} />
          </button>
          <button
            onClick={handleExport}
            className="p-2.5 rounded-lg bg-surface-800 text-surface-400 hover:text-white hover:bg-surface-700 transition-colors"
            title={t('Download (copy to folder)')}
          >
            <Download className="w-5 h-5" />
          </button>
          <button
            onClick={() => setShowCollectionPicker(true)}
            disabled={!asset.id}
            className="p-2.5 rounded-lg bg-surface-800 text-surface-400 hover:text-white hover:bg-surface-700 transition-colors disabled:opacity-40"
            title={t('Add to collection')}
          >
            <Layers className="w-5 h-5" />
          </button>
          <button
            onClick={handleReindex}
            disabled={reindexBusy}
            className="p-2.5 rounded-lg bg-surface-800 text-surface-400 hover:text-white hover:bg-surface-700 transition-colors disabled:opacity-40"
            title={
              isVideo
                ? t('Re-index video (frames, subtitles, metadata)')
                : t('Regenerate thumbnail and AI tag')
            }
          >
            <RefreshCw className={'w-5 h-5 ' + (reindexBusy ? 'animate-spin' : '')} />
          </button>
        </div>

        {actionMsg && (
          <div className="px-4 py-2 text-xs text-surface-300 bg-surface-800/60">{actionMsg}</div>
        )}

        {/* Info panel */}
        <div className="flex-1 overflow-auto p-4 space-y-4">
          {/* File path */}
          <div className="bg-surface-800/50 rounded-lg p-3">
            <div className="flex items-center justify-between mb-1">
              <p className="text-xs text-surface-500 flex items-center gap-1">
                <Folder className="w-3 h-3" />
                {t('Location')}
              </p>
              <button
                onClick={() => {
                  if (filePath) {
                    navigator.clipboard?.writeText(filePath).then(() => {
                      setCopied(true);
                      setTimeout(() => setCopied(false), 1500);
                    }).catch(() => {});
                  }
                }}
                className="text-xs text-primary-400 hover:text-primary-300"
              >
                {copied ? t('Copied') : t('Copy')}
              </button>
            </div>
            <p className="text-sm text-surface-300 break-all">
              {filePath || t('Unavailable')}
            </p>
          </div>

          {asset.status === 'offline' && (
            <div className="bg-yellow-500/10 border border-yellow-500/30 text-yellow-400 text-xs p-3 rounded-lg">
              {t('This file is offline. Reconnect the drive containing it, then rescan the source.')}
            </div>
          )}

          {/* Details grid */}
          <div className="grid grid-cols-2 gap-3">
            <DetailItem
              icon={<FileImage className="w-4 h-4" />}
              label={t('Format')}
              value={asset.extension?.toUpperCase() || t('Unknown')}
            />
            <DetailItem
              icon={<Maximize className="w-4 h-4" />}
              label={t('Dimensions')}
              value={
                asset.width && asset.height
                  ? `${asset.width} × ${asset.height}`
                  : t('Unknown')
              }
            />
            <DetailItem
              icon={<Clock className="w-4 h-4" />}
              label={t('Size')}
              value={formatFileSize(asset.file_size, t('Unknown'))}
            />
            {isVideo && asset.duration_ms && (
              <DetailItem
                icon={<Play className="w-4 h-4" />}
                label={t('Duration')}
                value={formatDuration(asset.duration_ms)}
              />
            )}
            <DetailItem
              icon={<Calendar className="w-4 h-4" />}
              label={t('Taken')}
              value={formatTimestamp(
                asset.captured_at || asset.modified_at,
                t('Unknown'),
              )}
            />
            <DetailItem
              icon={<Hash className="w-4 h-4" />}
              label={t('Indexed')}
              value={
                (indexStatus?.ai_indexed ?? asset.ai_indexed) ? t('Yes') : t('Pending')
              }
              valueClass={
                (indexStatus?.ai_indexed ?? asset.ai_indexed)
                  ? 'text-green-400'
                  : 'text-yellow-400'
              }
            />
          </div>

          {/* Movie metadata (title / cast parsed locally) */}
          {isVideo && movieMeta && (movieMeta.title || movieMeta.actors.length > 0) && (
            <div className="bg-surface-800/50 rounded-lg p-3">
              <p className="text-xs text-surface-500 mb-2">{t('Movie')}</p>
              <p className="text-sm text-surface-200 font-medium">
                {movieMeta.title || asset.filename}
                {movieMeta.year ? ` (${movieMeta.year})` : ''}
              </p>
              {movieMeta.director && (
                <p className="text-xs text-surface-400 mt-1">
                  {t('Director: {name}', { name: movieMeta.director })}
                </p>
              )}
              {movieMeta.actors.length > 0 && (
                <p className="text-xs text-surface-400 mt-1">
                  {t('Cast: {names}', { names: movieMeta.actors.join(', ') })}
                </p>
              )}
              {movieMeta.plot && (
                <p className="text-xs text-surface-500 mt-2 line-clamp-3">{movieMeta.plot}</p>
              )}
            </div>
          )}

          {/* Source info */}
          {source && (
            <div className="bg-surface-800/50 rounded-lg p-3">
              <p className="text-xs text-surface-500 mb-2">{t('Source')}</p>
              <div className="flex items-center gap-2">
                <div
                  className={
                    'w-2 h-2 rounded-full ' +
                    (source.source.status === 'online'
                      ? 'bg-green-500'
                      : 'bg-surface-500')
                  }
                />
                <span className="text-sm text-surface-300">
                  {source.source.display_name || source.source.root_path}
                </span>
              </div>
            </div>
          )}

          {/* AI indexing status + editable tags */}
          <div className="bg-surface-800/50 rounded-lg p-3">
            <div className="flex items-center justify-between mb-2">
              <p className="text-xs text-surface-500">{t('AI Indexing & Tags')}</p>
              <button
                onClick={handleReindex}
                disabled={reindexBusy}
                className="flex items-center gap-1 text-xs px-2 py-1 rounded-md bg-primary-600/20 text-primary-300 hover:bg-primary-600/30 disabled:opacity-50"
                title={t(
                  'Queue thumbnail, embedding and (for video) frame extraction for this file',
                )}
              >
                <RefreshCw className={'w-3.5 h-3.5 ' + (reindexBusy ? 'animate-spin' : '')} />
                {reindexBusy
                  ? t('Queuing…')
                  : isVideo
                    ? t('Re-index video')
                    : t('Start AI indexing')}
              </button>
            </div>

            {/* Per-stage status so the user can see what this file is doing */}
            {indexStatus && indexStatus.tasks.length > 0 && (
              <div className="space-y-1 mb-2">
                {indexStatus.tasks.map((task) => (
                  <div
                    key={task.task_type}
                    className="flex items-center justify-between text-[11px]"
                  >
                    <span className="text-surface-400">
                      {t(STAGE_LABEL[task.task_type] ?? task.task_type)}
                    </span>
                    <span className={statusColor(task.status)}>
                      {t(task.status)}
                      {task.status === 'running' && task.progress > 0
                        ? ` · ${Math.round(task.progress)}%`
                        : ''}
                    </span>
                  </div>
                ))}
                {indexStatus.tasks
                  .filter((task) => task.status === 'failed' && task.error_message)
                  .map((task) => (
                    <p
                      key={`${task.task_type}-err`}
                      className="text-[11px] text-red-300/90 break-all"
                    >
                      {task.error_message}
                    </p>
                  ))}
              </div>
            )}
            {!indexStatus || indexStatus.tasks.length === 0 ? (
              <p className="text-[11px] text-surface-600 mb-2">
                {t('Not indexed yet. Click “Start AI indexing” to queue this file.')}
              </p>
            ) : null}

            {/* Explicit outcome so a finished run is not silent */}
            {indexStatus && indexStatus.tasks.length > 0 && (
              indexStatus.ai_indexed ? (
                <p className="text-[11px] text-green-400 mb-2">
                  {t('AI indexing complete — this file is searchable.')}
                </p>
              ) : indexStatus.tasks.every((task) => task.status === 'completed') ? (
                <p className="text-[11px] text-yellow-400/90 mb-2">
                  {t(
                    'Thumbnail ready, but no AI embedding was produced. Install an AI model in Settings to enable visual search.',
                  )}
                </p>
              ) : null
            )}

            {/* What the analysis actually produced, not just a status line */}
            {indexStatus && (
              <div className="grid grid-cols-3 gap-2 mb-2 text-[11px]">
                <div className="bg-surface-900/60 rounded p-2">
                  <p className="text-surface-500">{t('Image vectors')}</p>
                  <p className="text-surface-200">
                    {indexStatus.embedding_count}
                    {indexStatus.embedding_dim > 0
                      ? ` × ${indexStatus.embedding_dim}-d`
                      : ''}
                  </p>
                </div>
                <div className="bg-surface-900/60 rounded p-2">
                  <p className="text-surface-500">{t('Keyframes')}</p>
                  <p className="text-surface-200">{indexStatus.frame_count}</p>
                </div>
                <div className="bg-surface-900/60 rounded p-2">
                  <p className="text-surface-500">{t('Subtitle cues')}</p>
                  <p className="text-surface-200">{indexStatus.transcript_count}</p>
                </div>
              </div>
            )}

            {/* Editable tags — violet chips are AI-generated, blue are manual */}
            <div className="flex flex-wrap gap-1.5 mb-2">
              {tags.map((tag) => {
                const ai = tag.source === 'ai';
                return (
                  <span
                    key={`${tag.source}-${tag.name}`}
                    className={
                      'inline-flex items-center gap-1 text-xs px-2 py-0.5 rounded-full border ' +
                      (ai
                        ? 'bg-violet-500/20 text-violet-300 border-violet-500/30'
                        : 'bg-primary-500/20 text-primary-300 border-primary-500/30')
                    }
                    title={ai ? t('AI-generated tag') : t('Manual tag')}
                  >
                    {ai && (
                      <span className="text-[9px] font-semibold uppercase tracking-wide opacity-80">
                        AI
                      </span>
                    )}
                    {tag.name}
                    <button
                      onClick={() => removeTag(tag.name)}
                      disabled={tagsBusy}
                      className="opacity-60 hover:opacity-100 disabled:opacity-40"
                      title={t('Remove tag')}
                    >
                      ×
                    </button>
                  </span>
                );
              })}
              {tags.length === 0 && (
                <span className="text-xs text-surface-600">{t('No tags yet')}</span>
              )}
            </div>
            <div className="flex gap-1.5">
              <input
                value={tagInput}
                onChange={(e) => setTagInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    addTag();
                  }
                }}
                placeholder={t('Add a tag and press Enter')}
                className="flex-1 bg-surface-900 border border-surface-700 rounded-md px-2 py-1 text-xs text-surface-200 placeholder-surface-600 focus:outline-none focus:border-primary-500"
              />
              <button
                onClick={addTag}
                disabled={tagsBusy || !tagInput.trim()}
                className="flex items-center gap-1 text-xs px-2 py-1 rounded-md bg-surface-700 text-surface-200 hover:bg-surface-600 disabled:opacity-40"
              >
                <Plus className="w-3 h-3" />
                {t('Add')}
              </button>
            </div>
            <div className="flex items-center justify-between mt-2">
              <span className="text-[11px] text-surface-600">
                {t('Violet chips are AI-generated; you can remove or override them.')}
              </span>
              <button
                onClick={regenerateTags}
                disabled={regenBusy || tagsBusy}
                className="flex items-center gap-1 text-[11px] px-2 py-1 rounded-md bg-surface-700 text-surface-200 hover:bg-surface-600 disabled:opacity-40"
                title={t('Re-run AI tagging for this file with the current settings')}
              >
                <RefreshCw className={'w-3 h-3 ' + (regenBusy ? 'animate-spin' : '')} />
                {regenBusy ? t('Regenerating…') : t('Regenerate AI tags')}
              </button>
            </div>
          </div>
        </div>
      </div>

      {showCollectionPicker && asset.id && (
        <CollectionPicker
          assetIds={[asset.id]}
          onClose={() => setShowCollectionPicker(false)}
          onAdded={(name, count) => {
            setActionMsg(t('Added {n} item(s) to “{name}”', { n: count, name }));
            setTimeout(() => setActionMsg(null), 3000);
          }}
        />
      )}
    </div>
  );
};

const DetailItem: React.FC<{
  icon: React.ReactNode;
  label: string;
  value: string;
  valueClass?: string;
}> = ({ icon, label, value, valueClass = 'text-surface-200' }) => (
  <div className="bg-surface-800/50 rounded-lg p-3">
    <div className="flex items-center gap-1.5 text-surface-500 text-xs mb-1">
      {icon}
      {label}
    </div>
    <p className={'text-sm font-medium truncate ' + valueClass}>{value}</p>
  </div>
);

function formatFileSize(bytes: number | null, unknown = 'Unknown'): string {
  if (!bytes) return unknown;
  const units = ['B', 'KB', 'MB', 'GB'];
  let size = bytes;
  let idx = 0;
  while (size >= 1024 && idx < units.length - 1) {
    size /= 1024;
    idx++;
  }
  return idx === 0 ? `${size} B` : `${size.toFixed(1)} ${units[idx]}`;
}

function formatDuration(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const secs = seconds % 60;
  if (hours > 0) return `${hours}:${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  return `${minutes}:${String(secs).padStart(2, '0')}`;
}

function formatTimestamp(ts: number | null, unknown = 'Unknown'): string {
  if (!ts) return unknown;
  try {
    return new Date(ts * 1000).toLocaleString();
  } catch {
    return unknown;
  }
}

export default AssetDetail;
