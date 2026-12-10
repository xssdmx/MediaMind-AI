import React from 'react';
import { useState } from 'react';
import { X, FolderPlus, Loader2, HardDrive, FileImage, FileVideo, ShieldCheck } from 'lucide-react';
import { addSource, pickDirectory, listSources, scanSource } from '../api';
import { useSourcesStore, useUIStore } from '../stores';
import { useT } from '../i18n';

/**
 * Two-step "add source" flow:
 *  1. select a folder (browse or type a path)
 *  2. confirm what will be imported, then add + scan in the background
 *
 * The background scan is started by the backend and survives the modal being
 * closed, so closing this dialog during a scan does not interrupt it.
 */
const AddSourceModal: React.FC = () => {
  const t = useT();
  const { showAddSource, toggleAddSource } = useUIStore();
  const { setSources } = useSourcesStore();
  const [step, setStep] = useState<'select' | 'confirm'>('select');
  const [customPath, setCustomPath] = useState('');
  const [scanning, setScanning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedName, setSelectedName] = useState('');

  if (!showAddSource) return null;

  const handlePick = async () => {
    setError(null);
    const path = await pickDirectory();
    if (path) {
      setCustomPath(path);
      const folderName = path.split(/[\\/]/).pop() || path;
      setSelectedName(folderName);
    }
  };

  const handleNext = () => {
    if (!customPath.trim()) {
      setError(t('Please select or enter a valid directory path'));
      return;
    }
    setError(null);
    setStep('confirm');
  };

  const handleAdd = async () => {
    if (scanning) return;
    setScanning(true);
    setError(null);

    try {
      const result = await addSource(customPath.trim(), selectedName || undefined);

      if (result.success && result.source_id) {
        // Close first so the scan runs in the background and the grid stays usable.
        toggleAddSource(false);
        const sources = await listSources();
        setSources(sources);
        // Fire-and-forget: the backend spawns the scan and returns immediately.
        scanSource(result.source_id).catch(() => {});
      } else {
        setError(result.message || t('Failed to add source'));
      }
    } catch (err: any) {
      setError(err?.message ?? String(err));
    } finally {
      setScanning(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
      {/* Backdrop */}
      <div
        className="absolute inset-0 bg-black/70 backdrop-blur-sm"
        onClick={() => toggleAddSource(false)}
      />

      {/* Modal */}
      <div className="relative w-full max-w-md bg-surface-900 border border-surface-700 rounded-2xl shadow-2xl overflow-hidden">
        {/* Header */}
        <div className="flex items-center justify-between p-5 border-b border-surface-800">
          <div className="flex items-center gap-3">
            <div className="w-10 h-10 rounded-xl bg-primary-500/20 flex items-center justify-center">
              <FolderPlus className="w-5 h-5 text-primary-400" />
            </div>
            <div>
              <h2 className="text-white font-semibold">{t('Add Media Source')}</h2>
              <p className="text-surface-500 text-xs">
                {step === 'select' ? t('Step 1 · Select a folder') : t('Step 2 · Confirm import')}
              </p>
            </div>
          </div>
          <button
            onClick={() => toggleAddSource(false)}
            className="p-2 rounded-lg hover:bg-surface-800 text-surface-400 hover:text-white transition-colors"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Content */}
        <div className="p-5 space-y-4">
          {step === 'select' ? (
            <>
              <button
                onClick={handlePick}
                className="w-full flex items-center justify-center gap-3 bg-surface-800 hover:bg-surface-700 text-white py-3.5 rounded-xl font-medium transition-colors"
              >
                <HardDrive className="w-5 h-5" />
                {t('Browse to a folder...')}
              </button>

              <div className="flex items-center gap-3">
                <div className="flex-1 h-px bg-surface-800" />
                <span className="text-xs text-surface-600">{t('OR')}</span>
                <div className="flex-1 h-px bg-surface-800" />
              </div>

              <div>
                <label className="text-xs text-surface-500 mb-1.5 block">{t('Directory path')}</label>
                <input
                  type="text"
                  value={customPath}
                  onChange={(e) => setCustomPath(e.target.value)}
                  placeholder="/path/to/your/media/folder"
                  className="w-full bg-surface-800 border border-surface-700 focus:border-primary-500 rounded-lg px-4 py-2.5 text-white outline-none transition-colors text-sm"
                />
              </div>

              <div>
                <label className="text-xs text-surface-500 mb-1.5 block">
                  {t('Display name (optional)')}
                </label>
                <input
                  type="text"
                  value={selectedName}
                  onChange={(e) => setSelectedName(e.target.value)}
                  placeholder={t('My Vacation Photos')}
                  className="w-full bg-surface-800 border border-surface-700 focus:border-primary-500 rounded-lg px-4 py-2.5 text-white outline-none transition-colors text-sm"
                />
              </div>

              {error && (
                <div className="bg-red-500/10 border border-red-500/30 text-red-400 text-sm p-3 rounded-lg">
                  {error}
                </div>
              )}
            </>
          ) : (
            <>
              <div className="bg-surface-800/50 rounded-lg p-3 space-y-2 text-sm">
                <div>
                  <p className="text-surface-500 text-xs mb-0.5">{t('Name')}</p>
                  <p className="text-surface-200">{selectedName || t('Unnamed source')}</p>
                </div>
                <div>
                  <p className="text-surface-500 text-xs mb-0.5">{t('Full path')}</p>
                  <p className="text-surface-200 break-all text-xs">{customPath}</p>
                </div>
              </div>

              <div className="bg-surface-800/30 border border-surface-700/50 rounded-lg p-3 text-xs text-surface-500 space-y-1.5">
                <p className="flex items-center gap-1.5 text-surface-400">
                  <FileImage className="w-3.5 h-3.5" />{' '}
                  {t('Images: JPG, PNG, HEIC, WebP, BMP, TIFF, AVIF')}
                </p>
                <p className="flex items-center gap-1.5 text-surface-400">
                  <FileVideo className="w-3.5 h-3.5" />{' '}
                  {t('Videos: MP4, MOV, AVI, MKV, WEBM, M4V')}
                </p>
                <p>{t('Subfolders are included; hidden files and system directories are skipped.')}</p>
                <p className="flex items-center gap-1.5 text-green-400/80">
                  <ShieldCheck className="w-3.5 h-3.5" />{' '}
                  {t('Original files are read-only — never moved or modified.')}
                </p>
              </div>

              {error && (
                <div className="bg-red-500/10 border border-red-500/30 text-red-400 text-sm p-3 rounded-lg">
                  {error}
                </div>
              )}
            </>
          )}
        </div>

        {/* Footer */}
        <div className="flex items-center justify-between gap-3 p-5 border-t border-surface-800 bg-surface-900/50">
          {step === 'confirm' ? (
            <button
              onClick={() => setStep('select')}
              className="px-4 py-2 rounded-lg text-surface-400 hover:text-white hover:bg-surface-800 transition-colors"
            >
              {t('Back')}
            </button>
          ) : (
            <span />
          )}
          <div className="flex items-center gap-3">
            <button
              onClick={() => toggleAddSource(false)}
              className="px-4 py-2 rounded-lg text-surface-400 hover:text-white hover:bg-surface-800 transition-colors"
            >
              {t('Cancel')}
            </button>
            {step === 'select' ? (
              <button
                onClick={handleNext}
                disabled={!customPath.trim()}
                className="bg-primary-600 hover:bg-primary-500 disabled:bg-surface-700 disabled:text-surface-500 text-white px-5 py-2 rounded-lg font-medium transition-colors"
              >
                {t('Next')}
              </button>
            ) : (
              <button
                onClick={handleAdd}
                disabled={scanning}
                className="flex items-center gap-2 bg-primary-600 hover:bg-primary-500 disabled:bg-surface-700 disabled:text-surface-500 text-white px-5 py-2 rounded-lg font-medium transition-colors"
              >
                {scanning ? (
                  <>
                    <Loader2 className="w-4 h-4 animate-spin" />
                    {t('Adding...')}
                  </>
                ) : (
                  <>{t('Add & Scan')}</>
                )}
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};

export default AddSourceModal;
