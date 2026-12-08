// Zustand Stores for MediaMind AI State Management
import { create } from 'zustand';
import { MediaSourceInfo, MediaAsset, DbStats, IndexProgress, CollectionWithCount, SearchResult } from '../types';

interface SourcesState {
  sources: MediaSourceInfo[];
  loading: boolean;
  selectedSourceId: string | null;
  setSources: (sources: MediaSourceInfo[]) => void;
  setLoading: (loading: boolean) => void;
  setSelected: (id: string | null) => void;
}

export const useSourcesStore = create<SourcesState>((set) => ({
  sources: [],
  loading: false,
  selectedSourceId: null,
  setSources: (sources) => set({ sources }),
  setLoading: (loading) => set({ loading }),
  setSelected: (id) => set({ selectedSourceId: id }),
}));

interface AssetsState {
  assets: MediaAsset[];
  loading: boolean;
  hasMore: boolean;
  offset: number;
  filter: {
    mediaType: string | null;
    favoriteOnly: boolean;
    offlineOnly: boolean;
  };
  setAssets: (assets: MediaAsset[]) => void;
  appendAssets: (assets: MediaAsset[]) => void;
  setLoading: (loading: boolean) => void;
  setFilter: (filter: Partial<AssetsState['filter']>) => void;
  reset: () => void;
}

export const useAssetsStore = create<AssetsState>((set) => ({
  assets: [],
  loading: false,
  hasMore: true,
  offset: 0,
  filter: {
    mediaType: null,
    favoriteOnly: false,
    offlineOnly: false,
  },
  setAssets: (assets) => set({ assets, offset: assets.length }),
  appendAssets: (assets) =>
    set((state) => ({
      assets: [...state.assets, ...assets],
      offset: state.offset + assets.length,
    })),
  setLoading: (loading) => set({ loading }),
  setFilter: (filter) =>
    set((state) => ({ filter: { ...state.filter, ...filter } })),
  reset: () =>
    set({
      assets: [],
      offset: 0,
      hasMore: true,
    }),
}));

interface SearchState {
  query: string;
  results: SearchResult[];
  loading: boolean;
  submitted: boolean;
  setQuery: (query: string) => void;
  setResults: (results: SearchResult[]) => void;
  setLoading: (loading: boolean) => void;
  submitSearch: () => void;
  clearResults: () => void;
}

export const useSearchStore = create<SearchState>((set) => ({
  query: '',
  results: [],
  loading: false,
  submitted: false,
  setQuery: (query) => set({ query }),
  setResults: (results) => set({ results, submitted: true }),
  setLoading: (loading) => set({ loading }),
  submitSearch: () => set((state) => ({ submitted: state.query.trim() !== '' })),
  clearResults: () => set({ results: [], query: '', submitted: false }),
}));

interface IndexingState {
  isRunning: boolean;
  progress: IndexProgress | null;
  setRunning: (running: boolean) => void;
  setProgress: (progress: IndexProgress | null) => void;
}

export const useIndexingStore = create<IndexingState>((set) => ({
  isRunning: false,
  progress: null,
  setRunning: (running) => set({ isRunning: running }),
  setProgress: (progress) => set({ progress }),
}));

interface UIState {
  stats: DbStats | null;
  collections: CollectionWithCount[];
  showAddSource: boolean;
  showAssetDetail: boolean;
  selectedAssetId: number | null;
  selectedFrameTimestampMs: number | null;
  sidebarCollapsed: boolean;
  setStats: (stats: DbStats | null) => void;
  setCollections: (collections: CollectionWithCount[]) => void;
  toggleAddSource: (show?: boolean) => void;
  openAssetDetail: (assetId: number, frameTimestampMs?: number | null) => void;
  closeAssetDetail: () => void;
  toggleSidebar: () => void;
}

export const useUIStore = create<UIState>((set) => ({
  stats: null,
  collections: [],
  showAddSource: false,
  showAssetDetail: false,
  selectedAssetId: null,
  selectedFrameTimestampMs: null,
  sidebarCollapsed: false,
  setStats: (stats) => set({ stats }),
  setCollections: (collections) => set({ collections }),
  toggleAddSource: (show) =>
    set((state) => ({ showAddSource: show ?? !state.showAddSource })),
  openAssetDetail: (assetId, frameTimestampMs = null) =>
    set({
      showAssetDetail: true,
      selectedAssetId: assetId,
      selectedFrameTimestampMs: frameTimestampMs,
    }),
  closeAssetDetail: () =>
    set({ showAssetDetail: false, selectedAssetId: null, selectedFrameTimestampMs: null }),
  toggleSidebar: () =>
    set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),
}));
