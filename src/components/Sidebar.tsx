import React from 'react';
import { Link, useLocation, useNavigate } from 'react-router-dom';
import { listen } from '@tauri-apps/api/event';
import { openUrl } from '@tauri-apps/plugin-opener';
import {
  FolderOpen,
  Search,
  Clock,
  Layers,
  Settings,
  Heart,
  Trash2,
  Plus,
  HardDrive,
  RefreshCw,
  ListChecks,
  Users,
  MessageSquareText,
  PanelLeftClose,
  PanelLeftOpen,
  Bug,
  Lightbulb,
  MessagesSquare,
  ExternalLink,
  ShieldCheck,
} from 'lucide-react';
import { useSourcesStore, useUIStore, useAssetsStore } from '../stores';
import { removeSource, listSources, getStats, scanSource, toggleSourceEnabled } from '../api';
import { useT } from '../i18n';
import clsx from 'clsx';
import appIcon from '../../src-tauri/icons/icon.svg';
import packageJson from '../../package.json';

const ISSUES_URL = 'https://github.com/xssdmx/MediaMind-AI/issues/new/choose';
const DISCUSSIONS_URL = 'https://github.com/xssdmx/MediaMind-AI/discussions';
const IDEA_URL = `https://github.com/xssdmx/MediaMind-AI/issues/new?${new URLSearchParams({
  title: '[Feature] ',
  body: `## 功能建议\n\n请描述你希望 MediaMind AI 增加或改进的功能，以及它会解决什么问题。\n\n---\nMediaMind AI v${packageJson.version}`,
}).toString()}`;

const NavItem: React.FC<{
  to: string;
  icon: React.ReactNode;
  label: string;
  count?: number;
  collapsed?: boolean;
}> = ({ to, icon, label, count, collapsed = false }) => {
  const location = useLocation();
  const isActive = location.pathname === to;

  return (
    <Link
      to={to}
      title={collapsed ? label : undefined}
      aria-label={collapsed ? label : undefined}
      aria-current={isActive ? 'page' : undefined}
      className={clsx(
        'group relative flex h-9 items-center rounded-xl border text-[13px] font-medium transition-all duration-200',
        collapsed ? 'justify-center border-transparent' : 'gap-3 px-3',
        isActive
          ? 'border-primary-500/20 bg-primary-600/[0.16] text-primary-300 shadow-[inset_0_1px_0_rgba(255,255,255,0.04)]'
          : 'border-transparent text-surface-400 hover:bg-white/[0.045] hover:text-surface-100',
      )}
    >
      {isActive && !collapsed && (
        <span className="absolute -left-3 h-5 w-0.5 rounded-full bg-primary-400 shadow-[0_0_12px_rgba(168,157,245,0.55)]" />
      )}
      <span className={clsx('shrink-0 transition-transform duration-200', !isActive && 'group-hover:scale-110')}>
        {icon}
      </span>
      {!collapsed && <span className="flex-1 truncate">{label}</span>}
      {!collapsed && count !== undefined && count > 0 && (
        <span className={clsx(
          'rounded-full px-2 py-0.5 text-[10px] tabular-nums',
          isActive ? 'bg-primary-500/20 text-primary-200' : 'bg-white/[0.055] text-surface-500',
        )}>
          {formatCount(count)}
        </span>
      )}
    </Link>
  );
};

const Sidebar: React.FC = () => {
  const t = useT();
  const { sources, setSources } = useSourcesStore();
  const { stats, toggleAddSource, sidebarCollapsed, toggleSidebar, setStats } = useUIStore();
  const navigate = useNavigate();
  const filter = useAssetsStore((s) => s.filter);
  const setFilter = useAssetsStore((s) => s.setFilter);
  const [feedbackOpen, setFeedbackOpen] = React.useState(false);
  const feedbackRef = React.useRef<HTMLDivElement>(null);

  React.useEffect(() => {
    if (!feedbackOpen) return;
    const onPointerDown = (event: PointerEvent) => {
      if (!feedbackRef.current?.contains(event.target as Node)) setFeedbackOpen(false);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setFeedbackOpen(false);
    };
    document.addEventListener('pointerdown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('pointerdown', onPointerDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [feedbackOpen]);

  const openExternal = (url: string) => {
    setFeedbackOpen(false);
    void openUrl(url).catch(() => {
      window.open(url, '_blank', 'noopener,noreferrer');
    });
  };

  const handleSelectSource = (sourceId: string) => {
    // Toggle: clicking the active source again clears the filter.
    const next = filter.sourceId === sourceId ? null : sourceId;
    setFilter({ sourceId: next, folder: null });
    useSourcesStore.getState().setSelected(next);
    navigate('/');
  };

  const handleRemoveSource = async (
    e: React.MouseEvent,
    sourceId: string,
    name: string,
  ) => {
    e.stopPropagation();
    if (!window.confirm(t('sidebar.removeConfirm', { name }))) return;
    await removeSource(sourceId);
    const [sourcesData, statsData] = await Promise.all([listSources(), getStats()]);
    setSources(sourcesData);
    setStats(statsData);
    useAssetsStore.getState().reset();
  };

  const [scanningId, setScanningId] = React.useState<string | null>(null);
  const [scanMsg, setScanMsg] = React.useState('');

  // Reflect scan lifecycle: `scan_source` returns immediately and runs in the
  // background, so without these listeners the button had no visible effect.
  React.useEffect(() => {
    const onStarted = listen<string>('scan-started', (e) => {
      setScanningId(e.payload);
      setScanMsg(t('sidebar.scanning'));
    });
    const onCompleted = listen<any>('scan-completed', async () => {
      setScanningId(null);
      try {
        const [s, st] = await Promise.all([listSources(), getStats()]);
        setSources(s);
        setStats(st);
        setScanMsg(t('sidebar.scanFinished'));
        setTimeout(() => setScanMsg(''), 4000);
      } catch {
        setScanMsg(t('sidebar.scanFinished'));
      }
    });
    return () => {
      onStarted.then((f) => f());
      onCompleted.then((f) => f());
    };
  }, [setSources, setStats]);

  const handleScanSource = async (e: React.MouseEvent, sourceId: string) => {
    e.stopPropagation();
    setScanningId(sourceId);
    setScanMsg(t('sidebar.startingScan'));
    try {
      await scanSource(sourceId);
    } catch (err) {
      setScanningId(null);
      setScanMsg(`${t('sidebar.scanFailed')}: ${String(err)}`);
    }
  };

  const handleToggleSource = async (
    e: React.ChangeEvent<HTMLInputElement>,
    sourceId: string,
    enabled: boolean,
  ) => {
    e.stopPropagation();
    await toggleSourceEnabled(sourceId, enabled);
    const [sourcesData, statsData] = await Promise.all([listSources(), getStats()]);
    setSources(sourcesData);
    setStats(statsData);
    useAssetsStore.getState().reset();
  };

  if (sidebarCollapsed) {
    return (
      <aside className="relative flex h-full w-[76px] shrink-0 flex-col items-center border-r border-white/[0.055] bg-surface-900/85 py-4 backdrop-blur-xl">
        <Link to="/" className="group mb-3" title="MediaMind AI">
          <img src={appIcon} alt="MediaMind AI" className="h-10 w-10 rounded-[13px] shadow-glow transition-transform duration-300 group-hover:rotate-3 group-hover:scale-105" />
        </Link>
        <button onClick={toggleSidebar} className="icon-button mb-3" title={t('nav.expand')} aria-label={t('nav.expand')}>
          <PanelLeftOpen className="h-[18px] w-[18px]" />
        </button>
        <nav className="flex w-full flex-1 flex-col items-center gap-1 overflow-y-auto px-3">
          <NavItem collapsed to="/" icon={<FolderOpen className="h-[18px] w-[18px]" />} label={t('nav.allMedia')} />
          <NavItem collapsed to="/search" icon={<Search className="h-[18px] w-[18px]" />} label={t('nav.search')} />
          <NavItem collapsed to="/timeline" icon={<Clock className="h-[18px] w-[18px]" />} label={t('nav.timeline')} />
          <NavItem collapsed to="/favorites" icon={<Heart className="h-[18px] w-[18px]" />} label={t('nav.favorites')} />
          <NavItem collapsed to="/collections" icon={<Layers className="h-[18px] w-[18px]" />} label={t('nav.collections')} />
          <NavItem collapsed to="/people" icon={<Users className="h-[18px] w-[18px]" />} label={t('nav.people')} />
          <NavItem collapsed to="/duplicates" icon={<Trash2 className="h-[18px] w-[18px]" />} label={t('nav.duplicates')} />
          <NavItem collapsed to="/sources" icon={<HardDrive className="h-[18px] w-[18px]" />} label={t('nav.sources')} />
          <NavItem collapsed to="/tasks" icon={<ListChecks className="h-[18px] w-[18px]" />} label={t('nav.tasks')} />
        </nav>
        <div className="flex flex-col items-center gap-1.5 border-t border-white/[0.055] px-3 pt-3">
          <button onClick={() => toggleAddSource(true)} className="icon-button text-primary-300" title={t('nav.addSource')} aria-label={t('nav.addSource')}>
            <Plus className="h-[18px] w-[18px]" />
          </button>
          <button onClick={() => openExternal(ISSUES_URL)} className="icon-button" title={t('feedback.entry')} aria-label={t('feedback.entry')}>
            <MessageSquareText className="h-[18px] w-[18px]" />
          </button>
          <NavItem collapsed to="/settings" icon={<Settings className="h-[18px] w-[18px]" />} label={t('nav.settings')} />
        </div>
      </aside>
    );
  }

  return (
    <aside className="relative flex h-full w-[272px] shrink-0 flex-col border-r border-white/[0.055] bg-surface-900/85 backdrop-blur-xl">
      <div className="flex items-center gap-3 px-5 pb-4 pt-5">
        <Link to="/" className="group flex min-w-0 flex-1 items-center gap-3">
          <img src={appIcon} alt="" className="h-10 w-10 shrink-0 rounded-[13px] shadow-glow transition-transform duration-300 group-hover:rotate-3 group-hover:scale-105" />
          <div className="min-w-0">
            <h1 className="truncate text-[15px] font-semibold tracking-[-0.025em] text-white">MediaMind <span className="text-primary-400">AI</span></h1>
            <p className="mt-0.5 flex items-center gap-1.5 text-[10px] text-surface-500">
              <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" />
              {t('nav.localFirst')}
            </p>
          </div>
        </Link>
        <button onClick={toggleSidebar} className="icon-button h-8 w-8 shrink-0 border-transparent bg-transparent" title={t('nav.collapse')} aria-label={t('nav.collapse')}>
          <PanelLeftClose className="h-4 w-4" />
        </button>
      </div>

      {stats && (
        <div className="mx-4 mb-3 grid grid-cols-2 rounded-2xl border border-white/[0.055] bg-black/15 p-1.5">
          <div className="px-3 py-2">
            <div className="text-lg font-semibold tracking-[-0.03em] text-white tabular-nums">{formatCount(stats.asset_count)}</div>
            <div className="text-[10px] text-surface-500">{t('sidebar.assets')}</div>
          </div>
          <div className="border-l border-white/[0.055] px-3 py-2">
            <div className="text-lg font-semibold tracking-[-0.03em] text-primary-300 tabular-nums">{formatCount(stats.indexed_count)}</div>
            <div className="text-[10px] text-surface-500">{t('sidebar.indexed')}</div>
          </div>
        </div>
      )}

      <div className="px-4 pb-3">
        <button onClick={() => toggleAddSource(true)} className="primary-button w-full py-2.5">
          <Plus className="h-4 w-4" />
          {t('nav.addSource')}
        </button>
      </div>

      <nav className="space-y-1 px-3 pt-1" aria-label={t('nav.workspace')}>
        <NavItem to="/" icon={<FolderOpen className="h-[17px] w-[17px]" />} label={t('nav.allMedia')} count={stats?.asset_count} />
        <NavItem to="/search" icon={<Search className="h-[17px] w-[17px]" />} label={t('nav.search')} />
        <NavItem to="/timeline" icon={<Clock className="h-[17px] w-[17px]" />} label={t('nav.timeline')} />
        <NavItem to="/favorites" icon={<Heart className="h-[17px] w-[17px]" />} label={t('nav.favorites')} />
        <NavItem to="/collections" icon={<Layers className="h-[17px] w-[17px]" />} label={t('nav.collections')} />
        <NavItem to="/people" icon={<Users className="h-[17px] w-[17px]" />} label={t('nav.people')} />
        <NavItem to="/duplicates" icon={<Trash2 className="h-[17px] w-[17px]" />} label={t('nav.duplicates')} />
        <NavItem to="/sources" icon={<HardDrive className="h-[17px] w-[17px]" />} label={t('nav.sources')} />
        <NavItem to="/tasks" icon={<ListChecks className="h-[17px] w-[17px]" />} label={t('nav.tasks')} />
      </nav>

      <div className="min-h-[60px] flex-1 overflow-auto px-3 pb-3 pt-4">
        <div className="mb-2 flex items-center justify-between px-2">
          <h3 className="text-[10px] font-semibold uppercase tracking-[0.16em] text-surface-500">{t('sidebar.sources')}</h3>
          <span className="text-[10px] text-surface-600">{sources.length}</span>
        </div>
        <div className="space-y-1">
          {sources.map((source) => (
            <div
              key={source.source.id}
              onClick={() => handleSelectSource(source.source.id)}
              onKeyDown={(e) => {
                if (e.target !== e.currentTarget) return;
                if (e.key === 'Enter' || e.key === ' ') handleSelectSource(source.source.id);
              }}
              role="button"
              tabIndex={0}
              className={clsx(
                'group flex cursor-pointer items-center gap-2 rounded-xl border px-2.5 py-2 transition-all',
                filter.sourceId === source.source.id
                  ? 'border-primary-500/20 bg-primary-600/[0.13]'
                  : 'border-transparent hover:bg-white/[0.04]',
              )}
              title={`${t('nav.allMedia')}: ${source.source.display_name || getSourceName(source.source.root_path)}`}
            >
              <input
                type="checkbox"
                checked={source.source.enabled !== false}
                onChange={(e) => void handleToggleSource(e, source.source.id, e.target.checked)}
                onClick={(e) => e.stopPropagation()}
                className="h-3.5 w-3.5 shrink-0 cursor-pointer"
                title={source.source.enabled !== false ? t('sidebar.sourceEnabled') : t('sidebar.sourceDisabled')}
              />
              <HardDrive className={clsx('h-4 w-4 shrink-0', filter.sourceId === source.source.id ? 'text-primary-300' : 'text-surface-500')} />
              <div className={clsx('min-w-0 flex-1', source.source.enabled === false && 'opacity-40')}>
                <p className="truncate text-xs text-surface-300">{source.source.display_name || getSourceName(source.source.root_path)}</p>
                <p className="mt-0.5 text-[10px] text-surface-600">{source.asset_count} {t('sidebar.files')}</p>
              </div>
              <span className={clsx('h-1.5 w-1.5 shrink-0 rounded-full', source.source.status === 'online' ? 'bg-emerald-400' : 'bg-surface-600')} />
              <div className="flex opacity-0 transition-opacity focus-within:opacity-100 group-hover:opacity-100">
                <button
                  onClick={(e) => void handleScanSource(e, source.source.id)}
                  disabled={scanningId === source.source.id}
                  className="rounded-md p-1 text-surface-500 transition-colors hover:bg-white/[0.07] hover:text-primary-300 disabled:opacity-100"
                  title={t('sidebar.scanTitle')}
                  aria-label={t('sidebar.scanTitle')}
                >
                  <RefreshCw className={clsx('h-3.5 w-3.5', scanningId === source.source.id && 'animate-spin text-primary-300')} />
                </button>
                <button
                  onClick={(e) => void handleRemoveSource(e, source.source.id, source.source.display_name || getSourceName(source.source.root_path))}
                  className="rounded-md p-1 text-surface-500 transition-colors hover:bg-red-500/10 hover:text-red-400"
                  title={t('sidebar.removeTitle')}
                  aria-label={t('sidebar.removeTitle')}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          ))}
          {sources.length === 0 && (
            <button onClick={() => toggleAddSource(true)} className="w-full rounded-xl border border-dashed border-white/[0.08] px-3 py-4 text-center text-[11px] text-surface-500 transition-colors hover:border-primary-500/30 hover:text-primary-300">
              {t('sidebar.noSources')}
            </button>
          )}
          {scanMsg && <p className="px-2 py-1.5 text-[11px] text-primary-300" aria-live="polite">{scanMsg}</p>}
        </div>
      </div>

      <div ref={feedbackRef} className="relative border-t border-white/[0.055] p-3">
        {feedbackOpen && (
          <div className="glass-panel absolute bottom-[calc(100%+8px)] left-3 right-3 z-50 rounded-2xl p-2 shadow-panel modal-enter">
            <div className="px-2.5 pb-2 pt-1.5">
              <p className="text-xs font-semibold text-white">{t('feedback.title')}</p>
              <p className="mt-1 text-[10px] leading-4 text-surface-500">{t('feedback.subtitle')}</p>
            </div>
            <FeedbackAction icon={<Bug className="h-4 w-4" />} label={t('feedback.issue')} hint={t('feedback.issueHint')} onClick={() => openExternal(ISSUES_URL)} />
            <FeedbackAction icon={<Lightbulb className="h-4 w-4" />} label={t('feedback.idea')} hint={t('feedback.ideaHint')} onClick={() => openExternal(IDEA_URL)} />
            <FeedbackAction icon={<MessagesSquare className="h-4 w-4" />} label={t('feedback.discussion')} hint={t('feedback.discussionHint')} onClick={() => openExternal(DISCUSSIONS_URL)} />
            <div className="mt-1 flex items-center gap-1.5 border-t border-white/[0.06] px-2.5 pb-1 pt-2 text-[10px] text-surface-600">
              <ShieldCheck className="h-3 w-3 text-emerald-400/70" />
              {t('feedback.version')} v{packageJson.version}
            </div>
          </div>
        )}
        <button
          onClick={() => setFeedbackOpen((open) => !open)}
          className={clsx(
            'mb-1 flex h-10 w-full items-center gap-3 rounded-xl border px-3 text-[13px] font-medium transition-all',
            feedbackOpen
              ? 'border-primary-500/25 bg-primary-600/[0.14] text-primary-300'
              : 'border-transparent text-surface-400 hover:bg-white/[0.045] hover:text-white',
          )}
          aria-expanded={feedbackOpen}
        >
          <MessageSquareText className="h-[17px] w-[17px]" />
          <span className="flex-1 text-left">{t('feedback.entry')}</span>
          <ExternalLink className="h-3.5 w-3.5 text-surface-600" />
        </button>
        <NavItem to="/settings" icon={<Settings className="h-[17px] w-[17px]" />} label={t('nav.settings')} />
      </div>
    </aside>
  );
};

const FeedbackAction: React.FC<{ icon: React.ReactNode; label: string; hint: string; onClick: () => void }> = ({ icon, label, hint, onClick }) => (
  <button onClick={onClick} className="group flex w-full items-center gap-3 rounded-xl px-2.5 py-2 text-left transition-colors hover:bg-primary-500/10">
    <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-white/[0.045] text-surface-400 transition-colors group-hover:bg-primary-500/15 group-hover:text-primary-300">{icon}</span>
    <span className="min-w-0 flex-1">
      <span className="block text-xs font-medium text-surface-200">{label}</span>
      <span className="mt-0.5 block truncate text-[10px] text-surface-600">{hint}</span>
    </span>
    <ExternalLink className="h-3 w-3 text-surface-600 transition-colors group-hover:text-primary-300" />
  </button>
);

function formatCount(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return n.toString();
}

function getSourceName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export default Sidebar;
