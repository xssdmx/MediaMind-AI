import React from 'react';
import { Link, useLocation, useNavigate } from 'react-router-dom';
import { listen } from '@tauri-apps/api/event';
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
} from 'lucide-react';
import { useSourcesStore, useUIStore, useAssetsStore } from '../stores';
import { removeSource, listSources, getStats, scanSource, toggleSourceEnabled } from '../api';
import { useT } from '../i18n';
import clsx from 'clsx';

const NavItem: React.FC<{
  to: string;
  icon: React.ReactNode;
  label: string;
  count?: number;
}> = ({ to, icon, label, count }) => {
  const location = useLocation();
  const isActive = location.pathname === to;

  return (
    <Link
      to={to}
      className={clsx(
        'flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm font-medium transition-all',
        isActive
          ? 'bg-primary-600/20 text-primary-400'
          : 'text-surface-400 hover:text-surface-100 hover:bg-surface-800/50',
      )}
    >
      {icon}
      <span className="flex-1">{label}</span>
      {count !== undefined && count > 0 && (
        <span className="bg-surface-700 text-surface-300 px-2 py-0.5 rounded-full text-xs">
          {count}
        </span>
      )}
    </Link>
  );
};

const Sidebar: React.FC = () => {
  const t = useT();
  const { sources, setSources } = useSourcesStore();
  const { stats, toggleAddSource, sidebarCollapsed, setStats } = useUIStore();
  const navigate = useNavigate();
  const filter = useAssetsStore((s) => s.filter);
  const setFilter = useAssetsStore((s) => s.setFilter);

  const handleSelectSource = (sourceId: string) => {
    // Toggle: clicking the active source again clears the filter.
    const next = filter.sourceId === sourceId ? null : sourceId;
    setFilter({ sourceId: next, folder: null });
    navigate('/');
  };

  const handleRemoveSource = async (
    e: React.MouseEvent,
    sourceId: string,
    name: string,
  ) => {
    e.stopPropagation();
    if (
      !window.confirm(t('sidebar.removeConfirm', { name }))
    ) {
      return;
    }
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

  const handleToggleSource = async (e: React.MouseEvent, sourceId: string, enabled: boolean) => {
    e.stopPropagation();
    await toggleSourceEnabled(sourceId, enabled);
    const [sourcesData, statsData] = await Promise.all([listSources(), getStats()]);
    setSources(sourcesData);
    setStats(statsData);
    // Refresh the asset grid with the new enabled filter applied.
    useAssetsStore.getState().reset();
  };

  if (sidebarCollapsed) {
    return (
      <div className="w-16 bg-surface-900 border-r border-surface-800 flex flex-col items-center py-4 gap-2">
        <div className="w-10 h-10 rounded-lg bg-primary-600 flex items-center justify-center mb-4">
          <Search className="w-5 h-5 text-white" />
        </div>
        <Link to="/" className="p-2 rounded-lg hover:bg-surface-800" title={t('nav.allMedia')}>
          <FolderOpen className="w-5 h-5 text-surface-400" />
        </Link>
        <Link to="/search" className="p-2 rounded-lg hover:bg-surface-800" title={t('nav.search')}>
          <Search className="w-5 h-5 text-surface-400" />
        </Link>
        <Link to="/timeline" className="p-2 rounded-lg hover:bg-surface-800" title={t('nav.timeline')}>
          <Clock className="w-5 h-5 text-surface-400" />
        </Link>
        <Link to="/collections" className="p-2 rounded-lg hover:bg-surface-800" title={t('nav.collections')}>
          <Layers className="w-5 h-5 text-surface-400" />
        </Link>
        <Link to="/people" className="p-2 rounded-lg hover:bg-surface-800" title={t('nav.people')}>
          <Users className="w-5 h-5 text-surface-400" />
        </Link>
        <div className="flex-1" />
        <Link to="/settings" className="p-2 rounded-lg hover:bg-surface-800" title={t('nav.settings')}>
          <Settings className="w-5 h-5 text-surface-400" />
        </Link>
      </div>
    );
  }

  return (
    <div className="w-64 bg-surface-900 border-r border-surface-800 flex flex-col h-full">
      {/* Logo */}
      <div className="p-4 flex items-center gap-3 border-b border-surface-800">
        <div className="w-9 h-9 rounded-lg bg-gradient-to-br from-primary-500 to-primary-700 flex items-center justify-center">
          <Search className="w-5 h-5 text-white" />
        </div>
        <div>
          <h1 className="text-white font-semibold text-sm">MediaMind AI</h1>
          <p className="text-surface-500 text-xs">{t('nav.localFirst')}</p>
        </div>
      </div>

      {/* Stats Overview */}
      {stats && (
        <div className="p-4 border-b border-surface-800">
          <div className="grid grid-cols-2 gap-3 text-center">
            <div>
              <div className="text-xl font-semibold text-white">
                {formatCount(stats.asset_count)}
              </div>
              <div className="text-xs text-surface-500">{t('sidebar.assets')}</div>
            </div>
            <div>
              <div className="text-xl font-semibold text-white">
                {stats.indexed_count}
              </div>
              <div className="text-xs text-surface-500">{t('sidebar.indexed')}</div>
            </div>
          </div>
        </div>
      )}

      {/* Main Navigation */}
      <nav className="p-3 space-y-1">
        <NavItem
          to="/"
          icon={<FolderOpen className="w-4 h-4" />}
          label={t('nav.allMedia')}
          count={stats?.asset_count}
        />
        <NavItem
          to="/search"
          icon={<Search className="w-4 h-4" />}
          label={t('nav.search')}
        />
        <NavItem
          to="/timeline"
          icon={<Clock className="w-4 h-4" />}
          label={t('nav.timeline')}
        />
        <NavItem
          to="/favorites"
          icon={<Heart className="w-4 h-4" />}
          label={t('nav.favorites')}
        />
        <NavItem
          to="/collections"
          icon={<Layers className="w-4 h-4" />}
          label={t('nav.collections')}
        />
        <NavItem
          to="/people"
          icon={<Users className="w-4 h-4" />}
          label={t('nav.people')}
        />
        <NavItem
          to="/duplicates"
          icon={<Trash2 className="w-4 h-4" />}
          label={t('nav.duplicates')}
        />
        <NavItem
          to="/sources"
          icon={<HardDrive className="w-4 h-4" />}
          label={t('nav.sources')}
        />
        <NavItem
          to="/tasks"
          icon={<ListChecks className="w-4 h-4" />}
          label={t('nav.tasks')}
        />
      </nav>

      {/* Sources Section */}
      <div className="flex-1 overflow-auto">
        <div className="px-3 py-2">
          <div className="flex items-center justify-between mb-2">
            <h3 className="text-xs font-semibold text-surface-500 uppercase tracking-wider">
              {t('sidebar.sources')}
            </h3>
            <button
              onClick={() => toggleAddSource()}
              className="p-1 rounded hover:bg-surface-800 text-surface-500 hover:text-primary-400 transition-colors"
            >
              <Plus className="w-3.5 h-3.5" />
            </button>
          </div>
          <div className="space-y-1">
            {sources.map((source) => (
              <div
                key={source.source.id}
                onClick={() => handleSelectSource(source.source.id)}
                className={clsx(
                  'flex items-center gap-2 px-3 py-2 rounded-lg cursor-pointer group transition-colors',
                  filter.sourceId === source.source.id
                    ? 'bg-primary-600/20'
                    : 'hover:bg-surface-800/50',
                )}
                title={`${t('nav.allMedia')}: ${source.source.display_name || getSourceName(source.source.root_path)}`}
              >
                <input
                  type="checkbox"
                  checked={source.source.enabled !== false}
                  onChange={(e) => handleToggleSource(e as any, source.source.id, e.target.checked)}
                  onClick={(e) => e.stopPropagation()}
                  className="w-3.5 h-3.5 accent-primary-500 cursor-pointer flex-shrink-0"
                  title={source.source.enabled !== false ? t('sidebar.sourceEnabled') : t('sidebar.sourceDisabled')}
                />
                <HardDrive
                  className={clsx(
                    'w-4 h-4',
                    filter.sourceId === source.source.id
                      ? 'text-primary-400'
                      : 'text-surface-500',
                  )}
                />
                <div className={clsx('flex-1 min-w-0', source.source.enabled === false && 'opacity-40')}>
                  <p className="text-sm text-surface-300 truncate">
                    {source.source.display_name || getSourceName(source.source.root_path)}
                  </p>
                  <p className="text-xs text-surface-500">
                    {source.asset_count} {t('sidebar.files')}
                  </p>
                </div>
                <span
                  className={clsx(
                    'w-2 h-2 rounded-full',
                    source.source.status === 'online'
                      ? 'bg-green-500'
                      : 'bg-surface-600',
                  )}
                />
                <button
                  onClick={(e) => handleScanSource(e, source.source.id)}
                  disabled={scanningId === source.source.id}
                  className="p-1 rounded text-surface-500 hover:text-primary-400 hover:bg-surface-700 opacity-0 group-hover:opacity-100 transition-opacity disabled:opacity-100"
                  title={t('sidebar.scanTitle')}
                >
                  <RefreshCw
                    className={clsx(
                      'w-3.5 h-3.5',
                      scanningId === source.source.id && 'animate-spin text-primary-400',
                    )}
                  />
                </button>
                <button
                  onClick={(e) =>
                    handleRemoveSource(
                      e,
                      source.source.id,
                      source.source.display_name ||
                        getSourceName(source.source.root_path),
                    )
                  }
                  className="p-1 rounded text-surface-500 hover:text-red-400 hover:bg-surface-700 opacity-0 group-hover:opacity-100 transition-opacity"
                  title={t('sidebar.removeTitle')}
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            ))}
            {sources.length === 0 && (
              <p className="text-xs text-surface-600 px-3 py-2">
                {t('sidebar.noSources')}
              </p>
            )}
            {scanMsg && (
              <p className="text-xs text-primary-400/90 px-3 py-1.5">{scanMsg}</p>
            )}
          </div>
        </div>
      </div>

      {/* Settings */}
      <div className="p-3 border-t border-surface-800">
        <Link
          to="/settings"
          className="flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm font-medium text-surface-400 hover:text-surface-100 hover:bg-surface-800/50 transition-all"
        >
          <Settings className="w-4 h-4" />
          <span>{t('nav.settings')}</span>
        </Link>
      </div>
    </div>
  );
};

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
