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
  const shortcut = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘ K' : 'Ctrl K';

  React.useEffect(() => {
    const focusSearch = () => inputRef.current?.focus();
    window.addEventListener('mediamind-focus-search', focusSearch);
    return () => window.removeEventListener('mediamind-focus-search', focusSearch);
  }, []);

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
            'group flex items-center gap-3 rounded-2xl border border-white/[0.08] bg-surface-800/80 shadow-[inset_0_1px_0_rgba(255,255,255,0.025)] backdrop-blur-xl transition-all focus-within:border-primary-500/60 focus-within:bg-surface-800 focus-within:shadow-[0_0_0_4px_rgba(108,92,231,0.1),0_14px_36px_rgba(0,0,0,0.2)] ' +
            (isHero ? 'px-5 py-3.5' : 'px-4 py-2.5')
          }
        >
          {loading ? (
            <Loader2 className="h-5 w-5 shrink-0 animate-spin text-primary-300" />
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
            autoFocus={isHero}
            value={query}
            onChange={handleChange}
            onFocus={() => {
              setShowHistory(true);
              void loadHistory();
            }}
            onBlur={() => setShowHistory(false)}
            placeholder={t('Search your media library...')}
            aria-label={t('Search your media library...')}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                setShowHistory(false);
                inputRef.current?.blur();
              }
            }}
            className={
              'min-w-0 flex-1 bg-transparent text-white outline-none placeholder:text-surface-500 focus:shadow-none ' +
              (isHero ? 'text-base leading-7' : 'text-sm')
            }
          />

          {!query && (
            <kbd className="hidden shrink-0 rounded-md border border-white/[0.08] bg-white/[0.035] px-2 py-1 font-sans text-[10px] text-surface-500 sm:block" title={t('Search shortcut')}>
              {shortcut}
            </kbd>
          )}

          {query && (
            <button
              type="button"
              onClick={handleClear}
              aria-label={t('Clear')}
              className="rounded-lg p-1.5 text-surface-500 transition-colors hover:bg-white/[0.06] hover:text-white"
            >
              <X className="w-4 h-4" />
            </button>
          )}

          {isHero && (
            <button
              type="submit"
              className="primary-button shrink-0 px-5 py-2.5"
            >
              <Sparkles className="w-4 h-4" />
              {t('Search')}
            </button>
          )}
        </div>

        {/* Search suggestions */}
        {suggestions.length > 0 && query && (
          <div className="glass-panel absolute left-0 right-0 top-full z-50 mt-2 overflow-hidden rounded-2xl p-1.5 shadow-panel modal-enter">
            {suggestions.map((s, i) => (
              <button
                key={i}
                onClick={() => submit(s)}
                className="w-full rounded-xl px-4 py-2.5 text-left text-sm text-surface-300 transition-colors hover:bg-primary-500/10 hover:text-white"
              >
                {s}
              </button>
            ))}
          </div>
        )}

        {/* Recent searches */}
        {showHistoryPanel && (
          <div
            className="glass-panel absolute left-0 right-0 top-full z-50 mt-2 overflow-hidden rounded-2xl p-1.5 shadow-panel modal-enter"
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
                className="group flex items-center rounded-xl transition-colors hover:bg-primary-500/10"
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
              className="rounded-full border border-white/[0.07] bg-surface-800/60 px-3.5 py-1.5 text-xs text-surface-400 transition-all hover:border-primary-500/30 hover:bg-primary-500/10 hover:text-primary-200"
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
                  : 'border-white/[0.07] bg-surface-800/60 text-surface-400 hover:border-primary-500/25 hover:text-surface-200')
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
                  : 'border-white/[0.07] bg-surface-800/60 text-surface-400 hover:border-primary-500/25 hover:text-surface-200')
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
