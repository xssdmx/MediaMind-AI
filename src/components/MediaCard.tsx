import React from 'react';
import { Play, Heart, ExternalLink, Clock, Info, Check, Plus } from 'lucide-react';
import { MediaAsset } from '../types';
import { fileUrl, getAssetPath, thumbUrl } from '../api';
import { useFavoritesStore } from '../stores';
import { useT } from '../i18n';
import clsx from 'clsx';

interface MediaCardProps {
  asset: MediaAsset;
  /** Primary click: open the file with the configured/default program. */
  onClick?: () => void;
  /** Click on the properties button: open the detail panel. */
  onInfo?: () => void;
  /** Whether this card is part of a multi-selection. */
  selected?: boolean;
  /** Toggle selection; receives shift state for range selection. */
  onToggleSelect?: (shiftKey: boolean) => void;
  /** Add this asset to a collection (opens the collection picker). */
  onAddToCollection?: () => void;
  compact?: boolean;
}

const MediaCard: React.FC<MediaCardProps> = ({
  asset,
  onClick,
  onInfo,
  selected = false,
  onToggleSelect,
  onAddToCollection,
  compact = false,
}) => {
  const t = useT();
  const favorite = useFavoritesStore((s) => (asset.id ? s.ids.includes(asset.id) : false));
  const toggleFavorite = useFavoritesStore((s) => s.toggleFavorite);
  const [originalPath, setOriginalPath] = React.useState('');

  const isVideo = asset.media_type === 'video';

  // Fall back to the original image only when no thumbnail is cached yet.
  React.useEffect(() => {
    if (!asset.thumbnail_path && !isVideo && asset.id) {
      getAssetPath(asset.id).then(setOriginalPath).catch(() => {});
    }
  }, [asset.id, asset.thumbnail_path, isVideo]);

  // Prefer the small tier for the grid; if it is missing (e.g. a legacy cache
  // that was not regenerated yet) fall through to medium, then the original.
  const previewSources = [
    thumbUrl(asset, 'small'),
    asset.thumbnail_path ? fileUrl(asset.thumbnail_path) : '',
    originalPath ? fileUrl(originalPath) : '',
  ].filter((s, i, arr) => s && arr.indexOf(s) === i);
  const [sourceIdx, setSourceIdx] = React.useState(0);
  React.useEffect(() => {
    setSourceIdx(0);
  }, [asset.id, asset.thumbnail_path]);
  const previewPath = previewSources[sourceIdx] ?? '';

  const aspectRatio = asset.width && asset.height ? asset.width / asset.height : 16 / 9;

  // Generate gradient placeholder color based on asset ID/hash
  const placeholderColor = getPlaceholderColor(asset);

  return (
    <div
      onClick={onClick}
      className={clsx(
        'media-card relative rounded-lg overflow-hidden bg-surface-800 cursor-pointer group',
        selected && 'ring-2 ring-primary-500',
      )}
      style={{ aspectRatio: compact ? 'auto' : aspectRatio }}
    >
      {/* Thumbnail or placeholder */}
      {previewPath ? (
        <img
          src={previewPath}
          alt={asset.filename}
          className="w-full h-full object-cover"
          loading="lazy"
          decoding="async"
          onError={() => setSourceIdx((i) => i + 1)}
        />
      ) : (
        <div
          className="w-full h-full flex items-center justify-center"
          style={{ background: placeholderColor }}
        >
          {isVideo ? (
            <div className="w-12 h-12 rounded-full bg-black/40 flex items-center justify-center backdrop-blur-sm">
              <Play className="w-6 h-6 text-white ml-1" />
            </div>
          ) : null}
        </div>
      )}

      {/* Video indicator overlay */}
      {isVideo && (
        <div className="absolute inset-0 bg-gradient-to-t from-black/60 via-transparent to-transparent" />
      )}

      {/* Video play button */}
      {isVideo && (
        <div className="absolute inset-0 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity">
          <div className="w-12 h-12 rounded-full bg-white/20 backdrop-blur-sm flex items-center justify-center">
            <Play className="w-6 h-6 text-white ml-1" />
          </div>
        </div>
      )}

      {/* Duration badge for videos */}
      {isVideo && asset.duration_ms && (
        <div className="absolute bottom-2 left-2 bg-black/70 text-white text-xs px-2 py-0.5 rounded backdrop-blur-sm flex items-center gap-1">
          <Clock className="w-3 h-3" />
          {formatDuration(asset.duration_ms)}
        </div>
      )}

      {/* Properties button (bottom-right): opens the detail panel instead of
          launching the file. */}
      <button
        onClick={(e) => {
          e.stopPropagation();
          onInfo?.();
        }}
        title={t('Properties')}
        className="absolute bottom-2 right-2 z-10 p-1.5 rounded-full bg-black/50 backdrop-blur-sm text-white/80 hover:text-white hover:bg-black/70 opacity-0 group-hover:opacity-100 transition-all"
      >
        <Info className="w-4 h-4" />
      </button>

      {/* Add to collection */}
      {onAddToCollection && (
        <button
          onClick={(e) => {
            e.stopPropagation();
            onAddToCollection();
          }}
          title={t('Add to collection')}
          className="absolute top-2 right-10 p-1.5 rounded-full bg-black/40 backdrop-blur-sm opacity-0 group-hover:opacity-100 transition-all hover:bg-black/60 text-white"
        >
          <Plus className="w-4 h-4" />
        </button>
      )}

      {/* Favorite button */}
      <button
        onClick={(e) => {
          e.stopPropagation();
          if (asset.id) toggleFavorite(asset.id).catch(() => {});
        }}
        className="absolute top-2 right-2 p-1.5 rounded-full bg-black/40 backdrop-blur-sm opacity-0 group-hover:opacity-100 transition-all hover:bg-black/60"
      >
        <Heart
          className={clsx(
            'w-4 h-4 transition-colors',
            favorite
              ? 'fill-red-500 text-red-500 opacity-100'
              : 'text-white',
          )}
        />
      </button>

      {/* Multi-select checkbox (Shift+click selects a range). */}
      {onToggleSelect && (
        <button
          onClick={(e) => {
            e.stopPropagation();
            onToggleSelect(e.shiftKey);
          }}
          title={t('Select')}
          className={clsx(
            'absolute top-2 left-2 z-10 w-5 h-5 rounded border flex items-center justify-center transition-all',
            selected
              ? 'bg-primary-600 border-primary-400 opacity-100'
              : 'bg-black/40 border-white/60 opacity-0 group-hover:opacity-100',
          )}
        >
          {selected && <Check className="w-3.5 h-3.5 text-white" />}
        </button>
      )}

      {/* File indicator */}
      <div
        className={clsx(
          'absolute top-2 px-2 py-0.5 rounded bg-black/40 backdrop-blur-sm text-xs text-white/80 uppercase tracking-wide',
          onToggleSelect ? 'left-9' : 'left-2',
        )}
      >
        {asset.media_type === 'video' ? t('Video') : t('Photo')}
      </div>

      {/* Bottom info bar */}
      {!compact && (
        <div className="absolute bottom-0 left-0 right-0 p-2 bg-gradient-to-t from-black/80 to-transparent">
          <p className="text-xs text-white/90 truncate">{asset.filename}</p>
          <p className="text-xs text-white/60">
            {asset.captured_at
              ? formatDate(asset.captured_at)
              : asset.modified_at
                ? formatDate(asset.modified_at)
                : t('Unknown date')}
          </p>
        </div>
      )}

      {/* Offline indicator */}
      {asset.status === 'offline' && (
        <div className="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 bg-black/70 text-white text-xs px-3 py-1.5 rounded-lg backdrop-blur-sm flex items-center gap-1.5">
          <ExternalLink className="w-3.5 h-3.5" />
          {t('Offline')}
        </div>
      )}
    </div>
  );
};

function formatDuration(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const secs = seconds % 60;

  if (hours > 0) {
    return `${hours}:${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  }
  return `${minutes}:${String(secs).padStart(2, '0')}`;
}

function formatDate(timestamp: number): string {
  try {
    const date = new Date(timestamp * 1000);
    return date.toLocaleDateString(undefined, {
      month: 'short',
      day: 'numeric',
      year: 'numeric',
    });
  } catch {
    return '';
  }
}

function getPlaceholderColor(asset: MediaAsset): string {
  const hash = asset.id ?? asset.filename.length * 13;
  const hue = (hash * 37) % 360;
  return `linear-gradient(135deg, hsl(${hue}, 40%, 20%), hsl(${(hue + 60) % 360}, 40%, 15%))`;
}

export default MediaCard;
