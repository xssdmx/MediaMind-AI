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
        'media-card relative rounded-[18px] overflow-hidden bg-surface-800 cursor-pointer group outline-none',
        selected && 'ring-2 ring-primary-400 ring-offset-2 ring-offset-surface-950',
      )}
      style={{ aspectRatio: compact ? 'auto' : aspectRatio }}
      role="button"
      tabIndex={0}
      aria-label={asset.filename}
      aria-pressed={onToggleSelect ? selected : undefined}
      onKeyDown={(event) => {
        if (event.target !== event.currentTarget) return;
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          onClick?.();
        }
      }}
    >
      {/* Thumbnail or placeholder */}
      {previewPath ? (
        <img
          src={previewPath}
          alt={asset.filename}
          className="h-full w-full object-cover transition-transform duration-500 ease-out group-hover:scale-[1.045]"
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
          <div className="flex h-12 w-12 items-center justify-center rounded-full border border-white/20 bg-primary-600/75 shadow-glow backdrop-blur-md transition-transform duration-300 group-hover:scale-110">
            <Play className="w-6 h-6 text-white ml-1" />
          </div>
        </div>
      )}

      {/* Duration badge for videos */}
      {isVideo && asset.duration_ms && (
        <div className={clsx('absolute left-2.5 flex items-center gap-1 rounded-full border border-white/10 bg-black/65 px-2 py-1 text-[10px] text-white backdrop-blur-md', compact ? 'bottom-2.5' : 'bottom-[4.25rem]')}>
          <Clock className="h-3 w-3" />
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
        aria-label={t('Properties')}
        className="absolute bottom-2.5 right-2.5 z-10 rounded-full border border-white/10 bg-black/55 p-2 text-white/80 opacity-0 backdrop-blur-md transition-all hover:bg-primary-600 hover:text-white focus-visible:opacity-100 group-hover:opacity-100 group-focus-within:opacity-100"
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
          aria-label={t('Add to collection')}
          className="absolute right-11 top-2.5 rounded-full border border-white/10 bg-black/50 p-2 text-white opacity-0 backdrop-blur-md transition-all hover:bg-primary-600 focus-visible:opacity-100 group-hover:opacity-100 group-focus-within:opacity-100"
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
        title={favorite ? t('Unfavorite') : t('Favorite')}
        aria-label={favorite ? t('Unfavorite') : t('Favorite')}
        className={clsx(
          'absolute right-2.5 top-2.5 rounded-full border border-white/10 bg-black/50 p-2 backdrop-blur-md transition-all hover:bg-primary-600 focus-visible:opacity-100 group-hover:opacity-100 group-focus-within:opacity-100',
          favorite ? 'opacity-100' : 'opacity-0',
        )}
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
            'absolute left-2.5 top-2.5 z-10 flex h-5 w-5 items-center justify-center rounded-md border backdrop-blur-md transition-all focus-visible:opacity-100 group-focus-within:opacity-100',
            selected
              ? 'border-primary-300 bg-primary-600 opacity-100 shadow-glow'
              : 'border-white/40 bg-black/45 opacity-0 group-hover:opacity-100',
          )}
        >
          {selected && <Check className="w-3.5 h-3.5 text-white" />}
        </button>
      )}

      {/* File indicator */}
      <div
        className={clsx(
          'absolute top-2.5 rounded-full border border-white/[0.08] bg-black/45 px-2.5 py-1 text-[9px] font-medium uppercase tracking-[0.1em] text-white/75 backdrop-blur-md',
          onToggleSelect ? 'left-9' : 'left-2.5',
        )}
      >
        {asset.media_type === 'video' ? t('Video') : t('Photo')}
      </div>

      {/* Bottom info bar */}
      {!compact && (
        <div className="absolute bottom-0 left-0 right-0 bg-gradient-to-t from-black/95 via-black/65 to-transparent px-3 pb-3 pr-11 pt-10">
          <p className="truncate text-[11px] font-medium text-white/95">{asset.filename}</p>
          <p className="mt-0.5 text-[10px] text-white/50">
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
  const hue = 248 + (hash * 17) % 42;
  return `linear-gradient(135deg, hsl(${hue}, 38%, 20%), hsl(${(hue + 24) % 360}, 32%, 11%))`;
}

export default MediaCard;
