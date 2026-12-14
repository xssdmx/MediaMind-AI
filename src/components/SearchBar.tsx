import React from 'react';
import { Search, X, Loader2, Sparkles, History } from 'lucide-react';
import { useSearchStore, useSourcesStore } from '../stores';
import { useT } from '../i18n';
import {
  search,
  listSearchHistory,
  clearSearchHistory,
  deleteSearchHistory,
} from '../api';
import { AppliedSearchFilter, SearchHistoryEntry } from '../types';
import { useDebouncedCallback } from '../hooks/useDebounce';

const HISTORY_LIMIT = 10;

const SearchBar: React.FC<{ variant?: 'inline' | 'hero' }> = ({ variant = 'inline' }) => {
  const t = useT();
  const {
    query,
    setQuery,
    setResults,
    setUsedSemantic,
    setLoading,
    loading,
    minScore,
    setMinScore,
    mediaFilter,
    setMediaFilter,
    appliedFilters,
    setAppliedFilters,
  } = useSearchStore();
  const [suggestions, setSuggestions] = React.useState<string[]>([]);
  const [history, setHistory] = React.useState<SearchHistoryEntry[]>([]);
  const [showHistory, setShowHistory] = React.useState(false);
  const inputRef = React.useRef<HTMLInputElement>(null);

  const isHero = variant === 'hero';

  const performSearch = React.useCallback(
    // Auto-search while typing counts as a real search: it updates the result
    // grid, so it should also be remembered. Only incidental re-runs (folder
    // switch, strength/type toggles) skip recording.
    async (text: string, minOverride?: number, record = true) => {
      if (!text.trim()) {
        setResults([]);
        setUsedSemantic(true);
        setAppliedFilters([]);
        return;
      }

      setLoading(true);
      try {
        const filter = useSearchStore.getState().mediaFilter;
        const response = await search({
          text,
          limit: 50,
          // Follow the folder selected in the sidebar, like the library grid.
          source_id: useSourcesStore.getState().selectedSourceId ?? undefined,
          min_score: minOverride ?? minScore,
          media_type: filter === 'all' ? undefined : filter,
          record_history: record,
        });
        // Keep the full SearchResult wrapper so a video hit's frame_timestamp_ms
        // survives to the detail view; pages map `.asset` for the grid.
        setResults(response.results.filter((r) => r.asset));
        setUsedSemantic(response.used_semantic);
        setAppliedFilters(response.applied_filters ?? []);
      } catch (err) {
        console.error('Search failed:', err);
      } finally {
        setLoading(false);
      }
    },
    [minScore, setResults, setUsedSemantic, setLoading, setAppliedFilters],
  );

  const debouncedSearch = useDebouncedCallback(performSearch, 300);

  const loadHistory = React.useCallback(async () => {
    try {
      setHistory(await listSearchHistory(HISTORY_LIMIT));
    } catch (err) {
      console.error('Failed to load search history:', err);
    }
  }, []);

  // Re-run the current query when the sidebar folder changes, otherwise the
  // previous folder's results stay on screen.
  const selectedSourceId = useSourcesStore((s) => s.selectedSourceId);
  const prevSourceId = React.useRef(selectedSourceId);
  React.useEffect(() => {
    if (prevSourceId.current === selectedSourceId) return;
    prevSourceId.current = selectedSourceId;
    if (query.trim()) {
      performSearch(query, undefined, false);
    } else {
      setResults([]);
    }
  }, [selectedSourceId, query, performSearch, setResults]);

  // Explicit submissions (Enter, suggestion, history entry) close the dropdown
  // and refresh the list so the query moves to the top immediately.
  const submit = (text: string) => {
    setQuery(text);
    setSuggestions([]);
    setShowHistory(false);
    void performSearch(text).then(loadHistory);
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    submit(query);
  };

  const handleChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = e.target.value;
    setQuery(value);
    if (value.trim()) {
      debouncedSearch(value);
    } else {
      setResults([]);
      setAppliedFilters([]);
    }
  };

  const handleClear = () => {
    setQuery('');
    setResults([]);
    setAppliedFilters([]);
    inputRef.current?.focus();
  };

  const handleDeleteHistory = async (id: number) => {
    try {
      await deleteSearchHistory(id);
      setHistory((entries) => entries.filter((entry) => entry.id !== id));
    } catch (err) {
      console.error('Failed to delete search history entry:', err);
    }
  };

  const handleClearHistory = async () => {
    try {
      await clearSearchHistory();
      setHistory([]);
    } catch (err) {
      console.error('Failed to clear search history:', err);
    }
  };

  // Removing a chip removes the snippet that produced it, then searches again.
  const removeFilter = (token: string) => {
    const next = query
      .replace(token, ' ')
      .replace(/\s+/g, ' ')
      .trim();
    setQuery(next);
    if (next) {
      void performSearch(next);
    } else {
      setResults([]);
      setAppliedFilters([]);
    }
  };

  const filterText = (filter: AppliedSearchFilter) => {
    switch (filter.kind) {
      case 'type':
        return `${t('search.filter.type')} · ${
          filter.label === 'photo' ? t('search.photos') : t('search.videos')
        }`;
      case 'folder':
        return `${t('search.filter.folder')} · ${filter.label}`;
      case 'subtitle':
        return t('search.filter.subtitle');
      default:
        return `${t('search.filter.date')} · ${filter.label}`;
    }
  };

  const showHistoryPanel =
    showHistory && history.length > 0 && suggestions.length === 0 && !query.trim();

  return (
    <div className={isHero ? 'w-full max-w-3xl mx-auto' : 'flex-1 max-w-2xl'}>
      <form onSubmit={handleSubmit} className="relative">
        <div
          className={
            'flex items-center gap-3 bg-surface-800 rounded-xl border border-surface-700 focus-within:border-primary-500 transition-all ' +
            (isHero ? 'px-5 py-4 shadow-2xl shadow-primary-900/20' : 'px-4 py-2.5')
          }
        >
          {loading ? (
            <Loader2 className="w-5 h-5 text-surface-500 animate-spin shrink-0" />
          ) : (
            <Search
              className={
                'shrink-0 ' +
                (isHero ? 'w-6 h-6 text-surface-400' : 'w-4 h-4 text-surface-500')
              }
            />
          )}

          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={handleChange}
            onFocus={() => {
              setShowHistory(true);
              void loadHistory();
            }}
            onBlur={() => setShowHistory(false)}
            placeholder={
              isHero
                ? t('Search for photos, videos, people, places...\nTry: sunset at the beach, my child playing in 2023')
                : t('Search your media library...')
            }
            className={
              'flex-1 bg-transparent outline-none text-white placeholder-surface-500 ' +
              (isHero ? 'text-lg leading-7 whitespace-pre-line' : 'text-sm')
            }
          />

          {query && (
            <button
              type="button"
              onClick={handleClear}
              className="p-1 rounded hover:bg-surface-700 text-surface-500 hover:text-white transition-colors"
            >
              <X className="w-4 h-4" />
            </button>
          )}

          {isHero && (
            <button
              type="submit"
              className="flex items-center gap-2 bg-primary-600 hover:bg-primary-500 text-white px-5 py-2.5 rounded-lg font-medium transition-colors"
            >
              <Sparkles className="w-4 h-4" />
              {t('Search')}
            </button>
          )}
        </div>

        {/* Search suggestions */}
        {suggestions.length > 0 && query && (
          <div className="absolute top-full left-0 right-0 mt-2 bg-surface-800 border border-surface-700 rounded-xl shadow-xl overflow-hidden z-50">
            {suggestions.map((s, i) => (
              <button
                key={i}
                onClick={() => submit(s)}
                className="w-full px-4 py-2.5 text-left text-sm text-surface-300 hover:bg-surface-700 transition-colors"
              >
                {s}
              </button>
            ))}
          </div>
        )}

        {/* Recent searches */}
        {showHistoryPanel && (
          <div
            className="absolute top-full left-0 right-0 mt-2 bg-surface-800 border border-surface-700 rounded-xl shadow-xl overflow-hidden z-50"
            onMouseDown={(e) => e.preventDefault()}
          >
            <div className="flex items-center justify-between px-3 py-2 border-b border-surface-700/60">
              <span className="text-xs text-surface-500">{t('search.recent')}</span>
              <button
                type="button"
                onClick={() => void handleClearHistory()}
                className="text-xs text-surface-400 hover:text-white transition-colors"
              >
                {t('search.clearHistory')}
              </button>
            </div>
            {history.map((entry) => (
              <div
                key={entry.id}
                className="group flex items-center hover:bg-surface-700 transition-colors"
              >
                <button
                  type="button"
                  onClick={() => submit(entry.query)}
                  className="flex-1 flex items-center gap-2 px-3 py-2 text-left text-sm text-surface-300 min-w-0"
                >
                  <History className="w-3.5 h-3.5 text-surface-500 shrink-0" />
                  <span className="truncate">{entry.query}</span>
                </button>
                <button
                  type="button"
                  onClick={() => void handleDeleteHistory(entry.id)}
                  aria-label={t('search.removeHistory')}
                  className="p-2 text-surface-600 hover:text-white opacity-0 group-hover:opacity-100 transition-opacity"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
            ))}
          </div>
        )}
      </form>

      {/* Filters the parser understood. Removing one rewrites the query. */}
      {appliedFilters.length > 0 && (
        <div className="flex flex-wrap gap-1.5 mt-2">
          {appliedFilters.map((filter) => (
            <span
              key={`${filter.kind}-${filter.token}`}
              className="flex items-center gap-1 pl-2 pr-1 py-0.5 bg-primary-500/15 border border-primary-500/30 text-primary-200 text-xs rounded-full"
            >
              <span>{filterText(filter)}</span>
              <button
                type="button"
                onClick={() => removeFilter(filter.token)}
                aria-label={t('search.removeFilter')}
                className="p-0.5 rounded-full hover:bg-primary-500/30 transition-colors"
              >
                <X className="w-3 h-3" />
              </button>
            </span>
          ))}
        </div>
      )}

      {/* Quick suggestions (hero variant) */}
      {isHero && (
        <div className="flex flex-wrap gap-2 mt-4 justify-center">
          {[
            'sunset at the beach',
            'photos from 2023',
            'videos of my child',
            'travel memories',
            'dog running in snow',
          ].map((suggestion) => (
            <button
              key={suggestion}
              onClick={() => submit(t(suggestion))}
              className="px-3 py-1.5 bg-surface-800/60 hover:bg-surface-700 text-surface-300 text-xs rounded-full border border-surface-700 transition-colors"
            >
              {t(suggestion)}
            </button>
          ))}
        </div>
      )}
      {isHero && (
        <div className="flex items-center justify-center gap-2 mt-4 text-xs">
          <span className="text-surface-500">{t('search.matchStrength')}</span>
          {(
            [
              [t('search.broad'), 0.15],
              [t('search.balanced'), 0.2],
              [t('search.strict'), 0.26],
            ] as const
          ).map(([label, value]) => (
            <button
              key={label}
              onClick={() => {
                setMinScore(value);
                if (query.trim()) performSearch(query, value, false);
              }}
              className={
                'px-3 py-1 rounded-full border transition-colors ' +
                (Math.abs(minScore - value) < 0.001
                  ? 'bg-primary-500/20 text-primary-300 border-primary-500/40'
                  : 'bg-surface-800/60 text-surface-400 border-surface-700 hover:text-surface-200')
              }
            >
              {label}
            </button>
          ))}
        </div>
      )}

      {isHero && (
        <div className="flex items-center justify-center gap-2 mt-2 text-xs">
          <span className="text-surface-500">{t('search.type')}</span>
          {(
            [
              [t('search.all'), 'all'],
              [t('search.photos'), 'photo'],
              [t('search.videos'), 'video'],
            ] as const
          ).map(([label, value]) => (
            <button
              key={value}
              onClick={() => {
                setMediaFilter(value);
                if (query.trim()) performSearch(query, undefined, false);
              }}
              className={
                'px-3 py-1 rounded-full border transition-colors ' +
                (mediaFilter === value
                  ? 'bg-primary-500/20 text-primary-300 border-primary-500/40'
                  : 'bg-surface-800/60 text-surface-400 border-surface-700 hover:text-surface-200')
              }
            >
              {label}
            </button>
          ))}
        </div>
      )}

      {isHero && (
        <p className="mt-3 text-xs text-surface-500 text-center">{t('search.hint')}</p>
      )}
    </div>
  );
};

export default SearchBar;
