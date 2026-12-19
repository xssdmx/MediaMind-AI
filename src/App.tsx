import React from 'react';
import { useEffect, useState, useCallback, useRef } from 'react';
import Sidebar from './components/Sidebar';
import SearchBar from './components/SearchBar';
import MediaGrid from './components/MediaGrid';
import MediaCard from './components/MediaCard';
import AssetDetail from './components/AssetDetail';
import AddSourceModal from './components/AddSourceModal';
import IndexingStatus from './components/IndexingStatus';
import CollectionPicker from './components/CollectionPicker';
import SmartCollectionForm from './components/SmartCollectionForm';
import LogTerminal from './components/LogTerminal';
import { useT } from './i18n';
import { useSourcesStore, useAssetsStore, useUIStore, useSearchStore, useFavoritesStore, useSettingsStore } from './stores';
import {
  listSources,
  getAssets,
  getStats,
  getTimeline,
  getAsset,
  getAssetPath,
  getAssetsByIds,
  getFavorites,
  getAssetCount,
  getAssetFolders,
  listCollections,
  createCollection,
  getCollection,
  getCollectionItems,
  addToCollection,
  removeFromCollection,
  renameCollection,
  deleteCollection,
  getDuplicates,
  checkFfmpeg,
  installFfmpeg,
  getModelInfo,
  importModelFile,
  importTokenizerFile,
  getModelCatalog,
  downloadModel,
  removeModel,
  verifyModel,
  reloadManifest,
  search,
  fileUrl,
  thumbUrl,
  openPathWith,
  revealInFileManager,
  pickFile,
  setTaskTypePaused,
  removeSource,
  scanSource,
  startIndexing,
  stopIndexing,
  cancelIndexing,
  getTaskCenter,
  retryFailedTasks,
  dismissFailedTask,
  retryFailedTask,
  listRecentTasks,
  listFailedTasks,
  pickDirectory,
  exportAssets,
  getVideoSettings,
  setVideoSettings,
  getStoragePaths,
  cleanupOrphans,
  startFaceAnalysis,
  getFaceStats,
  listPeople,
  getPerson,
  getPersonAssets,
  reclusterFaces,
  renamePerson,
  movePerson,
  listSmartCollections,
  getSmartCollection,
  listSmartCollectionAssets,
  refreshSmartCollection,
  deleteSmartCollection,
  getFaceSettings,
  saveFaceSettings,
  getAutoTagSettings,
  saveAutoTagSettings,
  startAutoTagging,
  getPerformanceSettings,
  setPerformanceMode,
  AssetSortBy,
} from './api';
import { MediaAsset, TaskCenter, TaskRow, FailedTask, VideoIndexSettings, StoragePaths, CleanupReport, FaceStats, PersonSummary, PersonDetail, SmartCollection, SmartCollectionWithCount, FaceAnalysisSettings, AutoTagSettings, AutoTagCandidate, PerformanceInfo, PerformanceMode } from './types';
import { BrowserRouter, Routes, Route, useNavigate, useParams, Link, useLocation } from 'react-router-dom';
import { listen } from '@tauri-apps/api/event';
import { Plus, Sparkles, ShieldCheck } from 'lucide-react';
import clsx from 'clsx';
import packageJson from '../package.json';

// Layout component shared across pages
const AppLayout: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const { setSources } = useSourcesStore();
  const { setStats, showAddSource, showAssetDetail, selectedAssetId, selectedFrameTimestampMs, openAssetDetail, toggleSidebar } = useUIStore();
  const setFavoriteIds = useFavoritesStore((s) => s.setIds);
  const assetsList = useAssetsStore((s) => s.assets);
  const searchResults = useSearchStore((s) => s.results);
  const [selectedAssetInfo, setSelectedAssetInfo] = useState<{ asset: MediaAsset } | null>(null);
  const navigate = useNavigate();
  const location = useLocation();
  const mainRef = useRef<HTMLElement>(null);

  useEffect(() => {
    mainRef.current?.scrollTo({ top: 0, behavior: 'smooth' });
  }, [location.pathname]);

  useEffect(() => {
    const handleShortcut = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey)) return;
      if (event.key.toLowerCase() === 'k') {
        event.preventDefault();
        navigate('/search');
        window.setTimeout(() => window.dispatchEvent(new Event('mediamind-focus-search')), 0);
      } else if (event.key.toLowerCase() === 'b') {
        event.preventDefault();
        toggleSidebar();
      }
    };
    window.addEventListener('keydown', handleShortcut);
    return () => window.removeEventListener('keydown', handleShortcut);
  }, [navigate, toggleSidebar]);

  // Load initial data
  useEffect(() => {
    const loadData = async () => {
      try {
        const [sourcesData, statsData, favIds] = await Promise.all([
          listSources(),
          getStats(),
          getFavorites(),
        ]);
        setSources(sourcesData);
        setStats(statsData);
        setFavoriteIds(favIds);
      } catch (err) {
        console.error('Failed to load initial data:', err);
      }
    };
    loadData();
  }, [setSources, setStats, setFavoriteIds]);

  // Refresh the source list / counts when a background scan finishes. The
  // asset grid is refreshed by AllMediaPage with its *current* filter, so we
  // must not overwrite it with an unfiltered page here (that made a rescan
  // look like it cleared the active source filter).
  useEffect(() => {
    const refreshCounts = async () => {
      try {
        const [sourcesData, statsData] = await Promise.all([listSources(), getStats()]);
        setSources(sourcesData);
        setStats(statsData);
      } catch (err) {
        console.error('Failed to refresh after scan:', err);
      }
    };
    const unlisten = listen('scan-completed', refreshCounts);
    // Counts also move while a long scan flushes rows in batches.
    let lastRefresh = 0;
    const unlistenProgress = listen('scan-progress', () => {
      const now = Date.now();
      if (now - lastRefresh < 3000) return;
      lastRefresh = now;
      refreshCounts();
    });
    return () => {
      unlisten.then((f) => f());
      unlistenProgress.then((f) => f());
    };
  }, [setSources, setStats]);

  // Load asset detail when selected
  useEffect(() => {
    if (showAssetDetail && selectedAssetId) {
      const asset = useAssetsStore.getState().assets.find((a) => a.id === selectedAssetId);
      if (asset) {
        setSelectedAssetInfo({ asset });
      } else {
        // Fetch from API
        getAssetsByIds([selectedAssetId]).then((assets) => {
          if (assets[0]) setSelectedAssetInfo({ asset: assets[0] });
        });
      }
    }
  }, [showAssetDetail, selectedAssetId]);

  return (
    <div className="app-shell">
      <Sidebar />
      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <IndexingStatus />
        <main ref={mainRef} className="app-main flex-1 overflow-auto">{children}</main>
      </div>
      {showAssetDetail && selectedAssetInfo && (() => {
        const navIds = (
          searchResults.length > 0
            ? searchResults.map((r) => r.asset?.id)
            : assetsList.map((a) => a.id)
        ).filter((x): x is number => typeof x === 'number');
        const idx = selectedAssetId != null ? navIds.indexOf(selectedAssetId) : -1;
        return (
          <AssetDetail
            asset={selectedAssetInfo.asset}
            startTimeMs={selectedFrameTimestampMs}
            hasPrev={idx > 0}
            hasNext={idx >= 0 && idx < navIds.length - 1}
            onPrev={() => idx > 0 && openAssetDetail(navIds[idx - 1])}
            onNext={() => idx >= 0 && idx < navIds.length - 1 && openAssetDetail(navIds[idx + 1])}
          />
        );
      })()}
      {showAddSource && <AddSourceModal />}
    </div>
  );
};

// All Media page (home)
const PAGE_SIZE = 100;

