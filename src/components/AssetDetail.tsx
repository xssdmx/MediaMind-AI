import React from 'react';
import { X, Heart, Download, ExternalLink, Play, FileImage, FileVideo, Calendar, Folder, Hash, Maximize, Clock, RefreshCw } from 'lucide-react';
import { MediaAsset, MediaSourceInfo, MovieMeta } from '../types';
import { getAssetPath, fileUrl, thumbUrl, openPathWith, revealInFileManager, pickDirectory, exportAssets, getMovieMeta, queueSingleAsset } from '../api';
import { useUIStore, useFavoritesStore, useSettingsStore } from '../stores';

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

  React.useEffect(() => {
    if (!isVideo || !asset.id) {
      setMovieMeta(null);
      return;
    }
    getMovieMeta(asset.id).then(setMovieMeta).catch(() => setMovieMeta(null));
  }, [asset.id, isVideo]);

  const handleReindex = async () => {
    if (!asset.id) return;
    setReindexBusy(true);
    try {
      await queueSingleAsset(asset.id, true);
      setActionMsg(
        isVideo
          ? 'Video re-indexing queued. Frames, subtitles and metadata will be refreshed.'
          : 'Re-indexing queued. Thumbnail and AI embedding will be regenerated.',
      );
    } catch (e) {
      setActionMsg(`Re-index failed: ${String(e)}`);
    } finally {
      setReindexBusy(false);
    }
  };

  const handleOpenFile = async () => {
    if (!filePath) return;
    try {
      await openPathWith(filePath, opener || null);
    } catch (e) {
      setActionMsg('Could not open the file.');
    }
  };

  // "Open in Explorer" reveals the file in the OS file manager.
  const handleReveal = async () => {
    if (!filePath) return;
    try {
      await revealInFileManager(filePath);
    } catch (e) {
      setActionMsg('Could not reveal the file in the file manager.');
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
          ? `Exported ${res.exported}, failed ${res.failed}.`
          : `Exported to ${dir}`,
      );
      setTimeout(() => setActionMsg(null), 3000);
    } catch (e) {
      setActionMsg('Export failed.');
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
              title="Previous (←)"
            >
              ‹
            </button>
            <button
              onClick={onNext}
              disabled={!hasNext}
              className="p-2 rounded-lg hover:bg-surface-800 text-surface-400 hover:text-white disabled:opacity-30 transition-colors"
              title="Next (→)"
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
                    Jumped to {formatDuration(startTimeMs)}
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
                <div className="text-surface-600 text-sm">No preview available</div>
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
            Open
          </button>
          <button
            onClick={handleReveal}
            className="flex items-center justify-center gap-2 bg-surface-800 hover:bg-surface-700 text-white px-3 py-2.5 rounded-lg font-medium transition-colors"
            title="Show in file manager"
          >
            <Folder className="w-4 h-4" />
            Reveal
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
            title="Download (copy to folder)"
          >
            <Download className="w-5 h-5" />
          </button>
          <button
            onClick={handleReindex}
            disabled={reindexBusy}
            className="p-2.5 rounded-lg bg-surface-800 text-surface-400 hover:text-white hover:bg-surface-700 transition-colors disabled:opacity-40"
            title={isVideo ? 'Re-index video (frames, subtitles, metadata)' : 'Regenerate thumbnail and AI tag'}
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
                Location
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
                {copied ? 'Copied' : 'Copy'}
              </button>
            </div>
            <p className="text-sm text-surface-300 break-all">{filePath || 'Unavailable'}</p>
          </div>

          {asset.status === 'offline' && (
            <div className="bg-yellow-500/10 border border-yellow-500/30 text-yellow-400 text-xs p-3 rounded-lg">
              This file is offline. Reconnect the drive containing it, then rescan the source.
            </div>
          )}

          {/* Details grid */}
          <div className="grid grid-cols-2 gap-3">
            <DetailItem
              icon={<FileImage className="w-4 h-4" />}
              label="Format"
              value={asset.extension?.toUpperCase() || 'Unknown'}
            />
            <DetailItem
              icon={<Maximize className="w-4 h-4" />}
              label="Dimensions"
              value={
                asset.width && asset.height
                  ? `${asset.width} × ${asset.height}`
                  : 'Unknown'
              }
            />
            <DetailItem
              icon={<Clock className="w-4 h-4" />}
              label="Size"
              value={formatFileSize(asset.file_size)}
            />
            {isVideo && asset.duration_ms && (
              <DetailItem
                icon={<Play className="w-4 h-4" />}
                label="Duration"
                value={formatDuration(asset.duration_ms)}
              />
            )}
            <DetailItem
              icon={<Calendar className="w-4 h-4" />}
              label="Taken"
              value={formatTimestamp(asset.captured_at || asset.modified_at)}
            />
            <DetailItem
              icon={<Hash className="w-4 h-4" />}
              label="Indexed"
              value={asset.ai_indexed ? 'Yes' : 'Pending'}
              valueClass={asset.ai_indexed ? 'text-green-400' : 'text-yellow-400'}
            />
          </div>

          {/* Movie metadata (title / cast parsed locally) */}
          {isVideo && movieMeta && (movieMeta.title || movieMeta.actors.length > 0) && (
            <div className="bg-surface-800/50 rounded-lg p-3">
              <p className="text-xs text-surface-500 mb-2">Movie</p>
              <p className="text-sm text-surface-200 font-medium">
                {movieMeta.title || asset.filename}
                {movieMeta.year ? ` (${movieMeta.year})` : ''}
              </p>
              {movieMeta.director && (
                <p className="text-xs text-surface-400 mt-1">Director: {movieMeta.director}</p>
              )}
              {movieMeta.actors.length > 0 && (
                <p className="text-xs text-surface-400 mt-1">
                  Cast: {movieMeta.actors.join(', ')}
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
              <p className="text-xs text-surface-500 mb-2">Source</p>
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

          {/* Metadata tags section (placeholder for future implementation) */}
          <div className="bg-surface-800/30 rounded-lg p-3 border border-dashed border-surface-700">
            <p className="text-xs text-surface-500 mb-1">AI Tags</p>
            <div className="flex flex-wrap gap-2 mt-2">
              {asset.ai_indexed ? (
                <>
                  <Tag color="primary">photo</Tag>
                  <Tag color="success">indexed</Tag>
                </>
              ) : (
                <p className="text-xs text-surface-600">
                  Run AI indexing to generate automatic tags
                </p>
              )}
            </div>
          </div>
        </div>
      </div>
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

const Tag: React.FC<{
  children: React.ReactNode;
  color?: 'primary' | 'success' | 'warning';
}> = ({ children, color = 'primary' }) => {
  const colors = {
    primary: 'bg-primary-500/20 text-primary-400 border-primary-500/30',
    success: 'bg-green-500/20 text-green-400 border-green-500/30',
    warning: 'bg-yellow-500/20 text-yellow-400 border-yellow-500/30',
  };
  return (
    <span
      className={
        'text-xs px-2 py-0.5 rounded-full border ' + colors[color]
      }
    >
      {children}
    </span>
  );
};

function formatFileSize(bytes: number | null): string {
  if (!bytes) return 'Unknown';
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

function formatTimestamp(ts: number | null): string {
  if (!ts) return 'Unknown';
  try {
    return new Date(ts * 1000).toLocaleString();
  } catch {
    return 'Unknown';
  }
}

export default AssetDetail;
