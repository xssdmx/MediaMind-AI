// Zustand Stores for MediaMind AI State Management
import { create } from 'zustand';
import { MediaSourceInfo, MediaAsset, DbStats, IndexProgress, CollectionWithCount, SearchResult, AppliedSearchFilter } from '../types';
import { toggleFavorite, setFavorites as setFavoritesApi } from '../api';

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
    sourceId: string | null;
    folder: string | null;
    sortBy: string;
    sortOrder: 'asc' | 'desc';
    favoriteOnly: boolean;
    offlineOnly: boolean;
    hasFace: boolean;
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
    sourceId: null,
    folder: null,
    sortBy: 'captured',
    sortOrder: 'desc',
    favoriteOnly: false,
    offlineOnly: false,
    hasFace: false,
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
  usedSemantic: boolean;
  /** Minimum hybrid score (0-1); higher = stricter matching. */
  minScore: number;
  /** Restrict results to one media type. */
  mediaFilter: 'all' | 'photo' | 'video';
  /** Filters the backend recognised in the last query, shown as chips. */
  appliedFilters: AppliedSearchFilter[];
  setQuery: (query: string) => void;
  setResults: (results: SearchResult[]) => void;
  setUsedSemantic: (used: boolean) => void;
  setLoading: (loading: boolean) => void;
  setMinScore: (score: number) => void;
  setMediaFilter: (filter: 'all' | 'photo' | 'video') => void;
  setAppliedFilters: (filters: AppliedSearchFilter[]) => void;
  submitSearch: () => void;
  clearResults: () => void;
}

export const useSearchStore = create<SearchState>((set) => ({
  query: '',
  results: [],
  loading: false,
  submitted: false,
  usedSemantic: true,
  minScore: 0.2,
  mediaFilter: 'all',
  appliedFilters: [],
  setQuery: (query) => set({ query }),
  setResults: (results) => set({ results, submitted: true }),
  setUsedSemantic: (usedSemantic) => set({ usedSemantic }),
  setLoading: (loading) => set({ loading }),
  setMinScore: (minScore) => set({ minScore }),
  setMediaFilter: (mediaFilter) => set({ mediaFilter }),
  setAppliedFilters: (appliedFilters) => set({ appliedFilters }),
  submitSearch: () => set((state) => ({ submitted: state.query.trim() !== '' })),
  clearResults: () =>
    set({ results: [], query: '', submitted: false, usedSemantic: true, appliedFilters: [] }),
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

/**
 * Global favorite state.
 *
 * Favorites live in the backend (SQLite), but every grid / search / detail
 * surface must stay in sync, so the ids are mirrored here. Toggling is
 * optimistic: the local set updates immediately and is rolled back if the
 * backend call fails, which keeps rapid clicks from desyncing.
 */
interface FavoritesState {
  ids: number[];
  loaded: boolean;
  setIds: (ids: number[]) => void;
  isFavorite: (id: number) => boolean;
  toggleFavorite: (id: number) => Promise<void>;
  setFavorites: (ids: number[], favorite: boolean) => Promise<void>;
}

export const useFavoritesStore = create<FavoritesState>((set, get) => ({
  ids: [],
  loaded: false,
  setIds: (ids) => set({ ids, loaded: true }),
  isFavorite: (id) => get().ids.includes(id),
  toggleFavorite: async (id) => {
    const before = get().ids;
    const wasFav = before.includes(id);
    // Optimistic update.
    set({ ids: wasFav ? before.filter((x) => x !== id) : [...before, id] });
    try {
      const nowFav = await toggleFavorite(id);
      set((state) => ({
        ids: nowFav
          ? Array.from(new Set([...state.ids, id]))
          : state.ids.filter((x) => x !== id),
      }));
    } catch {
      // Roll back on failure.
      set({ ids: before });
      throw new Error('Failed to update favorite');
    }
  },
  setFavorites: async (ids, favorite) => {
    if (ids.length === 0) return;
    const before = get().ids;
    set({
      ids: favorite
        ? Array.from(new Set([...before, ...ids]))
        : before.filter((x) => !ids.includes(x)),
    });
    try {
      await setFavoritesApi(ids, favorite);
    } catch {
      set({ ids: before });
      throw new Error('Failed to update favorites');
    }
  },
}));

/**
 * Local UI preferences (persisted to localStorage).
 *
 * `imageOpener` / `videoOpener` are absolute paths to a program, or empty for
 * "system default". They control what happens when a media item is opened.
 */
interface SettingsState {
  imageOpener: string;
  videoOpener: string;
  /** When true, clicking a card opens the file; otherwise it opens details. */
  openExternallyOnClick: boolean;
  /** UI language, persisted locally. Defaults to Chinese. */
  language: 'zh' | 'en';
  setImageOpener: (v: string) => void;
  setVideoOpener: (v: string) => void;
  setOpenExternallyOnClick: (v: boolean) => void;
  setLanguage: (v: 'zh' | 'en') => void;
}

const readPref = (key: string) => {
  try {
    return localStorage.getItem(key) ?? '';
  } catch {
    return '';
  }
};
const writePref = (key: string, value: string) => {
  try {
    if (value) localStorage.setItem(key, value);
    else localStorage.removeItem(key);
  } catch {
    /* ignore */
  }
};

export const useSettingsStore = create<SettingsState>((set) => ({
  imageOpener: readPref('mm.imageOpener'),
  videoOpener: readPref('mm.videoOpener'),
  setImageOpener: (v) => {
    writePref('mm.imageOpener', v);
    set({ imageOpener: v });
  },
  setVideoOpener: (v) => {
    writePref('mm.videoOpener', v);
    set({ videoOpener: v });
  },
  openExternallyOnClick: readPref('mm.openExternallyOnClick') === 'true',
  language: readPref('mm.language') === 'en' ? 'en' : 'zh',
  setOpenExternallyOnClick: (openExternallyOnClick) => {
    writePref('mm.openExternallyOnClick', openExternallyOnClick ? 'true' : '');
    set({ openExternallyOnClick });
  },
  setLanguage: (language) => {
    writePref('mm.language', language);
    set({ language });
  },
}));

interface UIState {  stats: DbStats | null;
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
  sidebarCollapsed: readPref('mm.sidebarCollapsed') === 'true',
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
    set((state) => {
      const sidebarCollapsed = !state.sidebarCollapsed;
      writePref('mm.sidebarCollapsed', sidebarCollapsed ? 'true' : '');
      return { sidebarCollapsed };
    }),
}));