const AllMediaPage: React.FC = () => {
  const { assets, setAssets, appendAssets, loading, setLoading, filter, setFilter } = useAssetsStore();
  const { openAssetDetail } = useUIStore();
  const toggleAddSource = useUIStore((s) => s.toggleAddSource);
  const t = useT();
  const sources = useSourcesStore((s) => s.sources);
  const { query, results } = useSearchStore();
  const setFavorites = useFavoritesStore((s) => s.setFavorites);
  const [total, setTotal] = useState(0);
  const [hasMore, setHasMore] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [folders, setFolders] = useState<{ path: string; count: number }[]>([]);
  const [selectedIds, setSelectedIds] = useState<number[]>([]);
  const [batchBusy, setBatchBusy] = useState(false);
  const [batchMsg, setBatchMsg] = useState('');
  // Asset ids waiting for a collection choice; null means the picker is closed.
  const [collectionTargets, setCollectionTargets] = useState<number[] | null>(null);
  const lastSelectIdx = useRef<number | null>(null);
  const isSearching = query.trim().length > 0;
  const displayedAssets: MediaAsset[] = isSearching
    ? results.map((r) => r.asset!).filter(Boolean)
    : assets;

  const fetchFirstPage = useCallback(async () => {
    const mediaType = filter.mediaType ?? undefined;
    const sourceId = filter.sourceId ?? undefined;
    const folder = filter.folder ?? undefined;
    const hasFace = filter.hasFace ? true : undefined;
    const [data, count] = await Promise.all([
      getAssets({
        sourceId,
        mediaType,
        folder,
        hasFace,
        sortBy: filter.sortBy as AssetSortBy,
        sortOrder: filter.sortOrder,
        limit: PAGE_SIZE,
        offset: 0,
      }),
      getAssetCount(sourceId, mediaType, folder, hasFace),
    ]);
    setAssets(data);
    setTotal(count);
    setHasMore(data.length < count);
  }, [
    filter.mediaType,
    filter.sourceId,
    filter.folder,
    filter.hasFace,
    filter.sortBy,
    filter.sortOrder,
    setAssets,
  ]);

  const loadFirstPage = useCallback(async () => {
    setLoading(true);
    try {
      await fetchFirstPage();
    } finally {
      setLoading(false);
    }
  }, [fetchFirstPage, setLoading]);

  useEffect(() => {
    loadFirstPage();
  }, [loadFirstPage]);

  // A rescan adds/removes assets; reload the first page *with the current
  // filter* so the visible grid actually reflects the scan result.
  useEffect(() => {
    const unlisten = listen('scan-completed', () => {
      loadFirstPage();
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [loadFirstPage]);

  // Long scans (multi-GB videos, slow drives) flush rows in batches, so refresh
  // quietly as they land instead of leaving the grid empty until the very end.
  useEffect(() => {
    let lastRefresh = 0;
    const unlisten = listen('scan-progress', async () => {
      const now = Date.now();
      if (now - lastRefresh < 3000) return;
      lastRefresh = now;
      try {
        await fetchFirstPage();
      } catch {
        // Transient read errors during a scan are not fatal for the grid.
      }
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [fetchFirstPage]);

  // Refresh the folder list whenever the source scope changes.
  useEffect(() => {
    getAssetFolders(filter.sourceId ?? undefined)
      .then(setFolders)
      .catch(() => setFolders([]));
  }, [filter.sourceId]);

  const loadMore = async () => {
    if (loadingMore || !hasMore) return;
    setLoadingMore(true);
    try {
      const mediaType = filter.mediaType ?? undefined;
      const sourceId = filter.sourceId ?? undefined;
      const folder = filter.folder ?? undefined;
      const data = await getAssets({
        sourceId,
        mediaType,
        folder,
        hasFace: filter.hasFace ? true : undefined,
        sortBy: filter.sortBy as any,
        sortOrder: filter.sortOrder,
        limit: PAGE_SIZE,
        offset: assets.length,
      });
      appendAssets(data);
      setHasMore(assets.length + data.length < total);
    } finally {
      setLoadingMore(false);
    }
  };

  const filterTabs: { label: string; value: string | null }[] = [
    { label: t('All'), value: null },
    { label: t('Photos'), value: 'photo' },
    { label: t('Videos'), value: 'video' },
  ];

  const sortOptions: { label: string; value: string }[] = [
    { label: t('Date taken'), value: 'captured' },
    { label: t('Date modified'), value: 'modified' },
    { label: t('Date added'), value: 'imported' },
    { label: t('File name'), value: 'name' },
    { label: t('File size'), value: 'size' },
    { label: t('Folder'), value: 'folder' },
  ];

  // When sorting by folder, group the loaded page under folder headers.
  const groupedByFolder: { folder: string; items: MediaAsset[] }[] = (() => {
    if (isSearching || filter.sortBy !== 'folder') return [];
    const map = new Map<string, MediaAsset[]>();
    for (const a of displayedAssets) {
      const parent =
        a.relative_path.replace(/\\/g, '/').split('/').slice(0, -1).join('/') || '.';
      if (!map.has(parent)) map.set(parent, []);
      map.get(parent)!.push(a);
    }
    return Array.from(map.entries()).map(([folder, items]) => ({ folder, items }));
  })();

  // Clear selection whenever the visible result set changes.
  useEffect(() => {
    setSelectedIds([]);
    setBatchMsg('');
    lastSelectIdx.current = null;
  }, [filter.mediaType, filter.sourceId, filter.folder, filter.hasFace, filter.sortBy, filter.sortOrder]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setSelectedIds([]);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const visibleIds = displayedAssets.map((a) => a.id).filter((id): id is number => !!id);

  const toggleSelect = (asset: MediaAsset, shiftKey: boolean) => {
    const id = asset.id;
    if (!id) return;
    const idx = visibleIds.indexOf(id);
    if (shiftKey && lastSelectIdx.current != null && idx >= 0) {
      const start = Math.min(lastSelectIdx.current, idx);
      const end = Math.max(lastSelectIdx.current, idx);
      setSelectedIds(Array.from(new Set([...selectedIds, ...visibleIds.slice(start, end + 1)])));
      return;
    }
    lastSelectIdx.current = idx;
    setSelectedIds(
      selectedIds.includes(id) ? selectedIds.filter((x) => x !== id) : [...selectedIds, id],
    );
  };

  const handleBatchFavorite = async (favorite: boolean) => {
    setBatchBusy(true);
    setBatchMsg('');
    try {
      await setFavorites(selectedIds, favorite);
      setBatchMsg(favorite ? t('Added to favorites') : t('Removed from favorites'));
    } catch {
      setBatchMsg(t('Failed to update favorites'));
    } finally {
      setBatchBusy(false);
    }
  };

  const handleBatchExport = async () => {
    const dir = await pickDirectory();
    if (!dir) return;
    setBatchBusy(true);
    setBatchMsg('');
    try {
      const r = await exportAssets(selectedIds, dir);
      setBatchMsg(
        t('Exported {n}', { n: r.exported }) +
          (r.failed ? ' · ' + t('{n} failed', { n: r.failed }) : ''),
      );
    } catch {
      setBatchMsg(t('Export failed'));
    } finally {
      setBatchBusy(false);
    }
  };

  const allLoadedSelected =
    visibleIds.length > 0 && visibleIds.every((id) => selectedIds.includes(id));

  // First-run onboarding when the library has no sources yet.
  if (!isSearching && sources.length === 0 && !loading) {
    return (
      <div className="page-shell">
        <div className="relative mx-auto max-w-4xl overflow-hidden rounded-[28px] border border-white/[0.075] bg-surface-900/65 px-6 py-16 text-center shadow-panel sm:py-20">
          <div className="pointer-events-none absolute -top-32 left-1/2 h-72 w-72 -translate-x-1/2 rounded-full bg-primary-600/20 blur-[90px]" />
          <div className="pointer-events-none absolute inset-0 opacity-[0.055]" style={{ backgroundImage: 'radial-gradient(rgba(255,255,255,.8) 1px, transparent 1px)', backgroundSize: '22px 22px' }} />
          <div className="relative">
            <div className="mx-auto mb-6 flex h-16 w-16 items-center justify-center rounded-[20px] border border-primary-400/20 bg-primary-500/15 shadow-glow">
              <Sparkles className="h-7 w-7 text-primary-300" />
            </div>
            <p className="mb-4 inline-flex items-center gap-2 rounded-full border border-emerald-400/15 bg-emerald-400/[0.06] px-3 py-1 text-[11px] text-emerald-300">
              <ShieldCheck className="h-3.5 w-3.5" />
              {t('nav.localFirst')}
            </p>
            <h1 className="mx-auto mb-4 max-w-xl text-4xl font-semibold leading-[1.08] tracking-[-0.045em] text-white sm:text-[42px]">
              {t('Your photos and videos, searchable.')}
            </h1>
            <p className="mx-auto mb-2 max-w-lg text-sm leading-6 text-surface-400">
              {t('MediaMind AI indexes your media entirely on this machine — nothing is uploaded.')}
            </p>
            <p className="mx-auto mb-8 max-w-lg text-xs leading-5 text-surface-600">
              {t('Supports JPG, PNG, HEIC, WebP, BMP, TIFF, AVIF and MP4, MOV, AVI, MKV, WEBM.')}
            </p>
            <button onClick={() => toggleAddSource(true)} className="primary-button px-6 py-3">
              <Plus className="h-4 w-4" />
              {t('+ Add your first folder').replace(/^\+\s*/, '')}
            </button>
            <p className="mt-6 text-xs text-surface-600">
              {t('Try searching for “sunset at the beach” or “photos from 2023”.')}
            </p>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="page-shell">
      <div className="mb-6 flex flex-col gap-5 xl:flex-row xl:items-center xl:justify-between">
        <div className="shrink-0">
          <p className="eyebrow">{t('Media library')}</p>
          <h1 className="page-title">{t('All Media')}</h1>
          <p className="text-surface-500 text-sm">
            {isSearching
              ? t('{n} search results', { n: displayedAssets.length })
              : t('{shown} of {total} items', { shown: assets.length, total })}
          </p>
          {filter.sourceId && (
            <div className="mt-2 inline-flex items-center gap-2 bg-primary-600/15 text-primary-300 text-xs px-2.5 py-1 rounded-full">
              <span>
                {t('Source: {name}', {
                  name:
                    sources.find((s) => s.source.id === filter.sourceId)?.source.display_name ||
                    sources.find((s) => s.source.id === filter.sourceId)?.source.root_path ||
                    filter.sourceId,
                })}
              </span>
              <button
                onClick={() => {
                  setFilter({ sourceId: null });
                  useSourcesStore.getState().setSelected(null);
                }}
                className="hover:text-white"
                title={t('Clear source filter')}
              >
                ✕
              </button>
            </div>
          )}
        </div>
        <div className="flex flex-1 items-center justify-end gap-3 xl:max-w-2xl">
          <SearchBar />
          <button onClick={() => toggleAddSource(true)} className="primary-button shrink-0" title={t('nav.addSource')}>
            <Plus className="h-4 w-4" />
            <span className="hidden sm:inline">{t('nav.addSource')}</span>
          </button>
        </div>
      </div>

      {!isSearching && (
        <div className="glass-panel mb-6 flex flex-wrap items-center gap-2 rounded-2xl p-2">
          {filterTabs.map((tab) => (
            <button
              key={tab.label}
              onClick={() => setFilter({ mediaType: tab.value })}
              className={
                'rounded-xl px-3.5 py-2 text-xs font-medium transition-all ' +
                (filter.mediaType === tab.value
                  ? 'bg-primary-600 text-white'
                  : 'text-surface-400 hover:bg-white/[0.05] hover:text-white')
              }
            >
              {tab.label}
            </button>
          ))}

          <button
            onClick={() => setFilter({ hasFace: !filter.hasFace })}
            className={
              'rounded-xl px-3.5 py-2 text-xs font-medium transition-all ' +
              (filter.hasFace
                ? 'bg-primary-600 text-white'
                : 'text-surface-400 hover:bg-white/[0.05] hover:text-white')
            }
            title={t('Only show assets with detected faces')}
          >
            {t('Has faces')}
          </button>

          <div className="flex-1" />

          {/* Folder filter */}
          <select
            value={filter.folder ?? ''}
            onChange={(e) => setFilter({ folder: e.target.value || null })}
            className="max-w-[220px] rounded-xl border border-white/[0.07] bg-surface-800/80 px-3 py-2 text-xs text-surface-300 outline-none transition-all focus:border-primary-500"
            title={t('Filter by folder')}
          >
            <option value="">{t('All folders')}</option>
            {folders.map((f) => (
              <option key={f.path || '__root__'} value={f.path}>
                {f.path || t('(root)')} ({f.count})
              </option>
            ))}
          </select>

          {/* Sort */}
          <select
            value={filter.sortBy}
            onChange={(e) => setFilter({ sortBy: e.target.value })}
            className="rounded-xl border border-white/[0.07] bg-surface-800/80 px-3 py-2 text-xs text-surface-300 outline-none transition-all focus:border-primary-500"
            title={t('Sort by')}
          >
            {sortOptions.map((o) => (
              <option key={o.value} value={o.value}>
                {o.label}
              </option>
            ))}
          </select>

          <button
            onClick={() =>
              setFilter({ sortOrder: filter.sortOrder === 'asc' ? 'desc' : 'asc' })
            }
            className="rounded-xl border border-white/[0.07] bg-surface-800/80 px-3 py-2 text-xs text-surface-300 transition-colors hover:bg-surface-700"
            title={filter.sortOrder === 'asc' ? t('Ascending') : t('Descending')}
          >
            {filter.sortOrder === 'asc' ? t('↑ Asc') : t('↓ Desc')}
          </button>
        </div>
      )}

      {filter.folder && !isSearching && (
        <div className="mb-3">
          <span className="inline-flex items-center gap-2 bg-surface-800 text-surface-300 text-xs px-2.5 py-1 rounded-full">
            {t('Folder: {name}', { name: filter.folder })}
            <button
              onClick={() => setFilter({ folder: null })}
              className="hover:text-white"
              title={t('Clear folder filter')}
            >
              ✕
            </button>
          </span>
        </div>
      )}

      {!isSearching && filter.sortBy === 'folder' && groupedByFolder.length > 0 ? (
        <div className="space-y-6">
          {groupedByFolder.map((group) => (
            <div key={group.folder}>
              <h3 className="text-sm font-medium text-surface-400 mb-2">
                {group.folder} <span className="text-surface-600">({group.items.length})</span>
              </h3>
              <MediaGrid
                assets={group.items}
                onAssetClick={handleAssetActivate}
                onAssetInfo={(a) => a.id && openAssetDetail(a.id)}
                selectedIds={selectedIds}
                onToggleSelect={toggleSelect}
                onAssetAddToCollection={(a) => a.id && setCollectionTargets([a.id])}
              />
            </div>
          ))}
        </div>
      ) : (
        <MediaGrid
          assets={displayedAssets}
          loading={loading}
          onAssetClick={handleAssetActivate}
          onAssetInfo={(a) => {
            if (!a.id) return;
            const hit = results.find((r) => r.asset?.id === a.id);
            openAssetDetail(a.id, hit?.frame_timestamp_ms ?? null);
          }}
          selectedIds={selectedIds}
          onToggleSelect={toggleSelect}
          onAssetAddToCollection={(a) => a.id && setCollectionTargets([a.id])}
          emptyMessage={isSearching ? t('No media matches your search.') : undefined}
        />
      )}

      {selectedIds.length > 0 && (
        <div className="glass-panel fixed bottom-6 left-1/2 z-40 flex max-w-[calc(100vw-2rem)] -translate-x-1/2 flex-wrap items-center gap-2 rounded-2xl px-4 py-3 shadow-panel modal-enter">
          <span className="text-sm text-white font-medium mr-1">
            {t('{n} selected', { n: selectedIds.length })}
          </span>
          <button
            onClick={() => setSelectedIds(allLoadedSelected ? [] : visibleIds)}
            className="text-xs px-2.5 py-1.5 rounded-lg bg-surface-700 hover:bg-surface-600 text-surface-200"
          >
            {allLoadedSelected ? t('Deselect all') : t('Select all loaded')}
          </button>
          <button
            disabled={batchBusy}
            onClick={() => handleBatchFavorite(true)}
            className="text-xs px-2.5 py-1.5 rounded-lg bg-surface-700 hover:bg-surface-600 disabled:opacity-50 text-surface-200"
          >
            {t('Favorite')}
          </button>
          <button
            disabled={batchBusy}
            onClick={() => handleBatchFavorite(false)}
            className="text-xs px-2.5 py-1.5 rounded-lg bg-surface-700 hover:bg-surface-600 disabled:opacity-50 text-surface-200"
          >
            {t('Unfavorite')}
          </button>
          <button
            disabled={batchBusy}
            onClick={() => setCollectionTargets(selectedIds)}
            className="text-xs px-2.5 py-1.5 rounded-lg bg-surface-700 hover:bg-surface-600 disabled:opacity-50 text-surface-200"
          >
            {t('Add to collection')}
          </button>
          <button
            disabled={batchBusy}
            onClick={handleBatchExport}
            className="text-xs px-2.5 py-1.5 rounded-lg bg-primary-600 hover:bg-primary-500 disabled:opacity-50 text-white"
          >
            {batchBusy ? t('Working...') : t('Export')}
          </button>
          <button
            onClick={() => {
              setSelectedIds([]);
              setBatchMsg('');
            }}
            className="text-xs px-2.5 py-1.5 rounded-lg text-surface-400 hover:text-white"
          >
            {t('Clear')}
          </button>
          {batchMsg && <span className="text-xs text-surface-400 ml-1">{batchMsg}</span>}
        </div>
      )}

      {!isSearching && hasMore && displayedAssets.length > 0 && (
        <div className="flex justify-center mt-6">
          <button
            onClick={loadMore}
            disabled={loadingMore}
            className="secondary-button px-6"
          >
            {loadingMore ? t('Loading...') : t('Load more')}
          </button>
        </div>
      )}

      {collectionTargets && (
        <CollectionPicker
          assetIds={collectionTargets}
          onClose={() => setCollectionTargets(null)}
          onAdded={(name, count) => {
            setBatchMsg(t('Added {n} item(s) to “{name}”', { n: count, name }));
          }}
        />
      )}
    </div>
  );
};

// Search page
const SearchPage: React.FC = () => {
  const t = useT();
  const navigate = useNavigate();
  const {
    query,
    results,
    loading,
    usedSemantic,
    setLoading,
    setResults,
    setUsedSemantic,
    setAppliedFilters,
  } = useSearchStore();
  const { openAssetDetail } = useUIStore();
  const setFilter = useAssetsStore((s) => s.setFilter);
  const stats = useUIStore((s) => s.stats);

  const handleSearch = async (text: string) => {
    if (!text.trim()) {
      setResults([]);
      setUsedSemantic(true);
      return;
    }
    setLoading(true);
    try {
      const response = await search({
        text,
        limit: 50,
        source_id: useSourcesStore.getState().selectedSourceId ?? undefined,
        min_score: useSearchStore.getState().minScore,
        media_type:
          useSearchStore.getState().mediaFilter === 'all'
            ? undefined
            : useSearchStore.getState().mediaFilter,
        // Suggestion chips are explicit submissions, so they belong in history.
        record_history: true,
      });
      setResults(response.results.filter((r) => r.asset));
      setUsedSemantic(response.used_semantic);
      setAppliedFilters(response.applied_filters ?? []);
    } finally {
      setLoading(false);
    }
  };

  // Quick browse: jump to the library with a type filter pre-applied.
  const browseAll = (mediaType: string | null) => {
    setFilter({ mediaType, folder: null });
    useSearchStore.getState().clearResults();
    navigate('/');
  };

  return (
    <div className="page-shell">
      <div className="relative mx-auto max-w-4xl">
        <div className="pointer-events-none absolute -top-24 left-1/2 h-64 w-96 -translate-x-1/2 rounded-full bg-primary-600/10 blur-[100px]" />
        <div className="relative mb-9 pt-5 text-center">
          <p className="mb-3 inline-flex items-center gap-2 text-[10px] font-semibold uppercase tracking-[0.18em] text-primary-300">
            <Sparkles className="h-3.5 w-3.5" />
            {t('nav.localFirst')}
          </p>
          <h1 className="mb-3 text-4xl font-semibold tracking-[-0.045em] text-white">{t('AI Search')}</h1>
          <p className="mx-auto max-w-2xl text-sm leading-6 text-surface-500">{t('search.heroHint')}</p>
        </div>
        <div className="relative mx-auto mb-8 max-w-3xl">
          <SearchBar variant="hero" />
        </div>

        {/* Quick browse categories — shown when no search is active. */}
        {!query && (
          <div className="mb-8">
            <p className="text-surface-500 text-xs text-center mb-3">{t('Or browse your library')}</p>
            <div className="flex flex-wrap justify-center gap-3">
              <button
                onClick={() => browseAll(null)}
                className="group flex min-w-[150px] flex-1 items-center justify-between gap-3 rounded-2xl border border-white/[0.07] bg-surface-800/65 px-5 py-4 transition-all hover:-translate-y-0.5 hover:border-primary-500/30 hover:bg-primary-500/[0.07]"
              >
                <span className="text-sm text-surface-200">{t('All media')}</span>
                {stats && <span className="text-xs text-surface-500">{stats.asset_count}</span>}
              </button>
              <button
                onClick={() => browseAll('photo')}
                className="group flex min-w-[150px] flex-1 items-center justify-between gap-3 rounded-2xl border border-white/[0.07] bg-surface-800/65 px-5 py-4 transition-all hover:-translate-y-0.5 hover:border-primary-500/30 hover:bg-primary-500/[0.07]"
              >
                <span className="text-sm text-surface-200">{t('Photos')}</span>
                {stats && <span className="text-xs text-surface-500">{stats.photo_count}</span>}
              </button>
              <button
                onClick={() => browseAll('video')}
                className="group flex min-w-[150px] flex-1 items-center justify-between gap-3 rounded-2xl border border-white/[0.07] bg-surface-800/65 px-5 py-4 transition-all hover:-translate-y-0.5 hover:border-primary-500/30 hover:bg-primary-500/[0.07]"
              >
                <span className="text-sm text-surface-200">{t('Videos')}</span>
                {stats && <span className="text-xs text-surface-500">{stats.video_count}</span>}
              </button>
            </div>

            {/* Suggested searches */}
            <div className="mt-6">
              <p className="text-surface-500 text-xs text-center mb-3">{t('Try searching for')}</p>
              <div className="flex flex-wrap justify-center gap-2">
                {[
                  t('search.suggest1'),
                  t('search.suggest2'),
                  t('search.suggest3'),
                  t('search.suggest4'),
                  t('search.suggest5'),
                  t('search.suggest6'),
                ].map((suggestion) => (
                  <button
                    key={suggestion}
                    onClick={() => {
                      useSearchStore.getState().setQuery(suggestion);
                      handleSearch(suggestion);
                    }}
                    className="px-3 py-1.5 bg-surface-800/60 hover:bg-surface-700 text-surface-300 text-xs rounded-full border border-surface-700 transition-colors"
                  >
                    {suggestion}
                  </button>
                ))}
              </div>
            </div>
          </div>
        )}

        {query && (
          <div className="mb-4">
            <p className="text-surface-400 text-sm">
              {loading
                ? t('Searching...')
                : t(results.length === 1 ? '{n} result for "{q}"' : '{n} results for "{q}"', {
                    n: results.length,
                    q: query,
                  })}
            </p>
            {!loading && !usedSemantic && results.length > 0 && (
              <p className="mt-2 text-xs text-yellow-400/90 bg-yellow-500/10 border border-yellow-500/20 rounded-lg px-3 py-2">
                {t('search.keywordOnly')}
              </p>
            )}
            {!loading && query && results.length === 0 && (
              <p className="mt-2 text-sm text-surface-400">{t('search.noMatches')}</p>
            )}
          </div>
        )}

        {query && (
          <MediaGrid
            assets={results.map((r) => r.asset!).filter(Boolean)}
            loading={loading}
            onAssetClick={handleAssetActivate}
            onAssetInfo={(a) => {
              if (!a.id) return;
              const hit = results.find((r) => r.asset?.id === a.id);
              openAssetDetail(a.id, hit?.frame_timestamp_ms ?? null);
            }}
            emptyMessage={t(
              "Try searching for something like 'sunset at the beach' or 'photos from 2023'",
            )}
          />
        )}
        {/* We expose handleSearch via window event since no state-based search routing is needed */}
        <SearchHandler onSearch={handleSearch} />
      </div>
    </div>
  );
};

// Helper component to connect SearchBar to page search
const SearchHandler: React.FC<{ onSearch: (text: string) => Promise<void> }> = ({ onSearch }) => {
  useEffect(() => {
    const handler = (e: Event) => {
      const ce = e as CustomEvent<string>;
      if (ce.detail) onSearch(ce.detail);
    };
    window.addEventListener('mediamind-search', handler);
    return () => window.removeEventListener('mediamind-search', handler);
  }, [onSearch]);
  return null;
};

// Timeline page
const TIMELINE_PAGE = 10; // days per page

const TimelinePage: React.FC = () => {
  const t = useT();
  const [timeline, setTimeline] = useState<any[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [hasMore, setHasMore] = useState(false);
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const { openAssetDetail } = useUIStore();
  // Offset is in *days*, not assets — the backend paginates by date group.
  const offsetRef = useRef(0);

  useEffect(() => {
    (async () => {
      setLoading(true);
      try {
        const groups = await getTimeline(undefined, TIMELINE_PAGE, 0);
        setTimeline(groups);
        offsetRef.current = groups.length;
        setHasMore(groups.length >= TIMELINE_PAGE);
      } finally {
        setLoading(false);
      }
    })();
  }, []);

  const loadMore = async () => {
    if (loadingMore || !hasMore) return;
    setLoadingMore(true);
    try {
      const groups = await getTimeline(undefined, TIMELINE_PAGE, offsetRef.current);
      offsetRef.current += groups.length;
      // Each page contains complete date groups — just append them.
      setTimeline((prev) => [...prev, ...groups]);
      setHasMore(groups.length >= TIMELINE_PAGE);
    } catch (err) {
      console.error('Failed to load more timeline items:', err);
    } finally {
      setLoadingMore(false);
    }
  };

  return (
    <div className="page-shell">
      <h1 className="page-title mb-6">{t('Timeline')}</h1>
      {loading ? (
        <div className="text-surface-500 text-sm">{t('Loading timeline...')}</div>
      ) : (
        <div className="space-y-8">
          {timeline.map((group) => (
            <div key={group.date}>
              <div className="flex items-center gap-3 mb-4 pb-2 border-b border-surface-800">
                <h2 className="text-lg font-semibold text-white">{group.date}</h2>
                <span className="text-xs text-surface-500">{t('{n} items', { n: group.count })}</span>
              </div>
              <div className="grid grid-cols-2 sm:grid-cols-4 md:grid-cols-6 lg:grid-cols-8 gap-2">
                {(expanded[group.date] ? group.asset_ids : group.asset_ids.slice(0, 12)).map(
                  (id: number) => (
                    <TimelineThumb
                      key={id}
                      assetId={id}
                      onClick={() => openAssetDetail(id)}
                    />
                  ),
                )}
                {!expanded[group.date] && group.asset_ids.length > 12 && (
                  <button
                    onClick={() => setExpanded((e) => ({ ...e, [group.date]: true }))}
                    className="aspect-square rounded-lg bg-surface-800 hover:bg-surface-700 flex items-center justify-center text-surface-400 hover:text-white text-sm transition-colors"
                  >
                    {t('+{n} more', { n: group.asset_ids.length - 12 })}
                  </button>
                )}
              </div>
            </div>
          ))}
          {hasMore && (
            <div className="flex justify-center pt-2">
              <button
                onClick={loadMore}
                disabled={loadingMore}
                className="secondary-button px-6"
              >
                {loadingMore ? t('Loading...') : t('Load more')}
              </button>
            </div>
          )}
        </div>
      )}
    </div>
  );
};

const TimelineThumb: React.FC<{ assetId: number; onClick: () => void }> = ({ assetId, onClick }) => {
  const [asset, setAsset] = useState<MediaAsset | null>(null);
  const [originalPath, setOriginalPath] = useState('');
  const [fallback, setFallback] = useState(false);
  useEffect(() => {
    getAsset(assetId).then(setAsset).catch(() => {});
  }, [assetId]);
  useEffect(() => {
    if (asset && !asset.thumbnail_path && asset.media_type === 'photo') {
      getAssetPath(assetId).then(setOriginalPath).catch(() => {});
    }
  }, [asset, assetId]);

  if (!asset) {
    return <div className="aspect-square rounded-lg shimmer" />;
  }

  // Small tier for the dense timeline; fall back to the stored medium tier.
  const previewUrl = fallback
    ? asset.thumbnail_path
      ? fileUrl(asset.thumbnail_path)
      : originalPath
        ? fileUrl(originalPath)
        : ''
    : thumbUrl(asset, 'small') ||
      (originalPath ? fileUrl(originalPath) : '');

  return (
    <div onClick={onClick} className="aspect-square rounded-lg overflow-hidden bg-surface-800 cursor-pointer hover:ring-2 hover:ring-primary-500 transition-all">
      {previewUrl ? (
        <img
          src={previewUrl}
          alt=""
          loading="lazy"
          decoding="async"
          className="w-full h-full object-cover"
          onError={() => setFallback(true)}
        />
      ) : null}
    </div>
  );
};

// Favorites page
const FavoritesPage: React.FC = () => {
  const t = useT();
  const [assets, setAssets] = useState<MediaAsset[]>([]);
  const [loading, setLoading] = useState(true);
  const { openAssetDetail } = useUIStore();
  const favoriteIds = useFavoritesStore((s) => s.ids);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      setLoading(true);
      try {
        // Read the global favorite ids so adding/removing a favorite anywhere
        // in the app immediately reflects here.
        const favAssets = favoriteIds.length > 0 ? await getAssetsByIds(favoriteIds) : [];
        if (!cancelled) setAssets(favAssets);
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [favoriteIds]);

  return (
    <div className="page-shell">
      <h1 className="page-title mb-6">{t('Favorites')}</h1>
      <MediaGrid
        assets={assets}
        loading={loading}
        onAssetClick={handleAssetActivate}
        onAssetInfo={(a) => a.id && openAssetDetail(a.id)}
        emptyMessage={t('No favorites yet. Click the heart icon on any item to add it here.')}
      />
    </div>
  );
};

// Collections page
const CollectionsPage: React.FC = () => {
  const t = useT();
  const [collections, setCollections] = useState<any[]>([]);
  const [smartCollections, setSmartCollections] = useState<SmartCollectionWithCount[]>([]);
  const [showCreate, setShowCreate] = useState(false);
  const [newName, setNewName] = useState('');
  const [showSmartForm, setShowSmartForm] = useState(false);
  const [editingSmart, setEditingSmart] = useState<SmartCollection | null>(null);
  const navigate = useNavigate();

  const refresh = async () => {
    const [list, smart] = await Promise.all([listCollections(), listSmartCollections()]);
    setCollections(list);
    setSmartCollections(smart);
  };

  useEffect(() => {
    refresh();
  }, []);

  const handleCreate = async () => {
    if (!newName.trim()) return;
    await createCollection(newName.trim());
    await refresh();
    setNewName('');
    setShowCreate(false);
  };

  const closeSmartForm = () => {
    setShowSmartForm(false);
    setEditingSmart(null);
  };

  const handleDeleteSmart = async (collection: SmartCollection) => {
    if (
      !window.confirm(
        t('Delete smart collection "{name}"? The media files are not deleted.', {
          name: collection.name,
        }),
      )
    )
      return;
    await deleteSmartCollection(collection.id);
    await refresh();
  };

  return (
    <div className="page-shell">
      <div className="flex flex-wrap items-center justify-between gap-3 mb-6">
        <h1 className="page-title">{t('Collections')}</h1>
        <div className="flex gap-2">
          <button
            onClick={() => setShowCreate(true)}
            className="bg-surface-800 hover:bg-surface-700 text-surface-200 px-4 py-2 rounded-lg font-medium transition-colors"
          >
            {t('+ New Collection')}
          </button>
          <button
            onClick={() => {
              setEditingSmart(null);
              setShowSmartForm(true);
            }}
            className="bg-primary-600 hover:bg-primary-500 text-white px-4 py-2 rounded-lg font-medium transition-colors"
          >
            {t('+ New Smart Collection')}
          </button>
        </div>
      </div>

      {showCreate && (
        <div className="bg-surface-800 border border-surface-700 rounded-lg p-4 mb-6 flex gap-3">
          <input
            type="text"
            value={newName}
            onChange={(e) => setNewName(e.target.value)}
            placeholder={t('Collection name')}
            className="flex-1 bg-surface-900 border border-surface-700 rounded-lg px-4 py-2 text-white outline-none"
            autoFocus
            onKeyDown={(e) => e.key === 'Enter' && handleCreate()}
          />
          <button
            onClick={handleCreate}
            className="bg-primary-600 hover:bg-primary-500 text-white px-4 py-2 rounded-lg"
          >
            {t('Create')}
          </button>
          <button
            onClick={() => setShowCreate(false)}
            className="text-surface-400 hover:text-white px-4 py-2"
          >
            {t('Cancel')}
          </button>
        </div>
      )}

      {(showSmartForm || editingSmart) && (
        <SmartCollectionForm
          key={editingSmart?.id ?? 'new'}
          initial={editingSmart}
          onSaved={() => {
            closeSmartForm();
            refresh();
          }}
          onCancel={closeSmartForm}
        />
      )}

      <div className="mb-3">
        <h2 className="text-lg font-semibold text-white">{t('Smart collections')}</h2>
        <p className="text-xs text-surface-500">
          {t('Saved rules that keep themselves up to date. Original files are never moved.')}
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4 mb-8">
        {smartCollections.map(({ collection, item_count }) => (
          <div
            key={collection.id}
            onClick={() => navigate(`/collections/smart/${collection.id}`)}
            className="group bg-surface-800 rounded-xl p-5 border border-surface-700 hover:border-primary-500 transition-colors cursor-pointer"
          >
            <div className="flex items-start justify-between gap-2">
              <h3 className="text-white font-semibold text-lg mb-1 truncate">{collection.name}</h3>
              <div className="flex items-center gap-1 shrink-0">
                <span
                  className={
                    collection.auto_update
                      ? 'text-[11px] px-2 py-0.5 rounded-full bg-primary-600/20 text-primary-300'
                      : 'text-[11px] px-2 py-0.5 rounded-full bg-surface-700 text-surface-300'
                  }
                >
                  {collection.auto_update ? t('Auto') : t('Snapshot')}
                </span>
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    setEditingSmart(collection);
                    setShowSmartForm(false);
                  }}
                  title={t('Edit rules')}
                  className="p-1 text-surface-500 hover:text-white"
                >
                  <svg className="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                    <path
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      strokeWidth={1.8}
                      d="M16.862 4.487l1.687-1.688a1.875 1.875 0 112.652 2.652L6.832 19.82a4.5 4.5 0 01-1.897 1.13l-2.685.8.8-2.685a4.5 4.5 0 011.13-1.897L16.862 4.487z"
                    />
                  </svg>
                </button>
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    handleDeleteSmart(collection);
                  }}
                  title={t('Delete')}
                  className="p-1 text-surface-500 hover:text-red-400"
                >
                  <svg className="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                    <path
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      strokeWidth={1.8}
                      d="M6 7h12M10 11v6M14 11v6M9 7V5a1 1 0 011-1h4a1 1 0 011 1v2m-9 0l1 13h10l1-13"
                    />
                  </svg>
                </button>
              </div>
            </div>
            <p className="text-surface-500 text-sm">{t('{n} items', { n: item_count })}</p>
            <p className="text-xs text-surface-600 mt-3">
              {t('Created {date}', {
                date: new Date(collection.created_at * 1000).toLocaleDateString(),
              })}
            </p>
          </div>
        ))}
        {smartCollections.length === 0 && (
          <div className="col-span-full text-center py-8 text-surface-500 text-sm">
            {t('No smart collections yet. Create one from a rule such as "travel photos 2020-2026".')}
          </div>
        )}
      </div>

      <div className="mb-3">
        <h2 className="text-lg font-semibold text-white">{t('Manual collections')}</h2>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {collections.map((c) => (
          <div
            key={c.collection.id}
            onClick={() => navigate(`/collections/${c.collection.id}`)}
            className="bg-surface-800 rounded-xl p-5 border border-surface-700 hover:border-primary-500 transition-colors cursor-pointer"
          >
            <h3 className="text-white font-semibold text-lg mb-1">{c.collection.name}</h3>
            <p className="text-surface-500 text-sm">{t('{n} items', { n: c.item_count })}</p>
            <p className="text-xs text-surface-600 mt-3">
              {t('Created {date}', {
                date: new Date(c.collection.created_at * 1000).toLocaleDateString(),
              })}
            </p>
          </div>
        ))}
        {collections.length === 0 && (
          <div className="col-span-full text-center py-8 text-surface-500 text-sm">
            {t('No collections yet. Create one to organize your media.')}
          </div>
        )}
      </div>
    </div>
  );
};

// Smart collection detail page (read-only view of the matched assets)
const SMART_PAGE_SIZE = 200;

const SmartCollectionDetailPage: React.FC = () => {
  const t = useT();
  const { smartCollectionId } = useParams<{ smartCollectionId: string }>();
  const navigate = useNavigate();
  const { openAssetDetail } = useUIStore();
  const [collection, setCollection] = useState<SmartCollectionWithCount | null>(null);
  const [assets, setAssets] = useState<MediaAsset[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [editing, setEditing] = useState(false);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    if (!smartCollectionId) return;
    setLoading(true);
    try {
      const [detail, page] = await Promise.all([
        getSmartCollection(smartCollectionId),
        listSmartCollectionAssets(smartCollectionId, SMART_PAGE_SIZE, 0),
      ]);
      setCollection(detail);
      setAssets(page.assets);
      setTotal(page.total);
    } finally {
      setLoading(false);
    }
  }, [smartCollectionId]);

  useEffect(() => {
    load();
  }, [load]);

  const loadMore = async () => {
    if (!smartCollectionId || loadingMore) return;
    setLoadingMore(true);
    try {
      const page = await listSmartCollectionAssets(smartCollectionId, SMART_PAGE_SIZE, assets.length);
      setAssets((prev) => [...prev, ...page.assets]);
      setTotal(page.total);
    } finally {
      setLoadingMore(false);
    }
  };

  const handleRefresh = async () => {
    if (!smartCollectionId) return;
    setBusy(true);
    try {
      await refreshSmartCollection(smartCollectionId);
      await load();
    } finally {
      setBusy(false);
    }
  };

  const handleDelete = async () => {
    if (!smartCollectionId || !collection) return;
    if (
      !window.confirm(
        t('Delete smart collection "{name}"? The media files are not deleted.', {
          name: collection.collection.name,
        }),
      )
    )
      return;
    await deleteSmartCollection(smartCollectionId);
    navigate('/collections');
  };

  const rules = collection?.collection.rules;
  const dateLabel = (timestamp: number | null) =>
    timestamp ? new Date(timestamp * 1000).toLocaleDateString() : '';

  return (
    <div className="page-shell">
      <div className="flex flex-wrap items-center gap-3 mb-2">
        <Link to="/collections" className="text-sm text-surface-400 hover:text-white">
          ← {t('Collections')}
        </Link>
        <h1 className="page-title ml-2">
          {collection?.collection.name ?? t('Smart collection')}
        </h1>
        {collection && (
          <span className="text-surface-500 text-sm">{t('{n} items', { n: total })}</span>
        )}
        <div className="flex-1" />
        <button
          onClick={() => setEditing(true)}
          className="px-3 py-1.5 rounded-lg text-sm bg-surface-800 text-surface-300 hover:text-white"
        >
          {t('Edit rules')}
        </button>
        {collection && !collection.collection.auto_update && (
          <button
            onClick={handleRefresh}
            disabled={busy}
            className="px-3 py-1.5 rounded-lg text-sm bg-surface-800 text-surface-300 hover:text-white disabled:text-surface-500"
          >
            {t('Refresh')}
          </button>
        )}
        <button
          onClick={handleDelete}
          className="px-3 py-1.5 rounded-lg text-sm bg-surface-800 text-red-400 hover:text-red-300"
        >
          {t('Delete')}
        </button>
      </div>

      <p className="text-xs text-surface-500 mb-3">
        {t('This is a view, not a copy: source files are never moved or duplicated.')}
      </p>

      {rules && (
        <div className="flex flex-wrap gap-2 mb-5">
          <span
            className={
              collection?.collection.auto_update
                ? 'text-[11px] px-2 py-0.5 rounded-full bg-primary-600/20 text-primary-300'
                : 'text-[11px] px-2 py-0.5 rounded-full bg-surface-700 text-surface-300'
            }
          >
            {collection?.collection.auto_update ? t('Auto update') : t('Snapshot')}
          </span>
          {rules.media_types.map((mediaType) => (
            <span
              key={mediaType}
              className="text-[11px] px-2 py-0.5 rounded-full bg-surface-800 border border-surface-700 text-surface-300"
            >
              {t(mediaType === 'photo' ? 'Photo' : mediaType === 'video' ? 'Video' : 'Audio')}
            </span>
          ))}
          {rules.tags.map((tag) => (
            <span
              key={tag}
              className="text-[11px] px-2 py-0.5 rounded-full bg-surface-800 border border-surface-700 text-surface-300"
            >
              #{tag}
            </span>
          ))}
          {(rules.date_from || rules.date_to) && (
            <span className="text-[11px] px-2 py-0.5 rounded-full bg-surface-800 border border-surface-700 text-surface-300">
              {dateLabel(rules.date_from) || t('Any')} → {dateLabel(rules.date_to) || t('Any')}
            </span>
          )}
          {rules.folder && (
            <span className="text-[11px] px-2 py-0.5 rounded-full bg-surface-800 border border-surface-700 text-surface-300">
              {t('Folder')}: {rules.folder}
            </span>
          )}
          {rules.person_ids.length > 0 && (
            <span className="text-[11px] px-2 py-0.5 rounded-full bg-surface-800 border border-surface-700 text-surface-300">
              {t('{n} people selected', { n: rules.person_ids.length })}
            </span>
          )}
          {rules.has_subtitles && (
            <span className="text-[11px] px-2 py-0.5 rounded-full bg-surface-800 border border-surface-700 text-surface-300">
              {t('With subtitles')}
            </span>
          )}
        </div>
      )}

      {editing && collection && (
        <SmartCollectionForm
          key={collection.collection.id}
          initial={collection.collection}
          onSaved={() => {
            setEditing(false);
            load();
          }}
          onCancel={() => setEditing(false)}
        />
      )}

      <MediaGrid
        assets={assets}
        loading={loading}
        onAssetClick={handleAssetActivate}
        onAssetInfo={(a) => a.id && openAssetDetail(a.id)}
        emptyMessage={t('No assets match these rules yet.')}
      />

      {assets.length < total && (
        <div className="mt-6 text-center">
          <button
            onClick={loadMore}
            disabled={loadingMore}
            className="text-primary-400 hover:text-primary-300 text-sm disabled:text-surface-500"
          >
            {loadingMore ? t('Loading...') : t('Load more')}
          </button>
        </div>
      )}
    </div>
  );
};

// Collection detail page
const CollectionDetailPage: React.FC = () => {
  const t = useT();
  const { collectionId } = useParams<{ collectionId: string }>();
  const navigate = useNavigate();
  const { openAssetDetail } = useUIStore();
  const [name, setName] = useState('');
  const [assets, setAssets] = useState<MediaAsset[]>([]);
  const [loading, setLoading] = useState(true);
  const [renaming, setRenaming] = useState(false);
  const [newName, setNewName] = useState('');
  // Asset picker state
  const [showPicker, setShowPicker] = useState(false);
  const [pickerAssets, setPickerAssets] = useState<MediaAsset[]>([]);
  const [pickerSearch, setPickerSearch] = useState('');
  const [pickerLoading, setPickerLoading] = useState(false);
  const [pickerOffset, setPickerOffset] = useState(0);
  const [pickerHasMore, setPickerHasMore] = useState(true);
  const [pickerMediaType, setPickerMediaType] = useState<string | null>(null);
  const [pickerSourceId, setPickerSourceId] = useState<string | null>(null);
  const sources = useSourcesStore((s) => s.sources);
  const PICKER_PAGE = 60;

  const load = useCallback(async () => {
    if (!collectionId) return;
    setLoading(true);
    try {
      const [col, ids] = await Promise.all([
        getCollection(collectionId),
        getCollectionItems(collectionId),
      ]);
      setName(col?.name ?? t('Collection'));
      setNewName(col?.name ?? '');
      setAssets(ids.length > 0 ? await getAssetsByIds(ids) : []);
    } finally {
      setLoading(false);
    }
  }, [collectionId]);

  useEffect(() => {
    load();
  }, [load]);

  const handleRename = async () => {
    if (!collectionId || !newName.trim()) return;
    await renameCollection(collectionId, newName.trim());
    setName(newName.trim());
    setRenaming(false);
  };

  const handleRemove = async (assetId: number) => {
    if (!collectionId) return;
    await removeFromCollection(collectionId, assetId);
    setAssets((prev) => prev.filter((a) => a.id !== assetId));
  };

  const handleDelete = async () => {
    if (!collectionId) return;
    if (!window.confirm(t('Delete collection "{name}"? The media files are not deleted.', { name })))
      return;
    await deleteCollection(collectionId);
    navigate('/collections');
  };

  // Load a page of assets for the picker using the active type/source filters.
  const loadPickerPage = async (
    offset: number,
    append: boolean,
    mediaType: string | null = pickerMediaType,
    sourceId: string | null = pickerSourceId,
  ) => {
    setPickerLoading(true);
    try {
      const data = await getAssets({
        sourceId: sourceId ?? undefined,
        mediaType: mediaType ?? undefined,
        sortBy: 'imported' as AssetSortBy,
        sortOrder: 'desc',
        limit: PICKER_PAGE,
        offset,
      });
      setPickerAssets((prev) => (append ? [...prev, ...data] : data));
      setPickerOffset(offset + data.length);
      setPickerHasMore(data.length >= PICKER_PAGE);
    } finally {
      setPickerLoading(false);
    }
  };

  const openPicker = () => {
    setShowPicker(true);
    setPickerSearch('');
    setPickerMediaType(null);
    setPickerSourceId(null);
    setPickerOffset(0);
    loadPickerPage(0, false, null, null);
  };

  const changePickerMediaType = (mediaType: string | null) => {
    setPickerMediaType(mediaType);
    setPickerOffset(0);
    loadPickerPage(0, false, mediaType, pickerSourceId);
  };

  const changePickerSource = (sourceId: string | null) => {
    setPickerSourceId(sourceId);
    setPickerOffset(0);
    loadPickerPage(0, false, pickerMediaType, sourceId);
  };

  // Client-side filename filter for the picker.
  const filteredPickerAssets = pickerSearch
    ? pickerAssets.filter((a) => a.filename.toLowerCase().includes(pickerSearch.toLowerCase()))
    : pickerAssets;

  const handleAddAsset = async (asset: MediaAsset) => {
    if (!collectionId || !asset.id) return;
    await addToCollection(collectionId, asset.id);
    setAssets((prev) => [...prev, asset]);
  };

  const existingIds = new Set(assets.map((a) => a.id));

  return (
    <div className="page-shell">
      <button
        onClick={() => navigate('/collections')}
        className="text-surface-400 hover:text-white text-sm mb-4"
      >
        {t('← Collections')}
      </button>
      <div className="flex items-center justify-between mb-6">
        {renaming ? (
          <div className="flex items-center gap-2">
            <input
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              className="bg-surface-800 border border-surface-700 rounded-lg px-3 py-1.5 text-white outline-none"
              autoFocus
              onKeyDown={(e) => e.key === 'Enter' && handleRename()}
            />
            <button onClick={handleRename} className="text-primary-400 hover:text-primary-300 text-sm">
              {t('Save')}
            </button>
            <button onClick={() => setRenaming(false)} className="text-surface-500 text-sm">
              {t('Cancel')}
            </button>
          </div>
        ) : (
          <div className="flex items-center gap-3">
            <h1 className="page-title">{name}</h1>
            <button
              onClick={() => setRenaming(true)}
              className="text-surface-500 hover:text-white text-sm"
            >
              {t('Rename')}
            </button>
          </div>
        )}
        <div className="flex items-center gap-3">
          <button
            onClick={openPicker}
            className="bg-primary-600 hover:bg-primary-500 text-white px-4 py-2 rounded-lg text-sm font-medium transition-colors"
          >
            {t('+ Add assets')}
          </button>
          <button
            onClick={handleDelete}
            className="text-red-400 hover:text-red-300 text-sm"
          >
            {t('Delete collection')}
          </button>
        </div>
      </div>

      {assets.length === 0 && !loading ? (
        <div className="text-center py-16 text-surface-500">
          {t('This collection is empty. Click "+ Add assets" to add media.')}
        </div>
      ) : (
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3">
          {assets.map((asset) => (
            <div key={asset.id} className="relative group">
              <MediaCard
                asset={asset}
                onClick={() => handleAssetActivate(asset)}
                onInfo={() => asset.id && openAssetDetail(asset.id)}
              />
              <button
                onClick={() => asset.id && handleRemove(asset.id)}
                className="absolute top-1 right-1 bg-black/70 text-white text-xs px-2 py-1 rounded opacity-0 group-hover:opacity-100 transition-opacity"
              >
                {t('Remove')}
              </button>
            </div>
          ))}
        </div>
      )}
      {loading && <div className="text-surface-500 text-sm">{t('Loading...')}</div>}

      {/* Asset picker modal */}
      {showPicker && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-6 backdrop-blur-md">
          <div className="modal-enter flex max-h-[80vh] w-full max-w-4xl flex-col overflow-hidden rounded-[24px] border border-white/[0.08] bg-surface-900 shadow-panel">
            <div className="flex items-center justify-between p-4 border-b border-surface-700">
              <h2 className="text-lg font-semibold text-white">{t('Add assets to collection')}</h2>
              <button
                onClick={() => setShowPicker(false)}
                className="text-surface-400 hover:text-white text-xl leading-none"
              >
                ×
              </button>
            </div>
            <div className="p-4 border-b border-surface-700 space-y-2">
              <input
                type="text"
                value={pickerSearch}
                onChange={(e) => setPickerSearch(e.target.value)}
                placeholder={t('Filter by filename…')}
                className="w-full bg-surface-800 border border-surface-700 rounded-lg px-4 py-2 text-white outline-none"
                autoFocus
              />
              <div className="flex flex-wrap items-center gap-2">
                <div className="flex gap-1">
                  {[
                    { label: t('All'), value: null },
                    { label: t('Photos'), value: 'photo' },
                    { label: t('Videos'), value: 'video' },
                  ].map((opt) => (
                    <button
                      key={opt.label}
                      onClick={() => changePickerMediaType(opt.value)}
                      className={clsx(
                        'text-xs px-2.5 py-1 rounded-md transition-colors',
                        pickerMediaType === opt.value
                          ? 'bg-primary-600 text-white'
                          : 'bg-surface-800 text-surface-300 hover:bg-surface-700',
                      )}
                    >
                      {opt.label}
                    </button>
                  ))}
                </div>
                <select
                  value={pickerSourceId ?? ''}
                  onChange={(e) => changePickerSource(e.target.value || null)}
                  className="text-xs bg-surface-800 border border-surface-700 rounded-md px-2 py-1 text-surface-200 outline-none"
                >
                  <option value="">{t('All sources')}</option>
                  {sources.map((s) => (
                    <option key={s.source.id} value={s.source.id}>
                      {s.source.display_name || s.source.root_path}
                    </option>
                  ))}
                </select>
                <span className="text-xs text-surface-500 ml-auto">
                  {t('{n} loaded', { n: filteredPickerAssets.length })}
                </span>
              </div>
            </div>
            <div className="flex-1 overflow-auto p-4">
              <div className="grid grid-cols-3 sm:grid-cols-4 md:grid-cols-5 lg:grid-cols-6 gap-3">
                {filteredPickerAssets.map((asset) => {
                  const inCollection = existingIds.has(asset.id);
                  return (
                    <div key={asset.id} className="relative group">
                      <div className="aspect-square bg-surface-800 rounded-lg overflow-hidden">
                        {asset.thumbnail_path ? (
                          <img
                            src={fileUrl(asset.thumbnail_path)}
                            alt={asset.filename}
                            className="w-full h-full object-cover"
                            loading="lazy"
                          />
                        ) : (
                          <div className="w-full h-full flex items-center justify-center text-surface-600 text-xs">
                            {t('No preview')}
                          </div>
                        )}
                      </div>
                      <p className="text-xs text-surface-400 truncate mt-1">{asset.filename}</p>
                      <button
                        onClick={() => !inCollection && handleAddAsset(asset)}
                        disabled={inCollection}
                        className={`mt-1 w-full text-xs py-1 rounded ${
                          inCollection
                            ? 'bg-surface-700 text-surface-500 cursor-default'
                            : 'bg-primary-600 hover:bg-primary-500 text-white'
                        }`}
                      >
                        {inCollection ? t('Added') : t('Add')}
                      </button>
                    </div>
                  );
                })}
              </div>
              {filteredPickerAssets.length === 0 && !pickerLoading && (
                <div className="text-center py-8 text-surface-500">{t('No assets found')}</div>
              )}
              {pickerHasMore && !pickerSearch && (
                <div className="text-center mt-4">
                  <button
                    onClick={() => loadPickerPage(pickerOffset, true)}
                    disabled={pickerLoading}
                    className="text-primary-400 hover:text-primary-300 text-sm disabled:text-surface-500"
                  >
                    {pickerLoading ? t('Loading...') : t('Load more')}
                  </button>
                </div>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};

// Duplicates page
const DuplicatesPage: React.FC = () => {
  const t = useT();
  const [groups, setGroups] = useState<MediaAsset[][]>([]);
  const [loading, setLoading] = useState(true);
  const { openAssetDetail } = useUIStore();

  useEffect(() => {
    getDuplicates()
      .then(setGroups)
      .finally(() => setLoading(false));
  }, []);

  return (
    <div className="page-shell">
      <h1 className="page-title mb-6">{t('Duplicates')}</h1>
      {loading ? (
        <div className="text-surface-500 text-sm">{t('Scanning for duplicates...')}</div>
      ) : groups.length === 0 ? (
        <div className="text-center py-16 text-surface-500">
          {t('No exact duplicates found. Great!')}
        </div>
      ) : (
        <div className="space-y-8">
          <p className="text-surface-400 text-sm">
            {t(
              groups.length === 1
                ? 'Found {n} group of duplicate files. Original files are never automatically deleted.'
                : 'Found {n} groups of duplicate files. Original files are never automatically deleted.',
              { n: groups.length },
            )}
          </p>
          {groups.map((group, idx) => (
            <div key={idx}>
              <h3 className="text-sm text-surface-500 mb-3">
                {t('Group {n} ({m} copies)', { n: idx + 1, m: group.length })}
              </h3>
              <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-3">
                {group.map((asset, i) => (
                  <div
                    key={asset.id}
                    className="bg-surface-800 rounded-lg overflow-hidden border border-surface-700"
                  >
                    <div className="relative">
                      <button
                        onClick={() => asset.id && openAssetDetail(asset.id)}
                        className="block w-full aspect-square bg-surface-900 overflow-hidden"
                      >
                        {asset.thumbnail_path ? (
                          <img
                            src={fileUrl(asset.thumbnail_path)}
                            alt={asset.filename}
                            className="w-full h-full object-cover"
                            loading="lazy"
                          />
                        ) : (
                          <div className="w-full h-full flex items-center justify-center text-surface-600 text-xs">
                            {t('No preview')}
                          </div>
                        )}
                      </button>
                      {i === 0 && (
                        <span className="absolute top-2 left-2 bg-green-500/80 text-white text-xs px-2 py-0.5 rounded">
                          {t('Suggested keep')}
                        </span>
                      )}
                    </div>
                    <div className="p-3 space-y-1 text-xs">
                      <p className="text-surface-200 truncate">{asset.filename}</p>
                      <p className="text-surface-500 break-all">{asset.relative_path}</p>
                      <p className="text-surface-500">
                        {formatBytes(asset.file_size)} ·{' '}
                        {formatShortDate(asset.captured_at || asset.modified_at)}
                      </p>
                      <button
                        onClick={() =>
                          asset.id &&
                          getAssetPath(asset.id)
                            .then((p) => revealInFileManager(p))
                            .catch(() => {})
                        }
                        className="text-primary-400 hover:text-primary-300"
                      >
                        {t('Reveal in folder')}
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};

// Sources management page
const SourcesPage: React.FC = () => {
  const t = useT();
  const { sources, setSources } = useSourcesStore();
  const { setStats } = useUIStore();
  const [busy, setBusy] = useState<string | null>(null);

  const refresh = async () => {
    const [s, st] = await Promise.all([listSources(), getStats()]);
    setSources(s);
    setStats(st);
  };

  useEffect(() => {
    refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const handleScan = async (id: string) => {
    setBusy(id);
    try {
      await scanSource(id);
    } finally {
      setBusy(null);
    }
  };

  const handleRemove = async (id: string, name: string) => {
    if (!window.confirm(t('Remove source "{name}"? Files on disk are not deleted.', { name })))
      return;
    setBusy(id);
    try {
      await removeSource(id);
      await refresh();
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="page-shell">
      <div className="flex items-center justify-between mb-6">
        <div>
          <h1 className="page-title">{t('Sources')}</h1>
          <p className="text-surface-500 text-sm">{t('Folders indexed by MediaMind AI')}</p>
        </div>
        <button
          onClick={() => useUIStore.getState().toggleAddSource(true)}
          className="bg-primary-600 hover:bg-primary-500 text-white px-4 py-2 rounded-lg font-medium transition-colors"
        >
          {t('+ Add Source')}
        </button>
      </div>

      {sources.length === 0 ? (
        <div className="text-center py-16 text-surface-500">{t('No sources added yet.')}</div>
      ) : (
        <div className="overflow-x-auto rounded-xl border border-surface-700">
          <table className="w-full text-sm">
            <thead className="bg-surface-800 text-surface-400">
              <tr>
                <th className="text-left px-4 py-3">{t('Name')}</th>
                <th className="text-left px-4 py-3">{t('Path')}</th>
                <th className="text-center px-4 py-3">{t('Status')}</th>
                <th className="text-right px-4 py-3">{t('Assets')}</th>
                <th className="text-right px-4 py-3">{t('Indexed')}</th>
                <th className="text-left px-4 py-3">{t('Last scan')}</th>
                <th className="text-right px-4 py-3">{t('Actions')}</th>
              </tr>
            </thead>
            <tbody>
              {sources.map((s) => (
                <tr key={s.source.id} className="border-t border-surface-800">
                  <td className="px-4 py-3 text-surface-200">
                    {s.source.display_name || s.source.root_path.split(/[\\/]/).pop()}
                  </td>
                  <td className="px-4 py-3 text-surface-500 break-all text-xs max-w-xs">
                    {s.source.root_path}
                  </td>
                  <td className="px-4 py-3 text-center">
                    <span
                      className={
                        'inline-flex items-center gap-1.5 ' +
                        (s.source.status === 'online' ? 'text-green-400' : 'text-surface-500')
                      }
                    >
                      <span
                        className={
                          'w-2 h-2 rounded-full ' +
                          (s.source.status === 'online' ? 'bg-green-500' : 'bg-surface-600')
                        }
                      />
                      {s.source.status === 'online' ? t('Online') : t('Offline')}
                    </span>
                  </td>
                  <td className="px-4 py-3 text-right text-surface-200">
                    {s.asset_count.toLocaleString()}
                  </td>
                  <td className="px-4 py-3 text-right text-surface-400">
                    {s.indexed_count.toLocaleString()}
                  </td>
                  <td className="px-4 py-3 text-surface-500 text-xs">
                    {s.source.last_scan_at
                      ? new Date(s.source.last_scan_at * 1000).toLocaleString()
                      : t('Never')}
                  </td>
                  <td className="px-4 py-3 text-right whitespace-nowrap">
                    <button
                      onClick={() => handleScan(s.source.id)}
                      disabled={busy === s.source.id}
                      className="text-primary-400 hover:text-primary-300 disabled:opacity-50 text-sm mr-4"
                    >
                      {busy === s.source.id ? t('Scanning...') : t('Scan')}
                    </button>
                    <button
                      onClick={() =>
                        handleRemove(
                          s.source.id,
                          s.source.display_name || s.source.root_path,
                        )
                      }
                      disabled={busy === s.source.id}
                      className="text-red-400 hover:text-red-300 disabled:opacity-50 text-sm"
                    >
                      {t('Remove')}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
};

// Task center page
const STAGE_LABELS: Record<string, string> = {
  thumbnail: 'Thumbnails',
  embedding: 'AI image index',
  frame_extraction: 'Video keyframes',
  face_detect: 'Face detection',
  face_cluster: 'Face clustering',
};

/** Tauri rejects async commands with a serialized error object
 *  (`{ type, message }`), so `String(e)` renders "[object Object]". */
function errText(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e instanceof Error) return e.message;
  if (e && typeof e === 'object') {
    const message = (e as { message?: unknown }).message;
    if (typeof message === 'string' && message) return message;
    try {
      return JSON.stringify(e);
    } catch {
      /* fall through */
    }
  }
  return String(e);
}

const TaskCenterPage: React.FC = () => {
  const t = useT();
  const [data, setData] = useState<TaskCenter | null>(null);
  const [recent, setRecent] = useState<TaskRow[]>([]);
  const [failed, setFailed] = useState<FailedTask[]>([]);
  const [busy, setBusy] = useState(false);
  const [ffmpegOk, setFfmpegOk] = useState<boolean | null>(null);
  const [modelReady, setModelReady] = useState<boolean | null>(null);
  const [note, setNote] = useState('');

  const load = async () => {
    try {
      const [tc, rows, fails] = await Promise.all([
        getTaskCenter(),
        listRecentTasks(30),
        listFailedTasks(100),
      ]);
      setData(tc);
      setRecent(rows);
      setFailed(fails);
    } catch {
      /* ignore transient errors */
    }
  };

  useEffect(() => {
    load();
    checkFfmpeg().then(setFfmpegOk).catch(() => {});
    getModelInfo()
      .then((m) => setModelReady(m.models_available))
      .catch(() => {});
    const timer = setInterval(load, 1500);
    return () => clearInterval(timer);
  }, []);

  const run = async (fn: () => Promise<unknown>) => {
    setBusy(true);
    try {
      await fn();
      await load();
    } finally {
      setBusy(false);
    }
  };

  const totals = (data?.stages ?? []).reduce(
    (acc, s) => ({
      pending: acc.pending + s.pending,
      running: acc.running + s.running,
      completed: acc.completed + s.completed,
      failed: acc.failed + s.failed,
      total: acc.total + s.total,
    }),
    { pending: 0, running: 0, completed: 0, failed: 0, total: 0 },
  );

  const current = data?.current ?? null;
  const queueDrained =
    totals.total > 0 && totals.pending === 0 && totals.running === 0;

  return (
    <div className="page-shell">
      <div className="flex items-center justify-between mb-6">
        <div>
          <h1 className="page-title">{t('Task Center')}</h1>
          <p className="text-surface-500 text-sm">
            {data?.is_running
              ? queueDrained
                ? t('Completed')
                : t('Processing in background')
              : t('Idle')}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={() =>
              run(async () => {
                const n = await startIndexing();
                setNote(t('Queued {n} tasks', { n }));
              })
            }
            disabled={busy || data?.is_running}
            className="bg-primary-600 hover:bg-primary-500 disabled:opacity-50 text-white px-4 py-2 rounded-lg text-sm font-medium"
          >
            {data?.is_running ? t('Running') : t('Start indexing')}
          </button>
          <button
            onClick={() => run(stopIndexing)}
            disabled={busy || !data?.is_running}
            className="bg-yellow-500/20 text-yellow-400 hover:bg-yellow-500/30 disabled:opacity-50 px-4 py-2 rounded-lg text-sm font-medium"
          >
            {t('Pause')}
          </button>
          <button
            onClick={() => run(cancelIndexing)}
            disabled={busy}
            className="bg-surface-800 text-surface-300 hover:bg-surface-700 disabled:opacity-50 px-4 py-2 rounded-lg text-sm font-medium"
          >
            {t('Cancel queue')}
          </button>
          <button
            onClick={() =>
              run(async () => {
                const n = await retryFailedTasks();
                setNote(
                  n > 0
                    ? t('Re-queued {n} failed tasks', { n })
                    : t('No failed tasks to retry'),
                );
              })
            }
            disabled={busy || totals.failed === 0}
            className="bg-surface-800 text-surface-300 hover:bg-surface-700 disabled:opacity-50 px-4 py-2 rounded-lg text-sm font-medium"
          >
            {t('Retry failed')}
            {totals.failed > 0 ? ` (${totals.failed})` : ''}
          </button>
        </div>
      </div>

      {/* Environment prerequisites — explains why a stage may not run. */}
      {(ffmpegOk === false || modelReady === false) && (
        <div className="mb-4 space-y-2">
          {ffmpegOk === false && (
            <div className="bg-yellow-500/10 border border-yellow-500/30 rounded-lg px-4 py-2.5 text-xs text-yellow-300">
              {t(
                'ffmpeg was not found on PATH — video keyframe extraction is disabled. Install ffmpeg and restart MediaMind to index videos.',
              )}
            </div>
          )}
          {modelReady === false && (
            <div className="bg-yellow-500/10 border border-yellow-500/30 rounded-lg px-4 py-2.5 text-xs text-yellow-300">
              {t(
                'No AI model installed — only thumbnails will be generated. Install a model in Settings → AI Models to enable semantic search and video frame embeddings.',
              )}
            </div>
          )}
        </div>
      )}

      {/* Current activity window */}
      <div className="bg-surface-800 rounded-xl p-4 border border-surface-700 mb-4">
        <div className="flex items-center justify-between mb-2">
          <h2 className="text-white font-semibold text-sm">{t('Current activity')}</h2>
          <span className="text-xs text-surface-500">
            {t('{done} done · {pending} pending · {running} running · {failed} failed', {
              done: totals.completed,
              pending: totals.pending,
              running: totals.running,
              failed: totals.failed,
            })}
          </span>
        </div>
        {current ? (
          <div>
            <div className="flex items-center justify-between text-xs mb-1.5">
              <span className="text-surface-200 truncate">
                <span className="text-primary-400">
                  {t(STAGE_LABELS[current.task_type] ?? current.task_type)}
                </span>
                {' · '}
                {current.filename ??
                  (current.asset_id
                    ? t('asset #{id}', { id: current.asset_id })
                    : '—')}
              </span>
              <span className="text-surface-400 shrink-0 ml-3">
                {current.progress > 0
                  ? `${Math.round(current.progress)}%`
                  : t('starting')}
              </span>
            </div>
            <div className="h-2 bg-surface-700 rounded-full overflow-hidden">
              <div
                className="h-full bg-gradient-to-r from-primary-500 to-primary-400 transition-all duration-500"
                style={{ width: `${Math.max(2, current.progress)}%` }}
              />
            </div>
            <p className="text-[11px] text-surface-600 mt-1.5">
              {t('last update {time}', {
                time: new Date(current.updated_at * 1000).toLocaleTimeString(),
              })}
            </p>
          </div>
        ) : (
          <p className="text-sm text-surface-500">
            {data?.is_running
              ? t('Worker is running but no task is claimed yet — waiting for the queue…')
              : t('No task running. Click “Start indexing” to begin.')}
          </p>
        )}
      </div>

      {note && <p className="text-xs text-primary-400 mb-3">{note}</p>}

      <div className="space-y-3">
        {(data?.stages ?? []).map((stage) => {
          const done = stage.completed;
          const pct = stage.total > 0 ? (done / stage.total) * 100 : 0;
          const isIdle = stage.total === 0;
          const paused = data?.paused_types.includes(stage.task_type) ?? false;
          return (
            <div
              key={stage.task_type}
              className="bg-surface-800 rounded-lg p-4 border border-surface-700"
            >
              <div className="flex items-center justify-between mb-2">
                <span className="text-white text-sm font-medium">
                  {t(STAGE_LABELS[stage.task_type] ?? stage.task_type)}
                  {paused && (
                    <span className="ml-2 text-xs text-yellow-400">{t('paused')}</span>
                  )}
                </span>
                <div className="flex items-center gap-3">
                  <span className="text-xs text-surface-400">
                    {isIdle
                      ? t('No tasks')
                      : t('{done} / {total} done', { done, total: stage.total }) +
                        (stage.failed > 0 ? t(' · {n} failed', { n: stage.failed }) : '') +
                        (stage.running > 0 ? t(' · {n} running', { n: stage.running }) : '') +
                        (stage.pending > 0 ? t(' · {n} pending', { n: stage.pending }) : '')}
                  </span>
                  <button
                    onClick={() =>
                      run(() => setTaskTypePaused(stage.task_type, !paused))
                    }
                    disabled={busy || isIdle}
                    className={
                      'text-xs px-2.5 py-1 rounded-md disabled:opacity-40 ' +
                      (paused
                        ? 'bg-primary-600/20 text-primary-300 hover:bg-primary-600/30'
                        : 'bg-surface-700 text-surface-300 hover:bg-surface-600')
                    }
                  >
                    {paused ? t('Resume') : t('Pause')}
                  </button>
                </div>
              </div>
              <div className="h-1.5 bg-surface-700 rounded-full overflow-hidden">
                <div
                  className={
                    'h-full transition-all duration-500 ' +
                    (paused
                      ? 'bg-yellow-500/70'
                      : 'bg-gradient-to-r from-primary-500 to-primary-400')
                  }
                  style={{ width: `${pct}%` }}
                />
              </div>
            </div>
          );
        })}
      </div>

      {/* Live backend terminal — makes failures diagnosable in packaged builds. */}
      <div className="mt-6">
        <LogTerminal />
      </div>

      {/* Failed items: which file failed, and why. */}
      <div className="mt-6">
        <div className="flex items-center justify-between mb-2">
          <h2 className="text-white font-semibold text-sm">
            {t('Failed items')}
            {failed.length > 0 ? ` (${failed.length})` : ''}
          </h2>
          {failed.length > 0 && (
            <div className="flex items-center gap-2">
              <button
                onClick={() =>
                  run(async () => {
                    const n = await retryFailedTasks();
                    setNote(
                      n > 0
                        ? t('Re-queued {n} failed tasks', { n })
                        : t('No failed tasks to retry'),
                    );
                  })
                }
                disabled={busy}
                className="bg-surface-800 text-surface-300 hover:bg-surface-700 disabled:opacity-50 px-3 py-1 rounded-md text-xs"
              >
                {t('Retry all')}
              </button>
              <button
                onClick={() =>
                  run(async () => {
                    for (const task of failed) {
                      await dismissFailedTask(task.id);
                    }
                    setNote(t('Dismissed all failed tasks'));
                  })
                }
                disabled={busy}
                className="bg-surface-800 text-surface-400 hover:bg-surface-700 disabled:opacity-50 px-3 py-1 rounded-md text-xs"
              >
                {t('Dismiss all')}
              </button>
            </div>
          )}
        </div>
        {failed.length === 0 ? (
          <p className="text-sm text-surface-500">{t('No failed items.')}</p>
        ) : (
          <div className="space-y-1.5">
            {failed.map((task) => (
              <div
                key={task.id}
                className="bg-red-500/5 border border-red-500/20 rounded-lg px-3 py-2"
              >
                <div className="flex items-center justify-between gap-3">
                  <span className="text-xs text-surface-200 truncate flex-1">
                    <span className="text-red-300">
                      {t(STAGE_LABELS[task.task_type] ?? task.task_type)}
                    </span>
                    {' · '}
                    {task.filename ??
                      (task.asset_id
                        ? t('asset #{id}', { id: task.asset_id })
                        : '—')}
                  </span>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <button
                      onClick={() =>
                        run(async () => {
                          await retryFailedTask(task.id);
                        })
                      }
                      disabled={busy}
                      className="text-[11px] px-2 py-0.5 rounded bg-surface-700 text-surface-300 hover:bg-surface-600 disabled:opacity-50"
                      title={t('Retry this task')}
                    >
                      {t('Retry')}
                    </button>
                    <button
                      onClick={() =>
                        run(async () => {
                          await dismissFailedTask(task.id);
                        })
                      }
                      disabled={busy}
                      className="text-[11px] px-2 py-0.5 rounded bg-surface-800 text-surface-500 hover:bg-surface-700 hover:text-surface-300 disabled:opacity-50"
                      title={t('Dismiss — remove from the failure list')}
                    >
                      {t('Dismiss')}
                    </button>
                    <span className="text-[11px] text-surface-500 ml-1">
                      {new Date(task.updated_at * 1000).toLocaleTimeString()}
                    </span>
                  </div>
                </div>
                <p className="text-[11px] text-red-300/80 mt-1 break-words">
                  {task.error_message ?? t('(no error message recorded)')}
                </p>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Recent tasks with failure reasons */}
      <div className="mt-6">
        <h2 className="text-white font-semibold text-sm mb-2">{t('Recent tasks')}</h2>
        {recent.length === 0 ? (
          <p className="text-sm text-surface-500">{t('No tasks yet.')}</p>
        ) : (
          <div className="overflow-x-auto rounded-lg border border-surface-700">
            <table className="w-full text-xs">
              <thead className="bg-surface-800 text-surface-400">
                <tr>
                  <th className="text-left px-3 py-2">{t('Stage')}</th>
                  <th className="text-left px-3 py-2">{t('Status')}</th>
                  <th className="text-right px-3 py-2">{t('Progress')}</th>
                  <th className="text-left px-3 py-2">{t('Error')}</th>
                  <th className="text-right px-3 py-2">{t('Updated')}</th>
                </tr>
              </thead>
              <tbody>
                {recent.map((task) => (
                  <tr key={task.id} className="border-t border-surface-800">
                    <td className="px-3 py-2 text-surface-300 whitespace-nowrap">
                      {t(STAGE_LABELS[task.task_type] ?? task.task_type)}
                    </td>
                    <td className="px-3 py-2">
                      <span
                        className={
                          task.status === 'failed'
                            ? 'text-red-400'
                            : task.status === 'running'
                              ? 'text-primary-400'
                              : task.status === 'completed'
                                ? 'text-green-400'
                                : 'text-surface-400'
                        }
                      >
                        {t(task.status)}
                      </span>
                    </td>
                    <td className="px-3 py-2 text-right text-surface-400">
                      {Math.round(task.progress)}%
                    </td>
                    <td className="px-3 py-2 text-red-300/90 max-w-xs truncate" title={task.error_message ?? ''}>
                      {task.error_message ?? ''}
                    </td>
                    <td className="px-3 py-2 text-right text-surface-500 whitespace-nowrap">
                      {new Date(task.updated_at * 1000).toLocaleTimeString()}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      <p className="text-xs text-surface-600 mt-4">
        {t(
          'Pause stops the queue but keeps pending tasks; Cancel removes pending tasks. Completed indexing is never discarded.',
        )}
      </p>
    </div>
  );
};

// Settings page
const LicensesPage: React.FC = () => {
  const t = useT();
  const navigate = useNavigate();
  const [catalog, setCatalog] = useState<any>(null);

  useEffect(() => {
    getModelCatalog().then(setCatalog).catch(() => {});
  }, []);

  const link = (href: string, label: string) =>
    href ? (
      <a
        href={href}
        target="_blank"
        rel="noreferrer"
        className="text-primary-400 hover:text-primary-300 underline"
      >
        {label}
      </a>
    ) : (
      <span className="text-surface-600">{label} {t('(not provided)')}</span>
    );

  return (
    <div className="p-8 max-w-3xl mx-auto">
      <div className="flex items-center gap-3 mb-6">
        <button
          onClick={() => navigate('/settings')}
          className="text-surface-400 hover:text-white text-sm"
        >
          {t('← Back')}
        </button>
        <h1 className="text-2xl font-bold text-white">{t('Licenses & Notices')}</h1>
      </div>

      <section className="bg-surface-800 rounded-xl p-5 border border-surface-700 mb-5">
        <h2 className="text-white font-semibold mb-2">{t('Model Licenses')}</h2>
        <p className="text-surface-500 text-xs mb-3">
          {t('Each model carries its own license, independent of the application license.')}
        </p>
        {(catalog?.models ?? []).length === 0 && (
          <p className="text-surface-500 text-sm">{t('No models described in the manifest.')}</p>
        )}
        {(catalog?.models ?? []).map((m: any) => (
          <div key={m.id} className="bg-surface-900/50 rounded-lg p-3 mb-2">
            <p className="text-surface-200 text-sm font-medium">
              {m.display_name} <span className="text-surface-500 text-xs">v{m.version}</span>
            </p>
            <p className="text-surface-500 text-xs mt-1">
              {t('License:')} {m.license || t('see upstream')} ·{' '}
              {link(m.license_url, t('License text'))} · {link(m.source_url, t('Source'))} ·{' '}
              {link(m.model_card_url, t('Model card'))}
            </p>
          </div>
        ))}
      </section>

      <section className="bg-surface-800 rounded-xl p-5 border border-surface-700 mb-5">
        <h2 className="text-white font-semibold mb-2">{t('Third-Party Software')}</h2>
        <ul className="text-surface-400 text-sm space-y-2">
          <li>
            <span className="text-surface-200">ONNX Runtime</span>{' '}
            {t('— MIT License. Used for local inference when the AI feature is enabled.')}
          </li>
          <li>
            <span className="text-surface-200">OpenCLIP / CLIP</span>{' '}
            {t(
              '— model implementation and weights are licensed by their respective authors; see the model card.',
            )}
          </li>
          <li>
            <span className="text-surface-200">FFmpeg</span>{' '}
            {t(
              '— invoked as an external program for video thumbnails and keyframes. Its license depends on the installed build (LGPL/GPL); FFmpeg is not bundled or redistributed by this app.',
            )}
          </li>
          <li>
            <span className="text-surface-200">Rust crates &amp; Tauri</span>{' '}
            {t('— MIT/Apache-2.0; full dependency notices are available in the repository.')}
          </li>
        </ul>
      </section>

      <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
        <h2 className="text-white font-semibold mb-2">{t('Model Distribution')}</h2>
        <p className="text-surface-400 text-sm leading-relaxed">
          {t(
            'Models are downloaded from the manifest and verified with SHA-256 before installation. Model files are never uploaded; inference runs entirely on this machine. If a model is missing or fails to download, search automatically falls back to keyword and metadata matching.',
          )}
        </p>
        <p className="text-surface-500 text-xs mt-2">
          {t('Manifest: {path}', { path: catalog?.manifest_path ?? '—' })}
        </p>
      </section>
    </div>
  );
};

const SettingsPage: React.FC = () => {
  const navigate = useNavigate();
  const [modelInfo, setModelInfo] = useState<any>(null);
  const [catalog, setCatalog] = useState<any>(null);
  const [manifestUrl, setManifestUrl] = useState('');
  const [progress, setProgress] = useState<Record<string, any>>({});
  const [verifyMsg, setVerifyMsg] = useState('');
  const [modelBusy, setModelBusy] = useState('');
  const [modelMsg, setModelMsg] = useState('');
  const [ffmpegOk, setFfmpegOk] = useState<boolean | null>(null);
  const [ffmpegBusy, setFfmpegBusy] = useState(false);
  const [ffmpegMsg, setFfmpegMsg] = useState('');
  const [stats, setStats] = useState<any>(null);
  const imageOpener = useSettingsStore((s) => s.imageOpener);
  const videoOpener = useSettingsStore((s) => s.videoOpener);
  const setImageOpener = useSettingsStore((s) => s.setImageOpener);
  const setVideoOpener = useSettingsStore((s) => s.setVideoOpener);
  const openExternallyOnClick = useSettingsStore((s) => s.openExternallyOnClick);
  const setOpenExternallyOnClick = useSettingsStore((s) => s.setOpenExternallyOnClick);
  const language = useSettingsStore((s) => s.language);
  const setLanguage = useSettingsStore((s) => s.setLanguage);
  const t = useT();

  const browseOpener = async (setter: (v: string) => void) => {
    const p = await pickFile();
    if (p) setter(p);
  };

  const [videoSettings, setVideoSettingsState] = useState<VideoIndexSettings | null>(null);
  const [faceSettings, setFaceSettings] = useState<FaceAnalysisSettings | null>(null);
  const [performance, setPerformance] = useState<PerformanceInfo | null>(null);
  const [perfBusy, setPerfBusy] = useState(false);
  const [faceMsg, setFaceMsg] = useState('');
  const [videoBusy, setVideoBusy] = useState(false);
  const [videoMsg, setVideoMsg] = useState('');
  const [storage, setStorage] = useState<StoragePaths | null>(null);
  const [cleanupMsg, setCleanupMsg] = useState('');
  const [cleanupBusy, setCleanupBusy] = useState(false);
  const [autoTagSettings, setAutoTagSettings] = useState<AutoTagSettings | null>(null);
  const [autoTagMsg, setAutoTagMsg] = useState('');
  const [autoTagBusy, setAutoTagBusy] = useState(false);
  const [tagTaskCenter, setTagTaskCenter] = useState<TaskCenter | null>(null);

  const refreshStorage = async () => {
    try {
      setStorage(await getStoragePaths());
    } catch {}
  };

  const handleInstallFfmpeg = async () => {
    setFfmpegBusy(true);
    setFfmpegMsg(t('Downloading a static FFmpeg build — this can take a few minutes…'));
    try {
      const r = await installFfmpeg();
      setFfmpegOk(true);
      setFfmpegMsg(t('Installed to {path}', { path: r.ffmpeg }));
      refreshStorage();
    } catch (e) {
      setFfmpegMsg(t('Install failed: {err}', { err: errText(e) }));
      checkFfmpeg().then(setFfmpegOk).catch(() => {});
    } finally {
      setFfmpegBusy(false);
    }
  };

  const refreshFfmpeg = async () => {
    try {
      setFfmpegOk(await checkFfmpeg());
    } catch {}
  };

  const handleCleanup = async () => {
    setCleanupBusy(true);
    setCleanupMsg('');
    try {
      const r: CleanupReport = await cleanupOrphans();
      const parts: string[] = [];
      if (r.orphan_frames_deleted)
        parts.push(t('{n} frame rows', { n: r.orphan_frames_deleted }));
      if (r.orphan_embeddings_deleted)
        parts.push(t('{n} embedding rows', { n: r.orphan_embeddings_deleted }));
      if (r.orphan_transcripts_deleted)
        parts.push(t('{n} transcript rows', { n: r.orphan_transcripts_deleted }));
      if (r.orphan_movie_meta_deleted)
        parts.push(t('{n} movie meta rows', { n: r.orphan_movie_meta_deleted }));
      if (r.orphan_thumb_files_deleted)
        parts.push(t('{n} orphan thumbnail files', { n: r.orphan_thumb_files_deleted }));
      if (r.completed_tasks_deleted)
        parts.push(t('{n} completed task rows', { n: r.completed_tasks_deleted }));
      setCleanupMsg(
        parts.length > 0
          ? t('Cleaned up: {list}', { list: parts.join('，') })
          : t('Nothing to clean up.'),
      );
      await refreshStorage();
    } catch (e: any) {
      setCleanupMsg(t('Cleanup failed: {err}', { err: String(e) }));
    } finally {
      setCleanupBusy(false);
    }
  };

  useEffect(() => {
    getVideoSettings().then(setVideoSettingsState).catch(() => {});
    getFaceSettings().then(setFaceSettings).catch(() => {});
    getAutoTagSettings().then(setAutoTagSettings).catch(() => {});
    getPerformanceSettings().then(setPerformance).catch(() => {});
    pollTagTask();
  }, []);

  const patchVideo = (patch: Partial<VideoIndexSettings>) =>
    setVideoSettingsState((prev) => (prev ? { ...prev, ...patch } : prev));

  const handleSetPerformance = async (mode: PerformanceMode) => {
    if (perfBusy || !performance || performance.mode === mode) return;
    setPerfBusy(true);
    try {
      const info = await setPerformanceMode(mode);
      setPerformance(info);
    } catch (e) {
      console.error('Failed to set performance mode', e);
    } finally {
      setPerfBusy(false);
    }
  };

  const applyVideoPreset = (preset: 'balanced' | 'precise' | 'compact') => {
    if (preset === 'balanced') {
      patchVideo({
        mode: 'fast',
        max_frames: 100,
        min_interval_ms: 2000,
        frame_width: 320,
        dedup_threshold: 5,
        scene_threshold: 0.3,
        keep_frames: true,
        low_priority: true,
      });
    } else if (preset === 'precise') {
      patchVideo({
        mode: 'scene',
        max_frames: 100,
        min_interval_ms: 2000,
        frame_width: 480,
        dedup_threshold: 4,
        scene_threshold: 0.25,
        keep_frames: true,
        low_priority: true,
      });
    } else {
      patchVideo({
        mode: 'fast',
        max_frames: 60,
        min_interval_ms: 5000,
        frame_width: 240,
        dedup_threshold: 8,
        scene_threshold: 0.35,
        keep_frames: false,
        low_priority: true,
      });
    }
  };

  const toggleFaceAnalysis = async (enabled: boolean) => {
    if (!faceSettings) return;
    const saved = await saveFaceSettings({ ...faceSettings, enabled });
    setFaceSettings(saved);
    if (enabled) {
      const res = await startFaceAnalysis(false).catch(() => null);
      setFaceMsg(
        res
          ? t('Queued {n} assets for face analysis.', { n: res.queued })
          : '',
      );
    } else {
      setFaceMsg('');
    }
  };

  const pollTagTask = useCallback(async () => {
    try {
      setTagTaskCenter(await getTaskCenter());
    } catch {
      /* ignore transient errors */
    }
  }, []);

  // While a tag_auto pass is queued/running, keep the progress readout fresh.
  useEffect(() => {
    const active =
      (tagTaskCenter?.stages.some(
        (s) => s.task_type === 'tag_auto' && (s.pending > 0 || s.running > 0),
      ) ?? false) || tagTaskCenter?.current?.task_type === 'tag_auto';
    if (!active) return;
    const timer = setInterval(pollTagTask, 2000);
    return () => clearInterval(timer);
  }, [tagTaskCenter, pollTagTask]);

  const patchAutoTag = (patch: Partial<AutoTagSettings>) =>
    setAutoTagSettings((prev) => (prev ? { ...prev, ...patch } : prev));

  const updateCandidate = (idx: number, patch: Partial<AutoTagCandidate>) => {
    setAutoTagSettings((prev) => {
      if (!prev) return prev;
      return {
        ...prev,
        candidates: prev.candidates.map((c, i) => (i === idx ? { ...c, ...patch } : c)),
      };
    });
  };

  const removeCandidate = (idx: number) => {
    setAutoTagSettings((prev) =>
      prev ? { ...prev, candidates: prev.candidates.filter((_, i) => i !== idx) } : prev,
    );
  };

  const addCandidate = () => {
    setAutoTagSettings((prev) =>
      prev ? { ...prev, candidates: [...prev.candidates, { label: '', prompt: '' }] } : prev,
    );
  };

  const handleSaveAutoTag = async () => {
    if (!autoTagSettings) return;
    setAutoTagBusy(true);
    setAutoTagMsg('');
    try {
      const saved = await saveAutoTagSettings(autoTagSettings);
      setAutoTagSettings(saved);
      setAutoTagMsg(t('Saved.'));
    } catch (e) {
      setAutoTagMsg(t('Save failed: {err}', { err: String(e) }));
    } finally {
      setAutoTagBusy(false);
    }
  };

  const handleStartAutoTagging = async (force: boolean) => {
    if (!autoTagSettings) return;
    setAutoTagMsg('');
    // Persist edits (threshold, candidates…) before the worker reads them.
    try {
      const saved = await saveAutoTagSettings(autoTagSettings);
      setAutoTagSettings(saved);
    } catch (e) {
      setAutoTagMsg(t('Save failed: {err}', { err: String(e) }));
      return;
    }
    setAutoTagBusy(true);
    try {
      const res = await startAutoTagging(force);
      setAutoTagMsg(
        res.queued > 0
          ? t(
              force
                ? 'Re-tagging all {n} image(s) from scratch…'
                : 'Tagging {n} image(s) that still have no AI tags…',
              { n: res.available },
            )
          : t('A tagging pass is already running.'),
      );
      pollTagTask();
    } catch (e) {
      setAutoTagMsg(t('Start failed: {err}', { err: String(e) }));
    } finally {
      setAutoTagBusy(false);
    }
  };

  const tagStage = tagTaskCenter?.stages.find((s) => s.task_type === 'tag_auto') ?? null;
  const tagRunning = (tagStage?.pending ?? 0) + (tagStage?.running ?? 0) > 0;
  const tagCurrent =
    tagTaskCenter?.current?.task_type === 'tag_auto' ? tagTaskCenter.current : null;

  const handleSaveVideoSettings = async () => {
    if (!videoSettings) return;
    setVideoBusy(true);
    setVideoMsg('');
    try {
      const saved = await setVideoSettings(videoSettings);
      setVideoSettingsState(saved);
      setVideoMsg(t('Saved. Re-index a video (or start indexing) to apply.'));
    } catch (e) {
      setVideoMsg(t('Save failed: {err}', { err: String(e) }));
    } finally {
      setVideoBusy(false);
    }
  };

  useEffect(() => {
    getModelInfo().then(setModelInfo).catch(() => {});
    getModelCatalog().then(setCatalog).catch(() => {});
    checkFfmpeg().then(setFfmpegOk).catch(() => {});
    getStats().then(setStats).catch(() => {});
    refreshStorage();
    const unlisten = listen<any>('model-download', (e) => {
      const p = e.payload;
      setProgress((prev) => ({ ...prev, [p.filename]: p }));
      if (p.status === 'done') {
        getModelCatalog().then(setCatalog).catch(() => {});
        getModelInfo().then(setModelInfo).catch(() => {});
        refreshStorage();
      }
    });
    return () => {
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  const refreshModels = () => getModelInfo().then(setModelInfo).catch(() => {});

  const handleImportModel = async (modelId: string) => {
    const source = await pickFile();
    if (!source) return;
    setModelBusy(modelId);
    setModelMsg('');
    try {
      await importModelFile(modelId, source);
      await refreshModels();
      setModelMsg(t('Model imported. Restart indexing to generate embeddings.'));
    } catch (e: any) {
      setModelMsg(t('Import failed: {err}', { err: String(e) }));
    } finally {
      setModelBusy('');
    }
  };

  const handleImportTokenizer = async () => {
    const source = await pickFile();
    if (!source) return;
    setModelBusy('tokenizer');
    setModelMsg('');
    try {
      await importTokenizerFile(source);
      await refreshModels();
      setModelMsg(t('Tokenizer imported.'));
    } catch (e: any) {
      setModelMsg(t('Import failed: {err}', { err: String(e) }));
    } finally {
      setModelBusy('');
    }
  };

  const formatBytes = (bytes: number) => {
    if (!bytes) return '0 B';
    const units = ['B', 'KB', 'MB', 'GB'];
    const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
    return `${(bytes / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
  };

  const refreshCatalog = () => getModelCatalog().then(setCatalog).catch(() => {});

  const handleDownloadModel = async (id: string) => {
    setModelBusy(id);
    setVerifyMsg('');
    try {
      await downloadModel(id);
      setVerifyMsg(t('Download complete. Restart indexing to use the model.'));
    } catch (e: any) {
      setVerifyMsg(t('Download failed: {err}', { err: String(e) }));
    } finally {
      setModelBusy('');
      await refreshCatalog();
    }
  };

  const handleRemoveModel = async (id: string) => {
    setModelBusy(id);
    try {
      await removeModel(id);
      await refreshCatalog();
      setVerifyMsg(t('Model files removed.'));
    } catch (e: any) {
      setVerifyMsg(t('Remove failed: {err}', { err: String(e) }));
    } finally {
      setModelBusy('');
    }
  };

  const handleVerifyModel = async (id: string) => {
    setModelBusy(id);
    setVerifyMsg('');
    try {
      const results = await verifyModel(id);
      const bad = results.filter((r) => !r.ok);
      setVerifyMsg(
        bad.length
          ? t('Verification failed: {files}', {
              files: bad.map((b) => b.filename).join(', '),
            })
          : t('All files verified (SHA-256 OK).'),
      );
    } catch (e: any) {
      setVerifyMsg(t('Verification error: {err}', { err: String(e) }));
    } finally {
      setModelBusy('');
    }
  };

  const handleFetchManifest = async () => {
    setVerifyMsg('');
    try {
      const c = await reloadManifest(manifestUrl || undefined);
      setCatalog(c);
      setVerifyMsg(t('Manifest reloaded.'));
    } catch (e: any) {
      setVerifyMsg(t('Manifest load failed: {err}', { err: String(e) }));
    }
  };

  return (
    <div className="page-shell max-w-5xl">
      <div className="mb-7">
        <p className="eyebrow">MediaMind AI · v{packageJson.version}</p>
        <h1 className="page-title">{t('Settings')}</h1>
        <p className="mt-2 text-sm text-surface-500">{t('Manage your media, privately and effortlessly.')}</p>
      </div>

      <div className="space-y-6">
        {/* System Info */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-4">{t('System')}</h2>
          <div className="grid grid-cols-2 gap-4 text-sm">
            <div className="bg-surface-900/50 rounded-lg p-3 col-span-2">
              <div className="flex items-center justify-between">
                <p className="text-surface-500 text-xs">FFmpeg</p>
                <p
                  className={
                    'text-xs ' +
                    (ffmpegOk ? 'text-green-400' : 'text-yellow-400')
                  }
                >
                  {ffmpegOk === null
                    ? t('Checking...')
                    : ffmpegOk
                      ? t('Available')
                      : t('Not installed')}
                </p>
              </div>

              {ffmpegOk === false && (
                <div className="mt-2 space-y-2">
                  <p className="text-[11px] text-surface-500">
                    {t(
                      'Required for video thumbnails, keyframe extraction and subtitle search. Install a managed build without leaving the app, or use your package manager.',
                    )}
                  </p>
                  <div className="flex flex-wrap gap-1.5">
                    <button
                      onClick={handleInstallFfmpeg}
                      disabled={ffmpegBusy}
                      className="text-xs px-2.5 py-1 rounded-md bg-primary-600 hover:bg-primary-500 text-white disabled:opacity-50"
                    >
                      {ffmpegBusy ? t('Installing…') : t('Install FFmpeg')}
                    </button>
                    <button
                      onClick={refreshFfmpeg}
                      disabled={ffmpegBusy}
                      className="text-xs px-2.5 py-1 rounded-md bg-surface-800 text-surface-300 hover:bg-surface-700 disabled:opacity-50"
                    >
                      {t('Re-check')}
                    </button>
                  </div>
                  <details className="text-[11px] text-surface-500">
                    <summary className="cursor-pointer">{t('Install manually instead')}</summary>
                    <p className="mt-1 font-mono text-surface-400">macOS: brew install ffmpeg</p>
                    <p className="font-mono text-surface-400">
                      Windows: winget install Gyan.FFmpeg
                    </p>
                    <p className="font-mono text-surface-400">
                      Debian/Ubuntu: sudo apt install ffmpeg
                    </p>
                  </details>
                </div>
              )}

              {ffmpegMsg && (
                <p
                  className={
                    'text-[11px] mt-2 break-all ' +
                    (ffmpegOk ? 'text-green-400/80' : 'text-surface-400')
                  }
                >
                  {ffmpegMsg}
                </p>
              )}
            </div>
            <div className="bg-surface-900/50 rounded-lg p-3">
              <p className="text-surface-500 text-xs mb-1">MediaMind AI</p>
              <p className="text-surface-300">v{packageJson.version}</p>
            </div>
          </div>
        </section>

        {/* Performance */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-1">{t('Performance')}</h2>
          <p className="text-surface-500 text-xs mb-4">
            {t(
              'How many CPU cores indexing uses. Eco keeps the machine responsive, Turbo uses nearly every core for the fastest analysis.',
            )}
          </p>
          {!performance ? (
            <p className="text-surface-500 text-sm">{t('Loading…')}</p>
          ) : (
            <div className="space-y-3">
              <p className="text-xs text-surface-500">
                {t('{cores} logical cores detected', { cores: performance.cores })}
              </p>
              <div className="grid grid-cols-3 gap-2">
                {(
                  [
                    ['eco', t('Eco'), performance.eco_workers],
                    ['balanced', t('Balanced'), performance.balanced_workers],
                    ['turbo', t('Turbo'), performance.turbo_workers],
                  ] as [PerformanceMode, string, number][]
                ).map(([mode, label, workers]) => {
                  const active = performance.mode === mode;
                  return (
                    <button
                      key={mode}
                      disabled={perfBusy}
                      onClick={() => handleSetPerformance(mode)}
                      className={
                        'text-left px-3 py-3 rounded-lg border transition disabled:opacity-50 ' +
                        (active
                          ? 'bg-primary-500/20 border-primary-500 text-white'
                          : 'bg-surface-900/50 border-surface-700 text-surface-200 hover:border-surface-500')
                      }
                    >
                      <div className="text-sm font-medium">{label}</div>
                      <div className="text-[11px] opacity-70 mt-0.5">
                        {workers} {t('workers')}
                      </div>
                    </button>
                  );
                })}
              </div>
              <p className="text-[11px] text-surface-500">
                {t('The worker pool restarts immediately so the new mode applies right away.')}
              </p>
            </div>
          )}
        </section>

        {/* Face analysis */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-1">{t('Face analysis')}</h2>
          <p className="text-surface-500 text-xs mb-4">
            {t('Analyze photos and video key frames locally to group faces into people.')}
          </p>
          {!faceSettings ? (
            <p className="text-surface-500 text-sm">{t('Loading…')}</p>
          ) : (
            <div className="space-y-2">
              <label className="flex items-center gap-3 cursor-pointer">
                <input
                  type="checkbox"
                  checked={faceSettings.enabled}
                  onChange={(e) => toggleFaceAnalysis(e.target.checked)}
                  className="w-4 h-4 accent-primary-500"
                />
                <span className="text-sm text-surface-200">{t('Enable face analysis')}</span>
              </label>
              <p className="text-xs text-surface-500">
                {t('Face models are required before analysis can start.')}
              </p>
              {faceMsg && <p className="text-xs text-primary-400">{faceMsg}</p>}
            </div>
          )}
        </section>

        {/* AI auto-tagging */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-1">{t('AI auto-tagging')}</h2>
          <p className="text-surface-500 text-xs mb-4">
            {t(
              'Zero-shot CLIP labels your indexed photos with tags like “风景” or “美食”, fully offline. These tags power smart collections and search.',
            )}
          </p>
          {!autoTagSettings ? (
            <p className="text-surface-500 text-sm">{t('Loading…')}</p>
          ) : (
            <div className="space-y-4">
              <label className="flex items-center gap-3 cursor-pointer">
                <input
                  type="checkbox"
                  checked={autoTagSettings.enabled}
                  onChange={(e) => patchAutoTag({ enabled: e.target.checked })}
                  className="w-4 h-4 accent-primary-500"
                />
                <span className="text-sm text-surface-200">{t('Enable AI auto-tagging')}</span>
              </label>

              <div className="grid grid-cols-2 gap-3">
                <label className="block">
                  <span className="text-surface-400 text-xs flex justify-between">
                    <span>{t('Minimum similarity')}</span>
                    <span className="text-surface-200">
                      {autoTagSettings.min_score.toFixed(2)}
                    </span>
                  </span>
                  <input
                    type="range"
                    min={0.05}
                    max={0.6}
                    step={0.01}
                    value={autoTagSettings.min_score}
                    onChange={(e) => patchAutoTag({ min_score: Number(e.target.value) })}
                    className="mt-2 w-full accent-primary-500"
                  />
                  <p className="text-[11px] text-surface-600 mt-1">
                    {t('Lower = more tags (noisier); higher = fewer, stricter tags.')}
                  </p>
                </label>
                <label className="block">
                  <span className="text-surface-400 text-xs">{t('Max tags per asset')}</span>
                  <input
                    type="number"
                    min={1}
                    max={12}
                    value={autoTagSettings.max_tags}
                    onChange={(e) => patchAutoTag({ max_tags: Number(e.target.value) })}
                    className="mt-1 w-full bg-surface-900 border border-surface-700 rounded-lg px-2 py-1.5 text-white"
                  />
                </label>
              </div>

              <div>
                <div className="flex items-center justify-between mb-1.5">
                  <span className="text-surface-400 text-xs">{t('Candidates')}</span>
                  <button
                    onClick={addCandidate}
                    className="text-[11px] px-2 py-1 rounded-md bg-surface-700 text-surface-200 hover:bg-surface-600"
                  >
                    + {t('Add candidate')}
                  </button>
                </div>
                <p className="text-[11px] text-surface-600 mb-2">
                  {t(
                    'Label is the tag stored; prompt is the English text embedded by CLIP (empty falls back to the label).',
                  )}
                </p>
                <div className="space-y-1.5 max-h-64 overflow-auto pr-1">
                  {autoTagSettings.candidates.map((c, idx) => (
                    <div key={idx} className="flex items-center gap-1.5">
                      <input
                        value={c.label}
                        onChange={(e) => updateCandidate(idx, { label: e.target.value })}
                        placeholder={t('Label')}
                        className="w-28 bg-surface-900 border border-surface-700 rounded-md px-2 py-1 text-xs text-surface-200 placeholder-surface-600 focus:outline-none focus:border-primary-500"
                      />
                      <input
                        value={c.prompt}
                        onChange={(e) => updateCandidate(idx, { prompt: e.target.value })}
                        placeholder={t('Prompt (English)')}
                        className="flex-1 bg-surface-900 border border-surface-700 rounded-md px-2 py-1 text-xs text-surface-200 placeholder-surface-600 focus:outline-none focus:border-primary-500"
                      />
                      <button
                        onClick={() => removeCandidate(idx)}
                        className="text-surface-500 hover:text-red-400 px-1"
                        title={t('Remove candidate')}
                      >
                        ×
                      </button>
                    </div>
                  ))}
                  {autoTagSettings.candidates.length === 0 && (
                    <p className="text-[11px] text-surface-600">
                      {t('No candidates — add at least one.')}
                    </p>
                  )}
                </div>
              </div>

              {tagCurrent && (
                <div>
                  <div className="flex justify-between text-[11px] text-surface-400 mb-1">
                    <span>{t('Tagging in progress…')}</span>
                    <span>{Math.round(tagCurrent.progress)}%</span>
                  </div>
                  <div className="w-full h-1.5 bg-surface-900 rounded-full overflow-hidden">
                    <div
                      className="h-full bg-primary-500 transition-all"
                      style={{ width: `${tagCurrent.progress}%` }}
                    />
                  </div>
                </div>
              )}
              {tagStage && !tagRunning && (tagStage.completed > 0 || tagStage.failed > 0) && (
                <p className="text-[11px] text-surface-500">
                  {t('Last run: {done} done, {failed} failed.', {
                    done: tagStage.completed,
                    failed: tagStage.failed,
                  })}
                </p>
              )}

              {autoTagMsg && <p className="text-xs text-primary-400">{autoTagMsg}</p>}

              <div className="flex flex-wrap gap-2">
                <button
                  onClick={handleSaveAutoTag}
                  disabled={autoTagBusy}
                  className="text-xs px-3 py-1.5 rounded-lg bg-surface-700 hover:bg-surface-600 text-surface-200 disabled:opacity-40"
                >
                  {t('Save settings')}
                </button>
                <button
                  onClick={() => handleStartAutoTagging(false)}
                  disabled={autoTagBusy || !autoTagSettings.enabled}
                  className="text-xs px-3 py-1.5 rounded-lg bg-primary-600 hover:bg-primary-500 text-white disabled:opacity-40"
                >
                  {tagRunning ? t('Running…') : t('Start auto-tagging')}
                </button>
                <button
                  onClick={() => handleStartAutoTagging(true)}
                  disabled={autoTagBusy || !autoTagSettings.enabled}
                  className="text-xs px-3 py-1.5 rounded-lg bg-surface-700 hover:bg-surface-600 text-surface-200 disabled:opacity-40"
                  title={t('Drop existing AI tags and re-tag the whole library')}
                >
                  {t('Regenerate all')}
                </button>
              </div>
            </div>
          )}
        </section>

        {/* Video Indexing */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-1">{t('Video Indexing')}</h2>
          <p className="text-surface-500 text-xs mb-4">
            {t(
              'Controls how frames are sampled from videos. Changes apply to newly indexed or manually re-indexed videos; existing videos keep their current frames until re-indexed.',
            )}
          </p>

          {!videoSettings ? (
            <p className="text-surface-500 text-sm">{t('Loading…')}</p>
          ) : (
            <div className="space-y-4">
              <div className="flex flex-wrap gap-2">
                {[
                  ['balanced', t('Balanced')],
                  ['precise', t('High precision')],
                  ['compact', t('Save space')],
                ].map(([key, label]) => (
                  <button
                    key={key}
                    onClick={() => applyVideoPreset(key as 'balanced' | 'precise' | 'compact')}
                    className="text-xs px-3 py-1.5 rounded-lg bg-surface-700 hover:bg-surface-600 text-surface-200"
                  >
                    {label}
                  </button>
                ))}
              </div>

              <div className="grid grid-cols-2 gap-3 text-sm">
                <label className="block">
                  <span className="text-surface-400 text-xs">{t('Sampling mode')}</span>
                  <select
                    value={videoSettings.mode}
                    onChange={(e) =>
                      patchVideo({ mode: e.target.value as VideoIndexSettings['mode'] })
                    }
                    className="mt-1 w-full bg-surface-900 border border-surface-700 rounded-lg px-2 py-1.5 text-white"
                  >
                    <option value="fast">{t('Fast (even sampling)')}</option>
                    <option value="scene">{t('Scene detection (slower)')}</option>
                  </select>
                </label>

                <label className="block">
                  <span className="text-surface-400 text-xs">{t('Max frames per video')}</span>
                  <input
                    type="number"
                    min={10}
                    max={100}
                    value={videoSettings.max_frames}
                    onChange={(e) => patchVideo({ max_frames: Number(e.target.value) })}
                    className="mt-1 w-full bg-surface-900 border border-surface-700 rounded-lg px-2 py-1.5 text-white"
                  />
                </label>

                <label className="block">
                  <span className="text-surface-400 text-xs">{t('Minimum interval (seconds)')}</span>
                  <input
                    type="number"
                    min={2}
                    max={60}
                    step={0.5}
                    value={videoSettings.min_interval_ms / 1000}
                    onChange={(e) =>
                      patchVideo({ min_interval_ms: Number(e.target.value) * 1000 })
                    }
                    className="mt-1 w-full bg-surface-900 border border-surface-700 rounded-lg px-2 py-1.5 text-white"
                  />
                </label>

                <label className="block">
                  <span className="text-surface-400 text-xs">{t('Frame width')}</span>
                  <select
                    value={videoSettings.frame_width}
                    onChange={(e) => patchVideo({ frame_width: Number(e.target.value) })}
                    className="mt-1 w-full bg-surface-900 border border-surface-700 rounded-lg px-2 py-1.5 text-white"
                  >
                    <option value={240}>{t('240 px (smallest)')}</option>
                    <option value={320}>{t('320 px (recommended)')}</option>
                    <option value={480}>{t('480 px (sharper previews)')}</option>
                  </select>
                </label>

                <label className="block">
                  <span className="text-surface-400 text-xs">{t('Duplicate threshold (0–32)')}</span>
                  <input
                    type="number"
                    min={0}
                    max={32}
                    value={videoSettings.dedup_threshold}
                    onChange={(e) => patchVideo({ dedup_threshold: Number(e.target.value) })}
                    className="mt-1 w-full bg-surface-900 border border-surface-700 rounded-lg px-2 py-1.5 text-white"
                  />
                </label>

                <label className="block">
                  <span className="text-surface-400 text-xs">
                    {t('Scene threshold (0.05–0.95)')}
                  </span>
                  <input
                    type="number"
                    min={0.05}
                    max={0.95}
                    step={0.05}
                    disabled={videoSettings.mode !== 'scene'}
                    value={videoSettings.scene_threshold}
                    onChange={(e) => patchVideo({ scene_threshold: Number(e.target.value) })}
                    className="mt-1 w-full bg-surface-900 border border-surface-700 rounded-lg px-2 py-1.5 text-white disabled:opacity-40"
                  />
                </label>
              </div>

              <div className="flex flex-wrap gap-4 text-sm text-surface-300">
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={videoSettings.keep_frames}
                    onChange={(e) => patchVideo({ keep_frames: e.target.checked })}
                  />
                  {t('Keep frame previews')}
                </label>
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={videoSettings.low_priority}
                    onChange={(e) => patchVideo({ low_priority: e.target.checked })}
                  />
                  {t('Low-priority indexing')}
                </label>
              </div>

              <div className="flex items-center justify-between gap-3">
                <p className="text-[11px] text-surface-500">
                  {(() => {
                    const frames = Math.min(
                      videoSettings.max_frames,
                      Math.max(
                        1,
                        Math.ceil(7_200_000 / Math.max(500, videoSettings.min_interval_ms)),
                      ),
                    );
                    const perFrame = videoSettings.keep_frames
                      ? videoSettings.frame_width >= 480
                        ? 32
                        : videoSettings.frame_width >= 320
                          ? 20
                          : 12
                      : 2;
                    const mb = (frames * perFrame) / 1024;
                    return t('≈ {frames} frames · ≈ {mb} MB per 2-hour movie', {
                      frames,
                      mb: mb.toFixed(1),
                    });
                  })()}
                  {videoSettings.mode === 'scene'
                    ? t(' · scene detection needs a full decode')
                    : ''}
                </p>
                <button
                  onClick={handleSaveVideoSettings}
                  disabled={videoBusy}
                  className="text-xs px-3 py-2 rounded-lg bg-primary-600 hover:bg-primary-500 disabled:opacity-40 text-white"
                >
                  {videoBusy ? t('Saving…') : t('Save')}
                </button>
              </div>
              {videoMsg && <p className="text-xs text-surface-400">{videoMsg}</p>}
            </div>
          )}
        </section>

        {/* AI Models */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-1">{t('AI Models')}</h2>
          <p className="text-surface-500 text-xs mb-4">
            {t(
              'Download the bundled CLIP model once (about 580 MB) to enable semantic search. Downloads are resumable and SHA-256 verified; everything runs offline afterwards.',
            )}
          </p>

          {/* Downloadable model catalogue / manifest */}
          <div className="mb-4">
            <div className="flex flex-wrap items-center gap-2 mb-3">
              <input
                value={manifestUrl}
                onChange={(e) => setManifestUrl(e.target.value)}
                placeholder={t('Manifest URL (optional)')}
                className="flex-1 min-w-[220px] bg-surface-900 border border-surface-700 focus:border-primary-500 rounded-lg px-3 py-2 text-sm text-white outline-none"
              />
              <button
                onClick={handleFetchManifest}
                className="text-xs px-3 py-2 rounded-lg bg-surface-700 hover:bg-surface-600 text-surface-200"
              >
                {t('Fetch manifest')}
              </button>
              <button
                onClick={() => navigate('/licenses')}
                className="text-xs px-3 py-2 rounded-lg bg-surface-700 hover:bg-surface-600 text-surface-200"
              >
                {t('Licenses & notices')}
              </button>
            </div>

            <p className="text-surface-600 text-[11px] mb-2 font-mono break-all">
              {catalog?.manifest_path ?? ''}
            </p>

            {(catalog?.models ?? []).map((m: any) => (
              <div
                key={m.id}
                className="bg-surface-900/50 rounded-lg p-3 mb-2 border border-surface-700"
              >
                <div className="flex items-center justify-between gap-3">
                  <div className="min-w-0">
                    <p className="text-surface-200 text-sm font-medium">
                      {m.display_name}{' '}
                      <span className="text-surface-500 text-xs">v{m.version}</span>
                      {m.license && (
                        <span className="ml-2 text-[11px] px-1.5 py-0.5 rounded bg-surface-700 text-surface-300">
                          {m.license}
                        </span>
                      )}
                    </p>
                    <p className="text-surface-500 text-xs">
                      {formatBytes(m.total_size)} ·{' '}
                      {t(m.files.length === 1 ? '{n} file' : '{n} files', {
                        n: m.files.length,
                      })}
                      {m.installed ? t(' · installed') : ''}
                    </p>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <button
                      disabled={modelBusy === m.id || !m.has_urls}
                      onClick={() => handleDownloadModel(m.id)}
                      className="text-xs px-2.5 py-1.5 rounded-lg bg-primary-600 hover:bg-primary-500 disabled:opacity-40 text-white"
                      title={m.has_urls ? t('Download') : t('No download URL in manifest')}
                    >
                      {modelBusy === m.id
                        ? t('Working...')
                        : m.installed
                          ? t('Re-download')
                          : t('Download')}
                    </button>
                    <button
                      disabled={modelBusy === m.id}
                      onClick={() => handleVerifyModel(m.id)}
                      className="text-xs px-2.5 py-1.5 rounded-lg bg-surface-700 hover:bg-surface-600 disabled:opacity-40 text-surface-200"
                    >
                      {t('Verify')}
                    </button>
                    <button
                      disabled={modelBusy === m.id || !m.installed}
                      onClick={() => handleRemoveModel(m.id)}
                      className="text-xs px-2.5 py-1.5 rounded-lg bg-surface-700 hover:bg-red-500/30 disabled:opacity-40 text-surface-200"
                    >
                      {t('Remove')}
                    </button>
                  </div>
                </div>

                <div className="mt-2 space-y-1.5">
                  {m.files.map((f: any) => {
                    const p = progress[f.filename];
                    return (
                      <div key={f.filename}>
                        <div className="flex items-center justify-between text-[11px]">
                          <span className="text-surface-400 font-mono truncate">
                            {f.filename}
                          </span>
                          <span
                            className={
                              f.installed ? 'text-green-400' : 'text-surface-500'
                            }
                          >
                            {f.installed ? t('installed') : formatBytes(f.partial_bytes || 0)}
                          </span>
                        </div>
                        {p && p.status !== 'done' && (
                          <div className="mt-1">
                            <div className="h-1 bg-surface-700 rounded-full overflow-hidden">
                              <div
                                className={
                                  'h-full ' +
                                  (p.status === 'error'
                                    ? 'bg-red-500'
                                    : p.status === 'verifying'
                                      ? 'bg-yellow-500'
                                      : 'bg-primary-500')
                                }
                                style={{ width: `${p.percent || 0}%` }}
                              />
                            </div>
                            <p className="text-[10px] text-surface-500 mt-0.5">
                              {p.status}
                              {p.error ? `: ${p.error}` : ` ${p.percent || 0}%`}
                            </p>
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            ))}

            {catalog && (catalog.models ?? []).length === 0 && (
              <p className="text-surface-500 text-xs">
                {t(
                  'No downloadable models in the manifest. You can still import files manually below.',
                )}
              </p>
            )}
            {verifyMsg && <p className="text-xs text-surface-400 mt-2">{verifyMsg}</p>}
          </div>
          {modelInfo && (
            <div className="space-y-3">
              {modelInfo.runtime_state === 'disabled' && (
                <div className="bg-yellow-500/10 border border-yellow-500/30 rounded-lg p-3">
                  <p className="text-yellow-400 text-sm">
                    {t('This build has no AI runtime — thumbnails only')}
                  </p>
                  <p className="text-surface-400 text-xs mt-1">
                    {t('Rebuild with --features ai to enable local inference')}
                  </p>
                </div>
              )}
              {modelInfo.runtime_state === 'not_installed' && (
                <div className="bg-yellow-500/10 border border-yellow-500/30 rounded-lg p-3">
                  <p className="text-yellow-400 text-sm">
                    {t('AI models are not installed — keyword search only')}
                  </p>
                  <p className="text-surface-400 text-xs mt-1">
                    {t('Download or import the models below to enable semantic search')}
                  </p>
                </div>
              )}
              {modelInfo.runtime_state === 'error' && (
                <div className="bg-red-500/10 border border-red-500/30 rounded-lg p-3">
                  <p className="text-red-400 text-sm">
                    {t('AI runtime failed to start — keyword search only')}
                  </p>
                  <p className="text-surface-400 text-xs mt-1 font-mono break-all">
                    {modelInfo.runtime_error ?? t('Unknown error')}
                  </p>
                </div>
              )}
              <div className="bg-surface-900/50 rounded-lg p-3">
                <div className="flex items-center justify-between">
                  <div>
                    <p className="text-surface-300 text-sm">{t('Models Directory')}</p>
                    <p className="text-surface-500 text-xs font-mono break-all">
                      {modelInfo.model_dir}
                    </p>
                  </div>
                  <p
                    className={
                      modelInfo.models_available
                        ? 'text-green-400 text-sm'
                        : 'text-yellow-400 text-sm'
                    }
                  >
                    {modelInfo.models_available ? t('Ready') : t('Missing')}
                  </p>
                </div>
              </div>

              {(modelInfo.models ?? []).map((m: any) => (
                <div
                  key={m.model_id}
                  className="flex items-center justify-between bg-surface-900/50 rounded-lg p-3"
                >
                  <div className="min-w-0">
                    <p className="text-surface-300 text-sm truncate">{m.name}</p>
                    <p className="text-surface-500 text-xs font-mono truncate">
                      {m.filename} ·{' '}
                      {m.installed ? formatBytes(m.size_bytes) : t('not installed')}
                    </p>
                  </div>
                  <div className="flex items-center gap-2 ml-3">
                    <span
                      className={
                        m.installed
                          ? 'text-green-400 text-xs'
                          : 'text-yellow-400 text-xs'
                      }
                    >
                      {m.installed ? t('OK') : t('Missing')}
                    </span>
                    <button
                      disabled={modelBusy === m.model_id}
                      onClick={() => handleImportModel(m.model_id)}
                      className="text-xs px-2.5 py-1.5 rounded-lg bg-surface-700 hover:bg-surface-600 disabled:opacity-50 text-surface-200"
                    >
                      {modelBusy === m.model_id ? t('Importing...') : t('Import...')}
                    </button>
                  </div>
                </div>
              ))}

              <div className="flex items-center justify-between bg-surface-900/50 rounded-lg p-3">
                <div>
                  <p className="text-surface-300 text-sm">{t('Tokenizer')}</p>
                  <p className="text-surface-500 text-xs font-mono">tokenizer.json</p>
                </div>
                <div className="flex items-center gap-2">
                  <span
                    className={
                      modelInfo.tokenizer_installed
                        ? 'text-green-400 text-xs'
                        : 'text-yellow-400 text-xs'
                    }
                  >
                    {modelInfo.tokenizer_installed ? t('OK') : t('Missing')}
                  </span>
                  <button
                    disabled={modelBusy === 'tokenizer'}
                    onClick={handleImportTokenizer}
                    className="text-xs px-2.5 py-1.5 rounded-lg bg-surface-700 hover:bg-surface-600 disabled:opacity-50 text-surface-200"
                  >
                    {modelBusy === 'tokenizer' ? t('Importing...') : t('Import...')}
                  </button>
                </div>
              </div>

              {modelMsg && <p className="text-xs text-surface-400">{modelMsg}</p>}

              {modelInfo.missing_models?.length > 0 && (
                <div className="bg-yellow-500/10 border border-yellow-500/30 rounded-lg p-3">
                  <p className="text-yellow-400 text-sm mb-2">
                    {t('Without these files, search falls back to keywords and metadata:')}
                  </p>
                  <ul className="space-y-1">
                    {modelInfo.missing_models.map((m: string, i: number) => (
                      <li key={i} className="text-surface-400 text-xs">
                        - {m}
                      </li>
                    ))}
                  </ul>
                </div>
              )}
            </div>
          )}
          {!modelInfo && <p className="text-surface-500 text-sm">{t('Loading...')}</p>}
        </section>

        {/* Storage Stats */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-4">{t('Library Stats')}</h2>
          {stats && (
            <div className="grid grid-cols-3 gap-4">
              <StatCard label={t('Total Assets')} value={stats.asset_count} />
              <StatCard label={t('Photos')} value={stats.photo_count} />
              <StatCard label={t('Videos')} value={stats.video_count} />
              <StatCard label={t('Indexed')} value={stats.indexed_count} accent />
              <StatCard label={t('Sources')} value={stats.source_count} />
              <StatCard
                label={t('Coverage')}
                value={`${stats.asset_count > 0 ? Math.round((stats.indexed_count / stats.asset_count) * 100) : 0}%`}
                accent
              />
            </div>
          )}
        </section>

        {/* Storage (privacy & cache paths) */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <div className="flex items-start justify-between mb-4">
            <div>
              <h2 className="text-white font-semibold">{t('Storage & Privacy')}</h2>
              <p className="text-surface-500 text-xs mt-0.5">
                {t(
                  'Everything MediaMind AI stores lives under this folder. You can safely delete orphaned thumbnails / vectors from here.',
                )}
              </p>
            </div>
            <div className="flex gap-2">
              <button
                onClick={() => refreshStorage()}
                className="text-xs px-2.5 py-1.5 rounded-lg bg-surface-700 hover:bg-surface-600 text-surface-200"
              >
                {t('Refresh')}
              </button>
              <button
                onClick={handleCleanup}
                disabled={cleanupBusy}
                className="text-xs px-2.5 py-1.5 rounded-lg bg-yellow-500/15 text-yellow-300 hover:bg-yellow-500/25 disabled:opacity-50"
                title={t(
                  'Deletes cache files and DB rows whose asset no longer exists on disk',
                )}
              >
                {cleanupBusy ? t('Cleaning…') : t('Clean orphaned data')}
              </button>
            </div>
          </div>

          {storage ? (
            <div className="space-y-2 text-xs">
              <StorageRow
                label={t('Data folder')}
                path={storage.data_dir}
                size={null}
              />
              <StorageRow
                label={t('SQLite database')}
                path={storage.db_path}
                size={storage.db_size_bytes}
              />
              <StorageRow
                label={t('Thumbnail cache')}
                path={storage.thumbnails_dir}
                size={storage.thumbnails_size_bytes}
              />
              <StorageRow
                label={t('AI models')}
                path={storage.models_dir}
                size={storage.models_size_bytes}
              />
              <StorageRow
                label={t('Config file')}
                path={storage.config_path}
                size={null}
              />
            </div>
          ) : (
            <p className="text-surface-500 text-sm">{t('Loading storage paths…')}</p>
          )}

          {cleanupMsg && (
            <p className="mt-3 text-xs text-green-400">{cleanupMsg}</p>
          )}
          <p className="text-xs text-surface-600 mt-3">
            {t(
              'No media files are ever deleted by MediaMind. AI embeddings, thumbnails, and subtitles can be re-generated from the originals at any time.',
            )}
          </p>
        </section>

        {/* Quick action when model just installed: one-click start indexing */}
        {modelInfo?.models_available && !modelMsg.includes('already loaded') && (
          <section className="bg-primary-500/10 border border-primary-500/30 rounded-xl p-4 flex items-center justify-between">
            <div>
              <p className="text-primary-300 font-medium text-sm">
                {t('✨ AI model is installed')}
              </p>
              <p className="text-surface-400 text-xs mt-0.5">
                {t(
                  'MediaMind can now run semantic search. Start indexing to generate vectors for your library.',
                )}
              </p>
            </div>
            <button
              onClick={async () => {
                try {
                  const n = await startIndexing();
                  setVerifyMsg(t('Queued {n} tasks for indexing.', { n }));
                } catch (e: any) {
                  setVerifyMsg(t('Failed: {err}', { err: errText(e) }));
                }
              }}
              className="bg-primary-600 hover:bg-primary-500 text-white px-4 py-2 rounded-lg text-sm font-medium"
            >
              {t('Start indexing')}
            </button>
          </section>
        )}

        {/* Language */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-1">{t('settings.language')}</h2>
          <p className="text-surface-500 text-xs mb-4">{t('settings.languageHint')}</p>
          <div className="flex gap-2">
            {(['zh', 'en'] as const).map((lang) => (
              <button
                key={lang}
                onClick={() => setLanguage(lang)}
                className={
                  'px-4 py-2 rounded-lg text-sm border transition-colors ' +
                  (language === lang
                    ? 'bg-primary-500/20 text-primary-300 border-primary-500/40'
                    : 'bg-surface-900 text-surface-400 border-surface-700 hover:text-surface-200')
                }
              >
                {lang === 'zh' ? '中文' : 'English'}
              </button>
            ))}
          </div>
        </section>

        {/* Default opening programs */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-1">{t('settings.defaultOpeners')}</h2>
          <p className="text-surface-500 text-xs mb-4">
            {t('settings.defaultOpenersHint')}
          </p>

          <label className="flex items-start justify-between gap-4 mb-4 p-3 bg-surface-900 rounded-lg border border-surface-700 cursor-pointer">
            <div>
              <p className="text-sm text-surface-200">{t('settings.openOnClick')}</p>
              <p className="text-xs text-surface-500">{t('settings.openOnClickHint')}</p>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={openExternallyOnClick}
              onClick={() => setOpenExternallyOnClick(!openExternallyOnClick)}
              className={
                'relative shrink-0 w-11 h-6 rounded-full transition-colors ' +
                (openExternallyOnClick ? 'bg-primary-600' : 'bg-surface-700')
              }
            >
              <span
                className={
                  'absolute top-0.5 left-0.5 w-5 h-5 rounded-full bg-white transition-transform ' +
                  (openExternallyOnClick ? 'translate-x-5' : '')
                }
              />
            </button>
          </label>

          <div className="space-y-3">
            {[
              { label: t('settings.openImagesWith'), value: imageOpener, set: setImageOpener },
              { label: t('settings.openVideosWith'), value: videoOpener, set: setVideoOpener },
            ].map((row) => (
              <div key={row.label} className="flex items-center gap-3">
                <span className="text-sm text-surface-300 w-40 shrink-0">{row.label}</span>
                <input
                  type="text"
                  value={row.value}
                  onChange={(e) => row.set(e.target.value)}
                  placeholder={t('common.systemDefault')}
                  className="flex-1 bg-surface-900 border border-surface-700 focus:border-primary-500 rounded-lg px-3 py-2 text-sm text-white outline-none"
                />
                <button
                  onClick={() => browseOpener(row.set)}
                  className="bg-surface-700 hover:bg-surface-600 text-surface-200 text-sm px-3 py-2 rounded-lg"
                >
                  {t('common.browse')}
                </button>
                <button
                  onClick={() => row.set('')}
                  disabled={!row.value}
                  className="text-surface-500 hover:text-white text-sm px-2 disabled:opacity-40"
                  title={t('common.systemDefault')}
                >
                  {t('common.reset')}
                </button>
              </div>
            ))}
          </div>
        </section>

        {/* Privacy */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-4">{t('settings.privacy')}</h2>
          <p className="text-surface-400 text-sm leading-relaxed">
            {t('settings.privacyBody')}
          </p>
        </section>
      </div>
    </div>
  );
};

const StatCard: React.FC<{ label: string; value: any; accent?: boolean }> = ({ label, value, accent }) => (
  <div className={'rounded-lg p-4 ' + (accent ? 'bg-primary-500/10 border border-primary-500/30' : 'bg-surface-900/50')}>
    <p className="text-xs text-surface-500 mb-1">{label}</p>
    <p className={'text-xl font-semibold ' + (accent ? 'text-primary-400' : 'text-white')}>
      {typeof value === 'number' ? value.toLocaleString() : value}
    </p>
  </div>
);

const StorageRow: React.FC<{ label: string; path: string; size: number | null }> = ({
  label,
  path,
  size,
}) => {
  const t = useT();
  const [copied, setCopied] = React.useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(path);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {}
  };
  return (
    <div className="flex items-center gap-3 bg-surface-900/50 rounded-lg px-3 py-2">
      <span className="text-surface-400 w-28 shrink-0">{label}</span>
      <span
        className="font-mono text-surface-300 flex-1 truncate cursor-pointer hover:text-white"
        onClick={copy}
        title={t('Click to copy full path')}
      >
        {path}
      </span>
      {size != null && (
        <span className="text-surface-500 shrink-0">{formatBytes(size)}</span>
      )}
      {copied && <span className="text-green-400 shrink-0">{t('copied')}</span>}
    </div>
  );
};

function formatBytes(bytes: number | null): string {
  if (!bytes) return 'Unknown size';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let size = bytes;
  let i = 0;
  while (size >= 1024 && i < units.length - 1) {
    size /= 1024;
    i++;
  }
  return i === 0 ? `${size} B` : `${size.toFixed(1)} ${units[i]}`;
}

function formatShortDate(ts: number | null): string {
  if (!ts) return 'Unknown date';
  try {
    return new Date(ts * 1000).toLocaleDateString();
  } catch {
    return 'Unknown date';
  }
}

/**
 * Open a media file with the user-configured program for its type, or the OS
 * default when none is set. Used by the grid card body click.
 */
/**
 * Card click behaviour. With "Open files when clicked" enabled the file opens
 * in the configured program; otherwise the detail panel is shown.
 */
function handleAssetActivate(asset: MediaAsset) {
  if (useSettingsStore.getState().openExternallyOnClick) {
    void openAssetExternally(asset);
  } else if (asset.id) {
    useUIStore.getState().openAssetDetail(asset.id);
  }
}

async function openAssetExternally(asset: MediaAsset) {
  if (!asset.id) return;
  try {
    const path = await getAssetPath(asset.id);
    const settings = useSettingsStore.getState();
    const program =
      asset.media_type === 'video' ? settings.videoOpener : settings.imageOpener;
    await openPathWith(path, program || null);
  } catch (err) {
    console.error('Failed to open file:', err);
  }
}

// People (clustered faces) page
const PEOPLE_PAGE_SIZE = 40;

const PeoplePage: React.FC = () => {
  const t = useT();
  const navigate = useNavigate();
  const [stats, setStats] = useState<FaceStats | null>(null);
  const [people, setPeople] = useState<PersonSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [limit, setLimit] = useState(PEOPLE_PAGE_SIZE);
  const [progress, setProgress] = useState<{
    phase: string;
    progress: number;
    current_file: string | null;
  } | null>(null);
  const [error, setError] = useState('');
  const [editingId, setEditingId] = useState<number | null>(null);
  const [draftName, setDraftName] = useState('');
  const [sorting, setSorting] = useState(false);
  const skipRenameRef = useRef(false);

  const refresh = useCallback(async () => {
    const [nextStats, nextPeople] = await Promise.all([
      getFaceStats(),
      listPeople(limit, 0),
    ]);
    setStats(nextStats);
    setPeople(nextPeople);
  }, [limit]);

  useEffect(() => {
    refresh()
      .catch(() => {})
      .finally(() => setLoading(false));
  }, [refresh]);

  useEffect(() => {
    const onProgress = listen<any>('face-progress', (e) => setProgress(e.payload));
    const onCompleted = listen('face-completed', () => {
      setProgress(null);
      refresh().catch(() => {});
    });
    return () => {
      onProgress.then((f) => f());
      onCompleted.then((f) => f());
    };
  }, [refresh]);

  const analyzing =
    (stats?.queued ?? 0) > 0 || (stats?.clustering ?? false) || progress !== null;

  // Resume face tasks left pending by a previous session: opening the page is
  // enough, no extra click required.
  useEffect(() => {
    let cancelled = false;
    getFaceStats()
      .then((s) => {
        if (!cancelled && s.queued > 0) {
          return startFaceAnalysis(false).catch(() => undefined);
        }
        return undefined;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);

  // Poll while work is in flight so the grid appears even if an event is
  // missed, and so progress is never stuck at whatever the last event said.
  useEffect(() => {
    if (!analyzing) return;
    const timer = setInterval(() => {
      refresh().catch(() => {});
    }, 2500);
    return () => clearInterval(timer);
  }, [analyzing, refresh]);

  const handleStart = async (force: boolean) => {
    setBusy(true);
    setError('');
    try {
      await startFaceAnalysis(force);
      await refresh();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  const handleRecluster = async () => {
    setBusy(true);
    setError('');
    try {
      await reclusterFaces();
      await refresh();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  const startRename = (person: PersonSummary) => {
    skipRenameRef.current = false;
    setEditingId(person.id);
    setDraftName(person.name ?? '');
  };

  const commitRename = async (personId: number, value: string) => {
    const name = value.trim();
    try {
      await renamePerson(personId, name);
      setPeople((prev) => prev.map((p) => (p.id === personId ? { ...p, name: name || null } : p)));
    } catch (e) {
      setError(errText(e));
    } finally {
      setEditingId(null);
    }
  };

  const handleMove = async (personId: number, direction: 'up' | 'down') => {
    if (sorting) return;
    setSorting(true);
    setError('');
    try {
      await movePerson(personId, direction);
      await refresh();
    } catch (e) {
      setError(errText(e));
    } finally {
      setSorting(false);
    }
  };

  return (
    <div className="page-shell">
      <div className="flex flex-wrap items-center gap-3 mb-5">
        <h1 className="page-title">{t('People')}</h1>
        {stats && (
          <span className="text-surface-500 text-sm">
            {t('Analyzed {faces} faces · {people} people', {
              faces: stats.total_faces,
              people: stats.person_count,
            })}
          </span>
        )}
        <div className="flex-1" />
        <button
          onClick={() => handleStart(false)}
          disabled={busy || !stats?.model_available || (stats?.queued ?? 0) > 0}
          className="px-3 py-1.5 rounded-lg text-sm bg-primary-600 text-white disabled:bg-surface-800 disabled:text-surface-500"
        >
          {(stats?.queued ?? 0) > 0 ? t('Analyzing…') : t('Start analysis')}
        </button>
        <button
          onClick={() => handleStart(true)}
          disabled={busy || !stats?.model_available}
          className="px-3 py-1.5 rounded-lg text-sm bg-surface-800 text-surface-300 hover:text-white disabled:text-surface-500"
        >
          {t('Re-analyze')}
        </button>
        <button
          onClick={handleRecluster}
          disabled={busy || (stats?.total_faces ?? 0) === 0}
          className="px-3 py-1.5 rounded-lg text-sm bg-surface-800 text-surface-300 hover:text-white disabled:text-surface-500"
        >
          {t('Re-cluster')}
        </button>
      </div>

      {error && (
        <div className="mb-4 rounded-lg border border-red-500/30 bg-red-500/10 px-4 py-3 text-sm text-red-300">
          {error}
        </div>
      )}

      {stats && !stats.model_available && (        <div className="mb-4 rounded-lg border border-amber-600/40 bg-amber-500/10 px-4 py-3 text-sm text-amber-300">
          {t('Face models are not installed. Download them in Settings › Models.')}
        </div>
      )}

      {stats && !stats.enabled && (
        <div className="mb-4 rounded-lg border border-surface-700 bg-surface-800/60 px-4 py-3 text-sm text-surface-300">
          {t('Face analysis is off. Enable it in Settings to scan your library.')}
        </div>
      )}

      {stats && (stats.pending > 0 || stats.failed > 0) && (
        <div className="mb-3 flex flex-wrap items-center gap-3 text-xs">
          {stats.pending > 0 && (
            <span className="text-surface-400">
              {t('{n} assets not analyzed yet', { n: stats.pending })}
            </span>
          )}
          {stats.failed > 0 && (
            <span className="text-red-400">
              {t('{n} assets failed. Retry them in the Task Center.', { n: stats.failed })}
            </span>
          )}
        </div>
      )}

      {(analyzing || progress) && (
        <div className="mb-5">
          <div className="flex items-center gap-2 text-xs text-surface-400 mb-1">
            <span>
              {progress?.phase === 'face_cluster'
                ? t('Clustering faces…')
                : t('Analyzing faces…')}
            </span>
            {progress?.current_file && (
              <span className="truncate max-w-[380px] text-surface-500">
                {progress.current_file}
              </span>
            )}
            {!progress && (
              <span className="text-surface-500">{t('Preparing…')}</span>
            )}
          </div>
          <div className="h-1.5 rounded-full bg-surface-800 overflow-hidden">
            {progress ? (
              <div
                className="h-full bg-primary-500 transition-all"
                style={{ width: `${Math.min(100, Math.max(2, progress.progress))}%` }}
              />
            ) : (
              <div className="h-full w-1/3 bg-primary-500 animate-pulse" />
            )}
          </div>
        </div>
      )}

      {loading ? (
        <div className="text-surface-500 text-sm">{t('Loading...')}</div>
      ) : people.length === 0 ? (
        <div className="text-center py-16 text-surface-500">
          {stats?.enabled
            ? t('No faces detected yet. Start analysis to scan your library.')
            : t('Face analysis is off. Enable it in Settings to scan your library.')}
        </div>
      ) : (
        <>
          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4">
            {people.map((person) => (
              <div key={person.id} className="group">
                <div className="relative aspect-square rounded-xl overflow-hidden bg-surface-800 border border-surface-700 group-hover:border-primary-500/60 transition-colors">
                  <button
                    onClick={() => navigate(`/people/${person.id}`)}
                    className="block w-full h-full"
                    title={person.name || t('Person {n}', { n: person.id })}
                  >
                    {person.cover_path ? (
                      <img
                        src={fileUrl(person.cover_path)}
                        alt={person.name ?? `person-${person.id}`}
                        className="w-full h-full object-cover"
                        loading="lazy"
                      />
                    ) : (
                      <div className="w-full h-full flex items-center justify-center text-surface-600 text-xs">
                        {t('No preview')}
                      </div>
                    )}
                  </button>
                  <div className="absolute top-1.5 right-1.5 flex flex-col gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                    <button
                      onClick={() => handleMove(person.id, 'up')}
                      disabled={sorting}
                      title={t('Move up')}
                      className="w-6 h-6 rounded-md bg-black/60 text-surface-200 hover:text-white flex items-center justify-center disabled:text-surface-500"
                    >
                      <svg className="w-3.5 h-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                        <path
                          strokeLinecap="round"
                          strokeLinejoin="round"
                          strokeWidth={2}
                          d="M5 15l7-7 7 7"
                        />
                      </svg>
                    </button>
                    <button
                      onClick={() => handleMove(person.id, 'down')}
                      disabled={sorting}
                      title={t('Move down')}
                      className="w-6 h-6 rounded-md bg-black/60 text-surface-200 hover:text-white flex items-center justify-center disabled:text-surface-500"
                    >
                      <svg className="w-3.5 h-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                        <path
                          strokeLinecap="round"
                          strokeLinejoin="round"
                          strokeWidth={2}
                          d="M19 9l-7 7-7-7"
                        />
                      </svg>
                    </button>
                  </div>
                </div>
                <div className="mt-2 flex items-center gap-1">
                  {editingId === person.id ? (
                    <input
                      type="text"
                      value={draftName}
                      autoFocus
                      placeholder={t('Person {n}', { n: person.id })}
                      onChange={(e) => setDraftName(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') {
                          e.currentTarget.blur();
                        } else if (e.key === 'Escape') {
                          skipRenameRef.current = true;
                          setEditingId(null);
                        }
                      }}
                      onBlur={() => {
                        if (skipRenameRef.current) {
                          skipRenameRef.current = false;
                          return;
                        }
                        commitRename(person.id, draftName);
                      }}
                      className="min-w-0 flex-1 bg-surface-900 border border-surface-700 rounded-md px-2 py-1 text-sm text-white outline-none focus:border-primary-500"
                    />
                  ) : (
                    <>
                      <button
                        onClick={() => navigate(`/people/${person.id}`)}
                        className="min-w-0 flex-1 text-left text-sm text-surface-200 truncate hover:text-white"
                      >
                        {person.name || t('Person {n}', { n: person.id })}
                      </button>
                      <button
                        onClick={() => startRename(person)}
                        title={t('Rename')}
                        className="p-1 shrink-0 text-surface-500 hover:text-white"
                      >
                        <svg className="w-3.5 h-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                          <path
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            strokeWidth={1.8}
                            d="M16.862 4.487l1.687-1.688a1.875 1.875 0 112.652 2.652L6.832 19.82a4.5 4.5 0 01-1.897 1.13l-2.685.8.8-2.685a4.5 4.5 0 011.13-1.897L16.862 4.487z"
                          />
                        </svg>
                      </button>
                    </>
                  )}
                  <span className="text-xs text-surface-500 shrink-0">{person.face_count}</span>
                </div>
              </div>
            ))}
          </div>
          {people.length >= limit && (
            <div className="mt-6 text-center">
              <button
                onClick={() => setLimit((n) => n + PEOPLE_PAGE_SIZE)}
                className="text-primary-400 hover:text-primary-300 text-sm"
              >
                {t('Load more')}
              </button>
            </div>
          )}
        </>
      )}
    </div>
  );
};

const PersonDetailPage: React.FC = () => {
  const t = useT();
  const { personId } = useParams();
  const id = Number(personId);
  const { openAssetDetail } = useUIStore();
  const [person, setPerson] = useState<PersonDetail | null>(null);
  const [assets, setAssets] = useState<MediaAsset[]>([]);
  const [offset, setOffset] = useState(0);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [editingName, setEditingName] = useState(false);
  const [draftName, setDraftName] = useState('');
  const skipNameRef = useRef(false);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    Promise.all([getPerson(id), getPersonAssets(id, PEOPLE_PAGE_SIZE, 0)])
      .then(([detail, list]) => {
        if (cancelled) return;
        setPerson(detail);
        setAssets(list);
        setOffset(list.length);
      })
      .catch(() => {})
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [id]);

  const loadMore = async () => {
    if (loadingMore) return;
    setLoadingMore(true);
    try {
      const next = await getPersonAssets(id, PEOPLE_PAGE_SIZE, offset);
      setAssets((prev) => [...prev, ...next]);
      setOffset((n) => n + next.length);
    } finally {
      setLoadingMore(false);
    }
  };

  const commitName = async () => {
    if (!editingName) return;
    const value = draftName.trim();
    try {
      await renamePerson(id, value);
      setPerson((prev) => (prev ? { ...prev, name: value || null } : prev));
    } finally {
      setEditingName(false);
    }
  };

  return (
    <div className="page-shell">
      <div className="flex items-center gap-3 mb-5">
        <Link to="/people" className="text-sm text-surface-400 hover:text-white">
          ← {t('Back to people')}
        </Link>
        {editingName ? (
          <input
            type="text"
            value={draftName}
            autoFocus
            placeholder={t('Person {n}', { n: id })}
            onChange={(e) => setDraftName(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.currentTarget.blur();
              } else if (e.key === 'Escape') {
                skipNameRef.current = true;
                setEditingName(false);
              }
            }}
            onBlur={() => {
              if (skipNameRef.current) {
                skipNameRef.current = false;
                return;
              }
              commitName();
            }}
            className="ml-2 w-64 bg-surface-900 border border-surface-700 rounded-lg px-3 py-1 page-title outline-none focus:border-primary-500"
          />
        ) : (
          <>
            <h1 className="page-title ml-2">
              {person?.name || t('Person {n}', { n: id })}
            </h1>
            {person && (
              <button
                onClick={() => {
                  skipNameRef.current = false;
                  setDraftName(person.name ?? '');
                  setEditingName(true);
                }}
                title={t('Rename')}
                className="p-1 text-surface-500 hover:text-white"
              >
                <svg className="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={1.8}
                    d="M16.862 4.487l1.687-1.688a1.875 1.875 0 112.652 2.652L6.832 19.82a4.5 4.5 0 01-1.897 1.13l-2.685.8.8-2.685a4.5 4.5 0 011.13-1.897L16.862 4.487z"
                  />
                </svg>
              </button>
            )}
          </>
        )}
        {person && (
          <span className="text-surface-500 text-sm">
            {t('{assets} assets · {faces} faces', {
              assets: person.asset_count,
              faces: person.face_count,
            })}
          </span>
        )}
      </div>

      <MediaGrid
        assets={assets}
        loading={loading}
        onAssetClick={handleAssetActivate}
        onAssetInfo={(a) => a.id && openAssetDetail(a.id)}
      />

      {assets.length > 0 && assets.length % PEOPLE_PAGE_SIZE === 0 && (
        <div className="mt-6 text-center">
          <button
            onClick={loadMore}
            disabled={loadingMore}
            className="text-primary-400 hover:text-primary-300 text-sm disabled:text-surface-500"
          >
            {loadingMore ? t('Loading...') : t('Load more')}
          </button>
        </div>
      )}
    </div>
  );
};

// Main App
const App: React.FC = () => {
  return (
    <BrowserRouter>
      <AppLayout>
        <Routes>
          <Route path="/" element={<AllMediaPage />} />
          <Route path="/search" element={<SearchPage />} />
          <Route path="/timeline" element={<TimelinePage />} />
          <Route path="/favorites" element={<FavoritesPage />} />
          <Route path="/collections" element={<CollectionsPage />} />
          <Route path="/collections/smart/:smartCollectionId" element={<SmartCollectionDetailPage />} />
          <Route path="/collections/:collectionId" element={<CollectionDetailPage />} />
          <Route path="/people" element={<PeoplePage />} />
          <Route path="/people/:personId" element={<PersonDetailPage />} />
          <Route path="/duplicates" element={<DuplicatesPage />} />
          <Route path="/sources" element={<SourcesPage />} />
          <Route path="/tasks" element={<TaskCenterPage />} />
          <Route path="/settings" element={<SettingsPage />} />
          <Route path="/licenses" element={<LicensesPage />} />
        </Routes>
      </AppLayout>
    </BrowserRouter>
  );
};

export default App;
