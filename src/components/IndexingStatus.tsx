import React from 'react';
import { useEffect, useRef } from 'react';
import { listen } from '@tauri-apps/api/event';
import { Play, Pause, ListChecks, HardDrive, Loader2 } from 'lucide-react';
import { useNavigate } from 'react-router-dom';
import { useIndexingStore } from '../stores';
import { useT } from '../i18n';
import {
  isIndexing,
  getIndexProgress,
  startIndexing,
  stopIndexing,
  retryFailedTasks,
  getModelInfo,
} from '../api';

const TASK_LABELS: Record<string, string> = {
  thumbnail: 'Thumbnails',
  embedding: 'AI image index',
  frame_extraction: 'Video keyframes',
};

const IndexingStatus: React.FC = () => {
  const t = useT();
  const { isRunning, progress, setRunning, setProgress } = useIndexingStore();
  const navigate = useNavigate();
  const [modelReady, setModelReady] = React.useState<boolean | null>(null);
  const [runtimeState, setRuntimeState] = React.useState<
    'disabled' | 'not_installed' | 'ready' | 'error' | null
  >(null);
  const [current, setCurrent] = React.useState<{
    taskType: string | null;
    current: string | null;
    progress: number;
  } | null>(null);
  const latestProgressTs = useRef<number>(0);

  // Scan state: persists until the scan completes, not just a transient toast.
  const [scanning, setScanning] = React.useState(false);
  const [scanInfo, setScanInfo] = React.useState<{
    phase: string;
    processed: number;
    total: number;
    currentFile: string | null;
  } | null>(null);

  // Listen for scan lifecycle events so the top bar reflects scanning too.
  useEffect(() => {
    const unStarted = listen<string>('scan-started', () => {
      setScanning(true);
      setScanInfo(null);
    });
    const unProgress = listen<any>('scan-progress', (e) => {
      const p = e.payload;
      setScanning(true);
      setScanInfo({
        phase: p.phase ?? 'scanning',
        processed: p.processed ?? 0,
        total: p.total_files ?? 0,
        currentFile: p.current_file ?? null,
      });
    });
    const unCompleted = listen<any>('scan-completed', () => {
      setScanning(false);
      setScanInfo(null);
    });
    return () => {
      unStarted.then((f) => f());
      unProgress.then((f) => f());
      unCompleted.then((f) => f());
    };
  }, []);

  // React to `task-event` broadcasts from the engine. We show whichever stage
  // last emitted a Progress event, and clear on Completed.
  useEffect(() => {
    const unlisten = listen<any>('task-event', (event) => {
      const payload = event.payload;
      if (!payload || !payload.type) return;

      if (payload.type === 'Progress') {
        setRunning(true);
        setCurrent({
          taskType: payload.task_type ?? null,
          current: payload.current ?? null,
          progress: payload.progress ?? 0,
        });
        latestProgressTs.current = Date.now();
      } else if (payload.type === 'Completed') {
        // If it was the currently-shown stage, drop it so a subsequent
        // Progress from another stage can take over.
        setCurrent((prev) =>
          prev?.taskType === payload.task_type ? null : prev,
        );
      } else if (payload.type === 'Failed') {
        setCurrent({
          taskType: payload.task_type ?? null,
          current: `FAILED: ${payload.error ?? 'unknown error'}`,
          progress: 0,
        });
      } else if (payload.type === 'Started') {
        setRunning(true);
        setCurrent({
          taskType: payload.task_type ?? null,
          current: null,
          progress: 0,
        });
      }
    });
    return () => {
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  useEffect(() => {
    getModelInfo()
      .then((m) => {
        setRuntimeState(m.runtime_state);
        setModelReady(m.models_available);
      })
      .catch(() => {});
  }, []);

  // Always poll the engine state (not only when locally *we* started it).
  // Indexing can be started from the Task Center or auto-resumed, and the
  // top bar must reflect that instead of claiming it is idle.
  useEffect(() => {
    const tick = async () => {
      try {
        const running = await isIndexing();
        setRunning(running);
        if (running) {
          const p = await getIndexProgress();
          setProgress(p);
        }
      } catch {}
    };
    tick();
    const interval = setInterval(tick, 2000);
    return () => clearInterval(interval);
  }, [setRunning, setProgress]);

  // Auto-detect engine "stuck" state: running but no task progress events
  // and no current_task from the DB. Surface this so the user can see it.
  const [stuck, setStuck] = React.useState(false);
  useEffect(() => {
    if (!isRunning) {
      setStuck(false);
      return;
    }
    const t = setInterval(() => {
      const noCurrentTask = !progress?.current_task;
      const noRecentProgress = Date.now() - latestProgressTs.current > 10_000;
      setStuck(noCurrentTask && noRecentProgress);
    }, 3000);
    return () => clearInterval(t);
  }, [isRunning, progress?.current_task]);

  const handleToggle = async () => {
    if (isRunning) {
      await stopIndexing();
      setRunning(false);
    } else {
      const queued = await startIndexing();
      setRunning(true);
      console.log(`Queued ${queued} tasks`);
    }
  };

  const handleRetryFailed = async () => {
    try {
      const n = await retryFailedTasks();
      console.log(`Retried ${n} failed tasks`);
      if (!isRunning) {
        setRunning(true);
      }
    } catch (e) {
      console.error(e);
    }
  };

  // Show the bar when indexing OR scanning is active, or when the library has
  // assets (so the user can start indexing). Hide only when completely idle
  // with an empty library.
  const hasWork = isRunning || scanning || (progress && progress.total_assets > 0);
  if (!hasWork) {
    return null;
  }

  return (
    <div className="flex items-center gap-4 border-b border-white/[0.06] bg-surface-900/70 px-5 py-3 backdrop-blur-xl">
      <button
        onClick={handleToggle}
        className={
          'flex items-center gap-2 px-3.5 py-2 rounded-xl text-xs font-medium transition-all active:scale-[0.98] ' +
          (isRunning
            ? 'bg-yellow-500/20 text-yellow-400 hover:bg-yellow-500/30'
            : 'bg-primary-500/20 text-primary-400 hover:bg-primary-500/30')
        }
      >
        {isRunning ? (
          <>
            <Pause className="w-4 h-4" />
            {t('Pause')}
          </>
        ) : (
          <>
            <Play className="w-4 h-4" />
            {t('Start AI Indexing')}
          </>
        )}
      </button>

      {/* Scan status: shown while a source is being scanned/refreshed. */}
      {scanning && (
        <div className="flex items-center gap-2 text-xs shrink-0">
          <Loader2 className="w-3.5 h-3.5 text-primary-300 animate-spin" />
          <HardDrive className="w-3.5 h-3.5 text-primary-300" />
          <span className="text-primary-200">
            {scanInfo
              ? scanInfo.phase === 'discovering'
                ? t('Discovering files…')
                : t('Scanning: {done}/{total}', {
                    done: scanInfo.processed,
                    total: scanInfo.total,
                  })
              : t('Scanning source…')}
          </span>
          {scanInfo?.currentFile && (
            <span className="text-surface-500 truncate max-w-[200px]" title={scanInfo.currentFile}>
              {scanInfo.currentFile}
            </span>
          )}
        </div>
      )}

      {progress && (
        <div className="flex-1 flex items-center gap-3">
          <div className="flex-1 max-w-md">
            <div className="flex items-center justify-between text-xs text-surface-400 mb-1">
              <span>
                {progress.indexed_assets} / {progress.total_assets}{' '}
                {progress.pending_assets > 0
                  ? `· ${t('{n} pending', { n: progress.pending_assets })}`
                  : ''}
              </span>
              <span>{progress.percentage.toFixed(1)}%</span>
            </div>
            <div className="h-1.5 bg-surface-700 rounded-full overflow-hidden">
              <div
                className="h-full bg-gradient-to-r from-primary-500 to-primary-400 transition-all duration-500"
                style={{ width: `${Math.max(1, progress.percentage)}%` }}
              />
            </div>
          </div>
          {runtimeState === 'disabled' ? (
            <span
              className="text-xs text-yellow-400 shrink-0"
              title={t('Rebuild with --features ai to enable local inference')}
            >
              {t('This build has no AI runtime — thumbnails only')}
            </span>
          ) : runtimeState === 'error' ? (
            <span
              className="text-xs text-red-400 shrink-0"
              title={t('AI runtime failed to start — keyword search only')}
            >
              {t('AI unavailable — keyword search only')}
            </span>
          ) : (
            modelReady === false && (
              <span
                className="text-xs text-yellow-400 shrink-0"
                title={t('Install a model in Settings → AI Models')}
              >
                {t('No AI model — thumbnails only')}
              </span>
            )
          )}
        </div>
      )}

      <button
        onClick={() => navigate('/tasks')}
        className="flex shrink-0 items-center gap-1.5 rounded-xl px-2.5 py-2 text-xs text-surface-400 transition-colors hover:bg-white/[0.05] hover:text-white"
        title={t('Open the Task Center for per-file progress and errors')}
      >
        <ListChecks className="w-4 h-4" />
        {t('Details')}
      </button>

      {isRunning && (
        <div className="flex items-center gap-2 text-xs text-surface-500 min-w-0">
          <div className="w-2 h-2 rounded-full bg-green-500 animate-pulse shrink-0" />
          {stuck ? (
            progress && progress.pending_assets === 0 ? (
              <span className="text-green-400">{t('All queued tasks are done.')}</span>
            ) : (
              <span className="text-yellow-400">
                {t('No task running — press Start AI Indexing')}
              </span>
            )
          ) : current?.current ? (
            <span className="truncate max-w-xs">
              {current.taskType
                ? `${t(TASK_LABELS[current.taskType] ?? current.taskType)} · `
                : ''}
              {current.current}{' '}
              {current.progress > 0 ? `· ${Math.round(current.progress)}%` : ''}
            </span>
          ) : progress?.current_file ? (
            <span className="truncate max-w-xs">
              {progress.current_task
                ? `${t(TASK_LABELS[progress.current_task] ?? progress.current_task)} · `
                : ''}
              {progress.current_file}
            </span>
          ) : (
            <span>{t('AI Indexing in progress')}</span>
          )}
          {isRunning && (
            <button
              onClick={handleRetryFailed}
              className="ml-2 rounded-lg bg-surface-700 px-2.5 py-1 text-[11px] text-surface-300 transition-colors hover:bg-surface-600"
              title={t('Retry any previously-failed tasks')}
            >
              {t('Retry failed')}
            </button>
          )}
        </div>
      )}
    </div>
  );
};

export default IndexingStatus;
