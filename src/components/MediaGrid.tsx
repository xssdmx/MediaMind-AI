import React from 'react';
import { MediaAsset } from '../types';
import MediaCard from './MediaCard';
import { useT } from '../i18n';
import { MediaGridSkeleton as _MediaGridSkeleton } from './Skeletons';
import { Images, Plus, SearchX } from 'lucide-react';
import { useUIStore } from '../stores';

interface MediaGridProps {
  assets: MediaAsset[];
  loading?: boolean;
  /** Called when a card is clicked: open the file externally. */
  onAssetClick?: (asset: MediaAsset) => void;
  /** Called by the card's properties button: open the detail panel. */
  onAssetInfo?: (asset: MediaAsset) => void;
  /** Ids currently selected for batch operations. */
  selectedIds?: number[];
  /** Toggle selection; shift enables range selection in the parent. */
  onToggleSelect?: (asset: MediaAsset, shiftKey: boolean) => void;
  /** Add a single asset to a collection from the card hover action. */
  onAssetAddToCollection?: (asset: MediaAsset) => void;
  emptyMessage?: string;
}

const MediaGrid: React.FC<MediaGridProps> = ({
  assets,
  loading = false,
  onAssetClick,
  onAssetInfo,
  selectedIds,
  onToggleSelect,
  onAssetAddToCollection,
  emptyMessage,
}) => {
  const t = useT();
  const toggleAddSource = useUIStore((s) => s.toggleAddSource);
  const emptyText = emptyMessage ?? t('No media found. Try adding a source from the sidebar.');
  if (loading) {
    return <_MediaGridSkeleton />;
  }

  if (assets.length === 0) {
    return (
      <div className="mx-auto flex max-w-xl flex-col items-center justify-center rounded-[24px] border border-dashed border-white/[0.09] bg-white/[0.018] px-6 py-16 text-center">
        <div className="mb-5 flex h-16 w-16 items-center justify-center rounded-2xl border border-primary-500/20 bg-primary-500/10 text-primary-300 shadow-[0_10px_36px_rgba(108,92,231,0.12)]">
          {emptyMessage ? <SearchX className="h-7 w-7" /> : <Images className="h-7 w-7" />}
        </div>
        <p className="max-w-md text-sm leading-6 text-surface-400">{emptyText}</p>
        {!emptyMessage && (
          <button onClick={() => toggleAddSource(true)} className="primary-button mt-5">
            <Plus className="h-4 w-4" />
            {t('nav.addSource')}
          </button>
        )}
      </div>
    );
  }

  return (
    <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 sm:gap-4 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6">
      {assets.map((asset, idx) => (
        <div key={asset.id ?? idx} className="fade-in" style={{ animationDelay: `${Math.min(idx, 12) * 28}ms` }}>
          <MediaCard
            asset={asset}
            onClick={() => onAssetClick?.(asset)}
            onInfo={() => onAssetInfo?.(asset)}
            selected={!!asset.id && !!selectedIds?.includes(asset.id)}
            onToggleSelect={
              onToggleSelect && asset.id
                ? (shiftKey) => onToggleSelect(asset, shiftKey)
                : undefined
            }
            onAddToCollection={
              onAssetAddToCollection ? () => onAssetAddToCollection(asset) : undefined
            }
          />
        </div>
      ))}
    </div>
  );
};

// Skeleton component
export const MediaGridSkeleton: React.FC = () => (
  <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3">
    {Array.from({ length: 18 }).map((_, i) => (
      <div
        key={i}
        className="aspect-square rounded-[18px] shimmer"
        style={{ animationDelay: `${i * 50}ms` }}
      />
    ))}
  </div>
);

export default MediaGrid;
