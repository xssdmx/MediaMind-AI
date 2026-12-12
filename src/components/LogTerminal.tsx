import React, { useEffect, useMemo, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { ChevronDown, ChevronUp, Trash2 } from 'lucide-react';
import { clearLogs, getLogs } from '../api';
import { LogEntry } from '../types';
import { useT } from '../i18n';

/** Keep the DOM bounded; the backend buffer is capped the same way. */
const MAX_LINES = 2000;

type LevelFilter = 'all' | 'info' | 'warn' | 'error';

const LEVELS: LevelFilter[] = ['all', 'info', 'warn', 'error'];

const LEVEL_RANK: Record<string, number> = {
  TRACE: 0,
  DEBUG: 1,
  INFO: 2,
  WARN: 3,
  ERROR: 4,
};

const LEVEL_COLOR: Record<string, string> = {
  TRACE: 'text-surface-500',
  DEBUG: 'text-surface-400',
  INFO: 'text-surface-300',
  WARN: 'text-yellow-400',
  ERROR: 'text-red-400',
};

/**
 * Task Center terminal.
 *
 * Mirrors the backend `tracing` output (indexing engine, ffmpeg failures,
 * scanner) so a packaged build — which has no console window — can still show
 * *why* a file failed. Lines stream in through the `app-log` event; the
 * initial backlog is fetched with `get_logs`.
 */
const LogTerminal: React.FC = () => {
  const t = useT();
  const [entries, setEntries] = useState<LogEntry[]>([]);
  const [level, setLevel] = useState<LevelFilter>('all');
  const [collapsed, setCollapsed] = useState(false);
  const [follow, setFollow] = useState(true);
  const bodyRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let alive = true;

    getLogs(MAX_LINES)
      .then((initial) => {
        if (alive) setEntries(initial.slice(-MAX_LINES));
      })
      .catch(() => {});

    const unlisten = listen<LogEntry>('app-log', (event) => {
      const entry = event.payload;
      if (!entry) return;
      setEntries((prev) => {
        const next = [...prev, entry];
        return next.length > MAX_LINES ? next.slice(-MAX_LINES) : next;
      });
    });

    return () => {
      alive = false;
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  const filtered = useMemo(() => {
    if (level === 'all') return entries;
    const min = LEVEL_RANK[level.toUpperCase()] ?? 0;
    return entries.filter((e) => (LEVEL_RANK[e.level] ?? 2) >= min);
  }, [entries, level]);

  const problemCount = useMemo(
    () => entries.filter((e) => e.level === 'ERROR' || e.level === 'WARN').length,
    [entries],
  );

  useEffect(() => {
    if (!follow || collapsed) return;
    const el = bodyRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [filtered, follow, collapsed]);

  const handleClear = async () => {
    try {
      await clearLogs();
    } catch {
      /* clearing the view is best-effort */
    }
    setEntries([]);
  };

  return (
    <div className="bg-surface-900/80 border border-surface-700 rounded-lg overflow-hidden">
      <div className="flex items-center justify-between gap-3 px-3 py-2 border-b border-surface-800">
        <div className="flex items-center gap-2 min-w-0">
          <button
            onClick={() => setCollapsed((v) => !v)}
            className="text-surface-400 hover:text-white"
            title={collapsed ? t('Expand') : t('Collapse')}
          >
            {collapsed ? <ChevronDown size={14} /> : <ChevronUp size={14} />}
          </button>
          <h2 className="text-white font-semibold text-sm">{t('Task log')}</h2>
          <span className="text-[11px] text-surface-500 truncate">
            {t('Engine and ffmpeg output — use this to diagnose failures.')}
          </span>
          {problemCount > 0 && (
            <span className="text-[11px] text-yellow-400 shrink-0">
              {t('{n} warnings/errors', { n: problemCount })}
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          {LEVELS.map((l) => (
            <button
              key={l}
              onClick={() => setLevel(l)}
              className={
                'text-[11px] px-2 py-0.5 rounded ' +
                (level === l
                  ? 'bg-primary-600/25 text-primary-300'
                  : 'text-surface-500 hover:text-surface-300')
              }
            >
              {t(l === 'all' ? 'All' : l === 'info' ? 'Info' : l === 'warn' ? 'Warn' : 'Error')}
            </button>
          ))}
          <label className="flex items-center gap-1 text-[11px] text-surface-500 cursor-pointer select-none">
            <input
              type="checkbox"
              checked={follow}
              onChange={(e) => setFollow(e.target.checked)}
              className="accent-primary-500"
            />
            {t('Auto-scroll')}
          </label>
          <button
            onClick={handleClear}
            className="text-surface-500 hover:text-red-400"
            title={t('Clear')}
          >
            <Trash2 size={13} />
          </button>
        </div>
      </div>

      {!collapsed && (
        <div
          ref={bodyRef}
          className="max-h-64 overflow-y-auto px-3 py-2 font-mono text-[11px] leading-relaxed"
        >
          {filtered.length === 0 ? (
            <p className="text-surface-600">
              {t('No log output yet. Start indexing to see progress and errors here.')}
            </p>
          ) : (
            filtered.map((entry) => (
              <div key={entry.seq} className="whitespace-pre-wrap break-words">
                <span className="text-surface-600">{entry.ts}</span>{' '}
                <span className={LEVEL_COLOR[entry.level] ?? 'text-surface-300'}>
                  {entry.level}
                </span>{' '}
                <span className="text-surface-200">{entry.message}</span>
                <span className="text-surface-700">
                  {' '}
                  · {entry.target.split('::').slice(-2).join('::')}
                </span>
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
};

export default LogTerminal;
