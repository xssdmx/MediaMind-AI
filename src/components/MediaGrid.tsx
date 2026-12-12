import React from 'react';
import { MediaAsset } from '../types';
import MediaCard from './MediaCard';
import { useT } from '../i18n';
import { MediaGridSkeleton as _MediaGridSkeleton } from './Skeletons';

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
  const emptyText = emptyMessage ?? t('No media found. Try adding a source from the sidebar.');
  if (loading) {
    return <_MediaGridSkeleton />;
  }

  if (assets.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center py-20 text-center">
        <div className="w-20 h-20 rounded-full bg-surface-800 flex items-center justify-center mb-4">
          <svg
            className="w-10 h-10 text-surface-600"
            fill="none"
            viewBox="0 0 24 24"
            stroke="currentColor"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={1.5}
              d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z"
            />
          </svg>
        </div>
        <p className="text-surface-500 text-sm max-w-md">{emptyText}</p>
      </div>
    );
  }

  return (
    <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3">
      {assets.map((asset, idx) => (
        <div key={asset.id ?? idx} className="fade-in">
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
        className="aspect-square rounded-lg shimmer"
        style={{ animationDelay: `${i * 50}ms` }}
      />
    ))}
  </div>
);

export default MediaGrid;
