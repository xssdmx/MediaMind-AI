import React from 'react';
import { Search, X, Loader2, Sparkles } from 'lucide-react';
import { useSearchStore, useSourcesStore } from '../stores';
import { useT } from '../i18n';
import { search } from '../api';
import { useDebouncedCallback } from '../hooks/useDebounce';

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
  } = useSearchStore();
  const [suggestions, setSuggestions] = React.useState<string[]>([]);
  const inputRef = React.useRef<HTMLInputElement>(null);

  const isHero = variant === 'hero';

  const performSearch = React.useCallback(
    async (text: string, minOverride?: number) => {
      if (!text.trim()) {
        setResults([]);
        setUsedSemantic(true);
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
        });
        // Keep the full SearchResult wrapper so a video hit's frame_timestamp_ms
        // survives to the detail view; pages map `.asset` for the grid.
        setResults(response.results.filter((r) => r.asset));
        setUsedSemantic(response.used_semantic);
      } catch (err) {
        console.error('Search failed:', err);
      } finally {
        setLoading(false);
      }
    },
    [minScore, setResults, setUsedSemantic, setLoading],
  );

  const debouncedSearch = useDebouncedCallback(performSearch, 300);

  // Re-run the current query when the sidebar folder changes, otherwise the
  // previous folder's results stay on screen.
  const selectedSourceId = useSourcesStore((s) => s.selectedSourceId);
  const prevSourceId = React.useRef(selectedSourceId);
  React.useEffect(() => {
    if (prevSourceId.current === selectedSourceId) return;
    prevSourceId.current = selectedSourceId;
    if (query.trim()) {
      performSearch(query);
    } else {
      setResults([]);
    }
  }, [selectedSourceId, query, performSearch, setResults]);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    performSearch(query);
    setSuggestions([]);
  };

  const handleChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = e.target.value;
    setQuery(value);
    if (value.trim()) {
      debouncedSearch(value);
    } else {
      setResults([]);
    }
  };

  const handleClear = () => {
    setQuery('');
    setResults([]);
    inputRef.current?.focus();
  };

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
                onClick={() => {
                  setQuery(s);
                  performSearch(s);
                  setSuggestions([]);
                }}
                className="w-full px-4 py-2.5 text-left text-sm text-surface-300 hover:bg-surface-700 transition-colors"
              >
                {s}
              </button>
            ))}
          </div>
        )}
      </form>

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
              onClick={() => {
                const label = t(suggestion);
                setQuery(label);
                performSearch(label);
              }}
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
                if (query.trim()) performSearch(query, value);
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
                if (query.trim()) performSearch(query);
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
    </div>
  );
};

export default SearchBar;
