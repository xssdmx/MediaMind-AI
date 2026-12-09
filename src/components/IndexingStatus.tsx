import React from 'react';
import { useEffect } from 'react';
import { listen } from '@tauri-apps/api/event';
import { Play, Pause } from 'lucide-react';
import { useIndexingStore } from '../stores';
import { isIndexing, getIndexProgress, startIndexing, stopIndexing } from '../api';

const IndexingStatus: React.FC = () => {
  const { isRunning, progress, setRunning, setProgress } = useIndexingStore();
  const [polling, setPolling] = React.useState<ReturnType<typeof setInterval> | null>(null);
  const [frameProgress, setFrameProgress] = React.useState<{
    current: string | null;
    progress: number;
  } | null>(null);

  useEffect(() => {
    const unlisten = listen<any>('task-event', (event) => {
      const payload = event.payload;
      if (payload?.type === 'Progress' && payload.task_type === 'frame_extraction') {
        setFrameProgress({ current: payload.current ?? null, progress: payload.progress ?? 0 });
      } else if (payload?.type === 'Completed' && payload.task_type === 'frame_extraction') {
        setFrameProgress(null);
      }
    });
    return () => {
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  useEffect(() => {
    const check = async () => {
      try {
        const running = await isIndexing();
        setRunning(running);
        if (running) {
          const p = await getIndexProgress();
          setProgress(p);
        }
      } catch {}
    };
    check();
  }, []);

  useEffect(() => {
    if (isRunning && !polling) {
      const interval = setInterval(async () => {
        try {
          const p = await getIndexProgress();
          setProgress(p);
        } catch {}
      }, 2000);
      setPolling(interval);
    } else if (!isRunning && polling) {
      clearInterval(polling);
      setPolling(null);
    }
    return () => {
      if (polling) clearInterval(polling);
    };
  }, [isRunning]);

  const handleToggle = async () => {
    if (isRunning) {
      await stopIndexing();
      setRunning(false);
    } else {
      const queued = await startIndexing();
      setRunning(true);
      console.log(`Queued ${queued} assets for indexing`);
    }
  };

  if (!isRunning && progress && progress.total_assets === 0) {
    return null;
  }

  return (
    <div className="bg-surface-800/80 border-b border-surface-700 px-4 py-2.5 flex items-center gap-4">
      <button
        onClick={handleToggle}
        className={
          'flex items-center gap-2 px-3 py-1.5 rounded-lg text-sm font-medium transition-colors ' +
          (isRunning
            ? 'bg-yellow-500/20 text-yellow-400 hover:bg-yellow-500/30'
            : 'bg-primary-500/20 text-primary-400 hover:bg-primary-500/30')
        }
      >
        {isRunning ? (
          <>
            <Pause className="w-4 h-4" />
            Stop Indexing
          </>
        ) : (
          <>
            <Play className="w-4 h-4" />
            Start AI Indexing
          </>
        )}
      </button>

      {progress && (
        <div className="flex-1 flex items-center gap-3">
          <div className="flex-1 max-w-md">
            <div className="flex items-center justify-between text-xs text-surface-400 mb-1">
              <span>
                {progress.indexed_assets} / {progress.total_assets} indexed
              </span>
              <span>{progress.percentage.toFixed(1)}%</span>
            </div>
            <div className="h-1.5 bg-surface-700 rounded-full overflow-hidden">
              <div
                className="h-full bg-gradient-to-r from-primary-500 to-primary-400 transition-all duration-500"
                style={{ width: `${progress.percentage}%` }}
              />
            </div>
          </div>
        </div>
      )}

      {isRunning && (
        <div className="flex items-center gap-2 text-xs text-surface-500 min-w-0">
          <div className="w-2 h-2 rounded-full bg-green-500 animate-pulse shrink-0" />
          {frameProgress?.current ? (
            <span className="truncate max-w-xs">
              {frameProgress.current} · {Math.round(frameProgress.progress)}%
            </span>
          ) : (
            <span>AI Indexing in progress</span>
          )}
        </div>
      )}
    </div>
  );
};

export default IndexingStatus;
