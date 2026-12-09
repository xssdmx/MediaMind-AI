import React from 'react';
import { useEffect, useState, useCallback } from 'react';
import Sidebar from './components/Sidebar';
import SearchBar from './components/SearchBar';
import MediaGrid from './components/MediaGrid';
import MediaCard from './components/MediaCard';
import AssetDetail from './components/AssetDetail';
import AddSourceModal from './components/AddSourceModal';
import IndexingStatus from './components/IndexingStatus';
import { useSourcesStore, useAssetsStore, useUIStore, useSearchStore, useFavoritesStore } from './stores';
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
  listCollections,
  createCollection,
  getDuplicates,
  checkFfmpeg,
  getModelInfo,
  search,
  fileUrl,
} from './api';
import { MediaAsset } from './types';
import { BrowserRouter, Routes, Route } from 'react-router-dom';
import { listen } from '@tauri-apps/api/event';

// Layout component shared across pages
const AppLayout: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const { setSources } = useSourcesStore();
  const { setStats, showAddSource, showAssetDetail, selectedAssetId, selectedFrameTimestampMs } = useUIStore();
  const setFavoriteIds = useFavoritesStore((s) => s.setIds);
  const [selectedAssetInfo, setSelectedAssetInfo] = useState<{ asset: MediaAsset } | null>(null);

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

  // Refresh library data when a background scan finishes. Adding a source
  // triggers an async scan, so the source list / counts / grid are stale
  // until this event arrives.
  useEffect(() => {
    const unlisten = listen('scan-completed', async () => {
      try {
        const [sourcesData, statsData, assetsData] = await Promise.all([
          listSources(),
          getStats(),
          getAssets({ limit: 100, offset: 0 }),
        ]);
        setSources(sourcesData);
        setStats(statsData);
        useAssetsStore.getState().setAssets(assetsData);
      } catch (err) {
        console.error('Failed to refresh after scan:', err);
      }
    });
    return () => {
      unlisten.then((f) => f());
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
    <div className="flex h-screen bg-surface-950 text-white overflow-hidden">
      <Sidebar />
      <div className="flex-1 flex flex-col overflow-hidden">
        <IndexingStatus />
        <main className="flex-1 overflow-auto">{children}</main>
      </div>
      {showAssetDetail && selectedAssetInfo && (
        <AssetDetail asset={selectedAssetInfo.asset} startTimeMs={selectedFrameTimestampMs} />
      )}
      {showAddSource && <AddSourceModal />}
    </div>
  );
};

// All Media page (home)
const PAGE_SIZE = 100;

const AllMediaPage: React.FC = () => {
  const { assets, setAssets, appendAssets, loading, setLoading, filter, setFilter } = useAssetsStore();
  const { openAssetDetail } = useUIStore();
  const { query, results } = useSearchStore();
  const [total, setTotal] = useState(0);
  const [hasMore, setHasMore] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const isSearching = query.trim().length > 0;
  const displayedAssets: MediaAsset[] = isSearching
    ? results.map((r) => r.asset!).filter(Boolean)
    : assets;

  const loadFirstPage = useCallback(async () => {
    setLoading(true);
    try {
      const mediaType = filter.mediaType ?? undefined;
      const [data, count] = await Promise.all([
        getAssets({ mediaType, limit: PAGE_SIZE, offset: 0 }),
        getAssetCount(undefined, mediaType),
      ]);
      setAssets(data);
      setTotal(count);
      setHasMore(data.length < count);
    } finally {
      setLoading(false);
    }
  }, [filter.mediaType, setAssets, setLoading]);

  useEffect(() => {
    loadFirstPage();
  }, [loadFirstPage]);

  const loadMore = async () => {
    if (loadingMore || !hasMore) return;
    setLoadingMore(true);
    try {
      const mediaType = filter.mediaType ?? undefined;
      const data = await getAssets({ mediaType, limit: PAGE_SIZE, offset: assets.length });
      appendAssets(data);
      setHasMore(assets.length + data.length < total);
    } finally {
      setLoadingMore(false);
    }
  };

  const filterTabs: { label: string; value: string | null }[] = [
    { label: 'All', value: null },
    { label: 'Photos', value: 'photo' },
    { label: 'Videos', value: 'video' },
  ];

  return (
    <div className="p-6">
      <div className="flex items-center justify-between mb-4">
        <div>
          <h1 className="text-2xl font-semibold text-white">All Media</h1>
          <p className="text-surface-500 text-sm">
            {isSearching
              ? `${displayedAssets.length} search results`
              : `${assets.length} of ${total} items`}
          </p>
        </div>
        <SearchBar />
      </div>

      {!isSearching && (
        <div className="flex items-center gap-2 mb-5">
          {filterTabs.map((tab) => (
            <button
              key={tab.label}
              onClick={() => setFilter({ mediaType: tab.value })}
              className={
                'px-3 py-1.5 rounded-lg text-sm transition-colors ' +
                (filter.mediaType === tab.value
                  ? 'bg-primary-600 text-white'
                  : 'bg-surface-800 text-surface-400 hover:text-white')
              }
            >
              {tab.label}
            </button>
          ))}
        </div>
      )}

      <MediaGrid
        assets={displayedAssets}
        loading={loading}
        onAssetClick={(a) => {
          if (!a.id) return;
          const hit = results.find((r) => r.asset?.id === a.id);
          openAssetDetail(a.id, hit?.frame_timestamp_ms ?? null);
        }}
        emptyMessage={isSearching ? 'No media matches your search.' : undefined}
      />

      {!isSearching && hasMore && displayedAssets.length > 0 && (
        <div className="flex justify-center mt-6">
          <button
            onClick={loadMore}
            disabled={loadingMore}
            className="bg-surface-800 hover:bg-surface-700 disabled:opacity-60 text-white px-6 py-2.5 rounded-lg font-medium transition-colors"
          >
            {loadingMore ? 'Loading...' : 'Load more'}
          </button>
        </div>
      )}
    </div>
  );
};

// Search page
const SearchPage: React.FC = () => {
  const { query, results, loading, setLoading, setResults } = useSearchStore();
  const { openAssetDetail } = useUIStore();

  const handleSearch = async (text: string) => {
    if (!text.trim()) {
      setResults([]);
      return;
    }
    setLoading(true);
    try {
      const response = await search({ text, limit: 50 });
      setResults(response.results.filter((r) => r.asset));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="p-6">
      <div className="max-w-4xl mx-auto">
        <div className="text-center mb-8">
          <h1 className="text-3xl font-bold text-white mb-2">AI Search</h1>
          <p className="text-surface-500">
            Describe what you want to find. MediaMind AI searches using natural language.
          </p>
        </div>
        <div className="max-w-3xl mx-auto mb-8">
          <SearchBar variant="hero" />
        </div>

        {query && (
          <div className="mb-4">
            <p className="text-surface-400 text-sm">
              {loading
                ? 'Searching...'
                : `${results.length} result${results.length !== 1 ? 's' : ''} for "${query}"`}
            </p>
          </div>
        )}

        <MediaGrid
          assets={results.map((r) => r.asset!).filter(Boolean)}
          loading={loading}
          onAssetClick={(a) => {
            if (!a.id) return;
            const hit = results.find((r) => r.asset?.id === a.id);
            openAssetDetail(a.id, hit?.frame_timestamp_ms ?? null);
          }}
          emptyMessage="Try searching for something like 'sunset at the beach' or 'photos from 2023'"
        />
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
const TimelinePage: React.FC = () => {
  const [timeline, setTimeline] = useState<any[]>([]);
  const [loading, setLoading] = useState(true);
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const { openAssetDetail } = useUIStore();

  useEffect(() => {
    (async () => {
      setLoading(true);
      try {
        const groups = await getTimeline(undefined, 2000);
        setTimeline(groups);
      } finally {
        setLoading(false);
      }
    })();
  }, []);

  return (
    <div className="p-6">
      <h1 className="text-2xl font-semibold text-white mb-6">Timeline</h1>
      {loading ? (
        <div className="text-surface-500 text-sm">Loading timeline...</div>
      ) : (
        <div className="space-y-8">
          {timeline.map((group) => (
            <div key={group.date}>
              <div className="flex items-center gap-3 mb-4 pb-2 border-b border-surface-800">
                <h2 className="text-lg font-semibold text-white">{group.date}</h2>
                <span className="text-xs text-surface-500">{group.count} items</span>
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
                    +{group.asset_ids.length - 12} more
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};

const TimelineThumb: React.FC<{ assetId: number; onClick: () => void }> = ({ assetId, onClick }) => {
  const [asset, setAsset] = useState<MediaAsset | null>(null);
  const [originalPath, setOriginalPath] = useState('');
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

  const previewPath = asset.thumbnail_path || originalPath;

  return (
    <div onClick={onClick} className="aspect-square rounded-lg overflow-hidden bg-surface-800 cursor-pointer hover:ring-2 hover:ring-primary-500 transition-all">
      {previewPath ? (
        <img src={fileUrl(previewPath)} alt="" className="w-full h-full object-cover" />
      ) : null}
    </div>
  );
};

// Favorites page
const FavoritesPage: React.FC = () => {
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
    <div className="p-6">
      <h1 className="text-2xl font-semibold text-white mb-6">Favorites</h1>
      <MediaGrid
        assets={assets}
        loading={loading}
        onAssetClick={(a) => a.id && openAssetDetail(a.id)}
        emptyMessage="No favorites yet. Click the heart icon on any item to add it here."
      />
    </div>
  );
};

// Collections page
const CollectionsPage: React.FC = () => {
  const [collections, setCollections] = useState<any[]>([]);
  const [showCreate, setShowCreate] = useState(false);
  const [newName, setNewName] = useState('');

  const refresh = async () => {
    const list = await listCollections();
    setCollections(list);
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

  return (
    <div className="p-6">
      <div className="flex items-center justify-between mb-6">
        <h1 className="text-2xl font-semibold text-white">Collections</h1>
        <button
          onClick={() => setShowCreate(true)}
          className="bg-primary-600 hover:bg-primary-500 text-white px-4 py-2 rounded-lg font-medium transition-colors"
        >
          + New Collection
        </button>
      </div>

      {showCreate && (
        <div className="bg-surface-800 border border-surface-700 rounded-lg p-4 mb-6 flex gap-3">
          <input
            type="text"
            value={newName}
            onChange={(e) => setNewName(e.target.value)}
            placeholder="Collection name"
            className="flex-1 bg-surface-900 border border-surface-700 rounded-lg px-4 py-2 text-white outline-none"
            autoFocus
            onKeyDown={(e) => e.key === 'Enter' && handleCreate()}
          />
          <button
            onClick={handleCreate}
            className="bg-primary-600 hover:bg-primary-500 text-white px-4 py-2 rounded-lg"
          >
            Create
          </button>
          <button
            onClick={() => setShowCreate(false)}
            className="text-surface-400 hover:text-white px-4 py-2"
          >
            Cancel
          </button>
        </div>
      )}

      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {collections.map((c) => (
          <div
            key={c.collection.id}
            className="bg-surface-800 rounded-xl p-5 border border-surface-700 hover:border-primary-500 transition-colors cursor-pointer"
          >
            <h3 className="text-white font-semibold text-lg mb-1">{c.collection.name}</h3>
            <p className="text-surface-500 text-sm">{c.item_count} items</p>
            <p className="text-xs text-surface-600 mt-3">
              Created {new Date(c.collection.created_at * 1000).toLocaleDateString()}
            </p>
          </div>
        ))}
        {collections.length === 0 && (
          <div className="col-span-full text-center py-16 text-surface-500">
            No collections yet. Create one to organize your media.
          </div>
        )}
      </div>
    </div>
  );
};

// Duplicates page
const DuplicatesPage: React.FC = () => {
  const [groups, setGroups] = useState<MediaAsset[][]>([]);
  const [loading, setLoading] = useState(true);
  const { openAssetDetail } = useUIStore();

  useEffect(() => {
    getDuplicates()
      .then(setGroups)
      .finally(() => setLoading(false));
  }, []);

  return (
    <div className="p-6">
      <h1 className="text-2xl font-semibold text-white mb-6">Duplicates</h1>
      {loading ? (
        <div className="text-surface-500 text-sm">Scanning for duplicates...</div>
      ) : groups.length === 0 ? (
        <div className="text-center py-16 text-surface-500">
          No exact duplicates found. Great!
        </div>
      ) : (
        <div className="space-y-8">
          <p className="text-surface-400 text-sm">
            Found {groups.length} group{groups.length !== 1 ? 's' : ''} of duplicate files.
            Original files are never automatically deleted.
          </p>
          {groups.map((group, idx) => (
            <div key={idx}>
              <h3 className="text-sm text-surface-500 mb-3">
                Group {idx + 1} ({group.length} copies)
              </h3>
              <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-3">
                {group.map((asset) => (
                  <MediaCard
                    key={asset.id}
                    asset={asset}
                    onClick={() => asset.id && openAssetDetail(asset.id)}
                    compact
                  />
                ))}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};

// Settings page
const SettingsPage: React.FC = () => {
  const [modelInfo, setModelInfo] = useState<any>(null);
  const [ffmpegOk, setFfmpegOk] = useState<boolean | null>(null);
  const [stats, setStats] = useState<any>(null);

  useEffect(() => {
    getModelInfo().then(setModelInfo).catch(() => {});
    checkFfmpeg().then(setFfmpegOk).catch(() => {});
    getStats().then(setStats).catch(() => {});
  }, []);

  return (
    <div className="p-6 max-w-3xl">
      <h1 className="text-2xl font-semibold text-white mb-6">Settings</h1>

      <div className="space-y-6">
        {/* System Info */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-4">System</h2>
          <div className="grid grid-cols-2 gap-4 text-sm">
            <div className="bg-surface-900/50 rounded-lg p-3">
              <p className="text-surface-500 text-xs mb-1">FFmpeg</p>
              <p className={ffmpegOk ? 'text-green-400' : 'text-yellow-400'}>
                {ffmpegOk === null ? 'Checking...' : ffmpegOk ? 'Available' : 'Not installed'}
              </p>
            </div>
            <div className="bg-surface-900/50 rounded-lg p-3">
              <p className="text-surface-500 text-xs mb-1">MediaMind AI</p>
              <p className="text-surface-300">v0.1.0</p>
            </div>
          </div>
        </section>

        {/* AI Models */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-4">AI Models</h2>
          {modelInfo && (
            <div className="space-y-3">
              <div className="bg-surface-900/50 rounded-lg p-3">
                <div className="flex items-center justify-between">
                  <div>
                    <p className="text-surface-300 text-sm">Models Directory</p>
                    <p className="text-surface-500 text-xs font-mono">{modelInfo.model_dir}</p>
                  </div>
                  <p className={modelInfo.models_available ? 'text-green-400 text-sm' : 'text-yellow-400 text-sm'}>
                    {modelInfo.models_available ? 'Ready' : 'Missing'}
                  </p>
                </div>
              </div>
              {modelInfo.missing_models?.length > 0 && (
                <div className="bg-yellow-500/10 border border-yellow-500/30 rounded-lg p-3">
                  <p className="text-yellow-400 text-sm mb-2">Missing models:</p>
                  <ul className="space-y-1">
                    {modelInfo.missing_models.map((m: string, i: number) => (
                      <li key={i} className="text-surface-400 text-xs">- {m}</li>
                    ))}
                  </ul>
                </div>
              )}
            </div>
          )}
          {!modelInfo && <p className="text-surface-500 text-sm">Loading...</p>}
        </section>

        {/* Storage Stats */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-4">Library Stats</h2>
          {stats && (
            <div className="grid grid-cols-3 gap-4">
              <StatCard label="Total Assets" value={stats.asset_count} />
              <StatCard label="Photos" value={stats.photo_count} />
              <StatCard label="Videos" value={stats.video_count} />
              <StatCard label="Indexed" value={stats.indexed_count} accent />
              <StatCard label="Sources" value={stats.source_count} />
              <StatCard
                label="Coverage"
                value={`${stats.asset_count > 0 ? Math.round((stats.indexed_count / stats.asset_count) * 100) : 0}%`}
                accent
              />
            </div>
          )}
        </section>

        {/* Privacy */}
        <section className="bg-surface-800 rounded-xl p-5 border border-surface-700">
          <h2 className="text-white font-semibold mb-4">Privacy</h2>
          <p className="text-surface-400 text-sm leading-relaxed">
            MediaMind AI runs entirely on your machine. Your photos, videos, and metadata are never uploaded to any server.
            AI models run locally using ONNX Runtime.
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
          <Route path="/duplicates" element={<DuplicatesPage />} />
          <Route path="/settings" element={<SettingsPage />} />
        </Routes>
      </AppLayout>
    </BrowserRouter>
  );
};

export default App;
