import React from 'react';
import { X, Layers, Plus } from 'lucide-react';
import { addAssetsToCollection, createCollection, listCollections } from '../api';
import { useT } from '../i18n';

interface CollectionPickerProps {
  /** Assets to add to the chosen collection. */
  assetIds: number[];
  onClose: () => void;
  /** Called after a successful add so callers can show feedback. */
  onAdded?: (collectionName: string, count: number) => void;
}

/**
 * Small modal listing every collection; clicking one adds the given assets.
 * Shared by the media grid, card hover action and the detail panel so the
 * "add to collection" flow exists everywhere assets are shown.
 */
const CollectionPicker: React.FC<CollectionPickerProps> = ({ assetIds, onClose, onAdded }) => {
  const t = useT();
  const [collections, setCollections] = React.useState<
    { collection: { id: string; name: string }; item_count: number }[]
  >([]);
  const [loading, setLoading] = React.useState(true);
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState<string | null>(null);
  const [newName, setNewName] = React.useState('');
  const [creating, setCreating] = React.useState(false);

  const refresh = React.useCallback(async () => {
    setLoading(true);
    try {
      setCollections(await listCollections());
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  React.useEffect(() => {
    refresh();
  }, [refresh]);

  React.useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !busy) onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [busy, onClose]);

  const addTo = async (collectionId: string, name: string) => {
    if (busy || assetIds.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      await addAssetsToCollection(collectionId, assetIds);
      onAdded?.(name, assetIds.length);
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleCreate = async () => {
    const name = newName.trim();
    if (!name || creating) return;
    setCreating(true);
    setError(null);
    try {
      const created = await createCollection(name);
      await addTo(created.id, created.name);
    } catch (e) {
      setError(String(e));
    } finally {
      setCreating(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-[60] flex items-center justify-center bg-black/75 p-6 backdrop-blur-md"
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t('Add to collection')}
        className="modal-enter flex max-h-[70vh] w-full max-w-md flex-col overflow-hidden rounded-[24px] border border-white/[0.08] bg-surface-900 shadow-panel"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between p-4 border-b border-surface-700">
          <div>
            <h2 className="text-white font-semibold">{t('Add to collection')}</h2>
            <p className="text-xs text-surface-500 mt-0.5">
              {t('{n} selected', { n: assetIds.length })}
            </p>
          </div>
          <button onClick={onClose} className="text-surface-400 hover:text-white">
            <X className="w-5 h-5" />
          </button>
        </div>

        <div className="flex-1 overflow-auto p-2">
          {loading ? (
            <div className="text-surface-500 text-sm p-4">{t('Loading...')}</div>
          ) : collections.length === 0 ? (
            <div className="text-surface-500 text-sm p-4">
              {t('No collections yet. Create one below.')}
            </div>
          ) : (
            collections.map((c) => (
              <button
                key={c.collection.id}
                onClick={() => addTo(c.collection.id, c.collection.name)}
                disabled={busy}
                className="w-full flex items-center gap-3 px-3 py-2.5 rounded-lg hover:bg-surface-800 disabled:opacity-50 text-left transition-colors"
              >
                <Layers className="w-4 h-4 text-primary-400 flex-shrink-0" />
                <span className="flex-1 text-sm text-surface-200 truncate">
                  {c.collection.name}
                </span>
                <span className="text-xs text-surface-500">
                  {t('{n} items', { n: c.item_count })}
                </span>
              </button>
            ))
          )}
        </div>

        <div className="p-3 border-t border-surface-700">
          <div className="flex gap-2">
            <input
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && handleCreate()}
              placeholder={t('New collection name')}
              className="flex-1 bg-surface-800 border border-surface-700 rounded-lg px-3 py-2 text-sm text-white outline-none focus:border-primary-500"
            />
            <button
              onClick={handleCreate}
              disabled={!newName.trim() || creating || busy}
              className="flex items-center gap-1 bg-primary-600 hover:bg-primary-500 disabled:opacity-40 text-white text-sm px-3 py-2 rounded-lg"
            >
              <Plus className="w-4 h-4" />
              {t('Create')}
            </button>
          </div>
          {error && <p className="text-xs text-red-400 mt-2 break-all">{error}</p>}
        </div>
      </div>
    </div>
  );
};

export default CollectionPicker;
