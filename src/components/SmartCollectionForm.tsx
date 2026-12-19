import React, { useEffect, useMemo, useState } from 'react';
import { useT } from '../i18n';
import {
  createSmartCollection,
  listPeople,
  previewSmartCollection,
  updateSmartCollection,
} from '../api';
import {
  PersonSummary,
  SmartCollection,
  SmartCollectionRules,
  SmartCollectionWithCount,
} from '../types';

const MEDIA_TYPES = ['photo', 'video', 'audio'] as const;

const inputClass =
  'w-full rounded-xl border border-white/[0.08] bg-surface-900/80 px-3.5 py-2.5 text-sm text-white outline-none transition-all placeholder:text-surface-600 focus:border-primary-500';

interface SmartCollectionFormProps {
  /** Editing an existing collection; omitted when creating a new one. */
  initial?: SmartCollection | null;
  onSaved: (collection: SmartCollectionWithCount) => void;
  onCancel: () => void;
}

const toDateInput = (timestamp: number | null) => {
  if (!timestamp) return '';
  const date = new Date(timestamp * 1000);
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const day = String(date.getDate()).padStart(2, '0');
  return `${date.getFullYear()}-${month}-${day}`;
};

const fromDateInput = (value: string, endOfDay: boolean) => {
  if (!value) return null;
  const time = new Date(`${value}T${endOfDay ? '23:59:59' : '00:00:00'}`).getTime();
  return Number.isNaN(time) ? null : Math.floor(time / 1000);
};

/** Rule editor shared by "new" and "edit" flows. */
const SmartCollectionForm: React.FC<SmartCollectionFormProps> = ({
  initial,
  onSaved,
  onCancel,
}) => {
  const t = useT();
  const [name, setName] = useState(initial?.name ?? '');
  const [mediaTypes, setMediaTypes] = useState<string[]>(initial?.rules.media_types ?? []);
  const [tags, setTags] = useState((initial?.rules.tags ?? []).join(', '));
  const [dateFrom, setDateFrom] = useState(toDateInput(initial?.rules.date_from ?? null));
  const [dateTo, setDateTo] = useState(toDateInput(initial?.rules.date_to ?? null));
  const [folder, setFolder] = useState(initial?.rules.folder ?? '');
  const [personIds, setPersonIds] = useState<number[]>(initial?.rules.person_ids ?? []);
  const [tagMatchAll, setTagMatchAll] = useState(initial?.rules.tag_match_all ?? false);
  const [hasSubtitles, setHasSubtitles] = useState(initial?.rules.has_subtitles ?? false);
  const [autoUpdate, setAutoUpdate] = useState(initial?.auto_update ?? true);
  const [people, setPeople] = useState<PersonSummary[]>([]);
  const [preview, setPreview] = useState<number | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => {
    listPeople(200, 0)
      .then(setPeople)
      .catch(() => setPeople([]));
  }, []);

  const rules: SmartCollectionRules = useMemo(
    () => ({
      media_types: mediaTypes,
      tags: tags
        .split(/[,，]/)
        .map((tag) => tag.trim())
        .filter(Boolean),
      date_from: fromDateInput(dateFrom, false),
      date_to: fromDateInput(dateTo, true),
      folder: folder.trim() ? folder.trim() : null,
      person_ids: personIds,
      tag_match_all: tagMatchAll,
      has_subtitles: hasSubtitles,
    }),
    [mediaTypes, tags, dateFrom, dateTo, folder, personIds, tagMatchAll, hasSubtitles],
  );

  // Live count so the rule feels concrete while it is edited.
  useEffect(() => {
    let cancelled = false;
    const timer = setTimeout(() => {
      previewSmartCollection(rules)
        .then((count) => {
          if (!cancelled) setPreview(count);
        })
        .catch(() => {
          if (!cancelled) setPreview(null);
        });
    }, 300);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [rules]);

  const toggleMediaType = (mediaType: string) => {
    setMediaTypes((prev) =>
      prev.includes(mediaType) ? prev.filter((v) => v !== mediaType) : [...prev, mediaType],
    );
  };

  const togglePerson = (personId: number) => {
    setPersonIds((prev) =>
      prev.includes(personId) ? prev.filter((v) => v !== personId) : [...prev, personId],
    );
  };

  const handleSave = async () => {
    if (!name.trim()) return;
    setSaving(true);
    setError('');
    try {
      const saved = initial
        ? await updateSmartCollection(initial.id, name.trim(), rules, autoUpdate)
        : await createSmartCollection(name.trim(), rules, autoUpdate);
      onSaved(saved);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  const personLabel = (person: PersonSummary) =>
    person.name || t('Person {n}', { n: person.id });

  return (
    <div className="glass-panel modal-enter mb-6 space-y-5 rounded-[20px] p-6">
      <div>
        <label className="block text-xs text-surface-400 mb-1">{t('Name')}</label>
        <input
          type="text"
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder={t('Smart collection name')}
          className={inputClass}
          autoFocus
        />
      </div>

      <div>
        <label className="block text-xs text-surface-400 mb-1">{t('Media type')}</label>
        <div className="flex flex-wrap gap-2">
          {MEDIA_TYPES.map((mediaType) => (
            <button
              key={mediaType}
              type="button"
              onClick={() => toggleMediaType(mediaType)}
              className={
                mediaTypes.includes(mediaType)
                  ? 'rounded-xl bg-primary-600 px-3.5 py-2 text-xs font-medium text-white shadow-glow'
                  : 'px-3 py-1.5 rounded-lg text-sm bg-surface-900 border border-surface-700 text-surface-300 hover:text-white'
              }
            >
              {t(mediaType === 'photo' ? 'Photo' : mediaType === 'video' ? 'Video' : 'Audio')}
            </button>
          ))}
        </div>
      </div>

      <div>
        <label className="block text-xs text-surface-400 mb-1">
          {t('Tags (comma separated)')}
        </label>
        <input
          type="text"
          value={tags}
          onChange={(e) => setTags(e.target.value)}
          placeholder={t('Beach, Mountains, Sunset')}
          className={inputClass}
        />
        <label className="mt-2 flex items-center gap-2 text-xs text-surface-400">
          <input
            type="checkbox"
            checked={tagMatchAll}
            onChange={(e) => setTagMatchAll(e.target.checked)}
            className="accent-primary-500"
          />
          {t('Require every tag (otherwise any tag matches)')}
        </label>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <div>
          <label className="block text-xs text-surface-400 mb-1">{t('Date from')}</label>
          <input
            type="date"
            value={dateFrom}
            onChange={(e) => setDateFrom(e.target.value)}
            className={inputClass}
          />
        </div>
        <div>
          <label className="block text-xs text-surface-400 mb-1">{t('Date to')}</label>
          <input
            type="date"
            value={dateTo}
            onChange={(e) => setDateTo(e.target.value)}
            className={inputClass}
          />
        </div>
      </div>

      <div>
        <label className="block text-xs text-surface-400 mb-1">{t('Folder (optional)')}</label>
        <input
          type="text"
          value={folder}
          onChange={(e) => setFolder(e.target.value)}
          placeholder={t('Travel/2023')}
          className={inputClass}
        />
      </div>

      {people.length > 0 && (
        <div>
          <label className="block text-xs text-surface-400 mb-1">{t('People (optional)')}</label>
          <div className="flex flex-wrap gap-2 max-h-32 overflow-y-auto">
            {people.map((person) => (
              <button
                key={person.id}
                type="button"
                onClick={() => togglePerson(person.id)}
                className={
                  personIds.includes(person.id)
                    ? 'rounded-xl bg-primary-600 px-3.5 py-2 text-xs font-medium text-white shadow-glow'
                    : 'px-3 py-1.5 rounded-lg text-sm bg-surface-900 border border-surface-700 text-surface-300 hover:text-white'
                }
              >
                {personLabel(person)}
              </button>
            ))}
          </div>
        </div>
      )}

      <div className="space-y-2">
        <label className="flex items-start gap-2 text-sm text-surface-300">
          <input
            type="checkbox"
            checked={autoUpdate}
            onChange={(e) => setAutoUpdate(e.target.checked)}
            className="mt-0.5 accent-primary-500"
          />
          <span>
            {t('Auto update')}
            <span className="block text-xs text-surface-500">
              {t(
                'On: rules are re-evaluated every time the collection is opened. Off: matches are saved as a snapshot.',
              )}
            </span>
          </span>
        </label>
        <label className="flex items-center gap-2 text-sm text-surface-300">
          <input
            type="checkbox"
            checked={hasSubtitles}
            onChange={(e) => setHasSubtitles(e.target.checked)}
            className="accent-primary-500"
          />
          {t('Only assets with subtitles')}
        </label>
      </div>

      {error && <div className="text-sm text-red-400">{error}</div>}

      <div className="flex flex-wrap items-center gap-3 pt-1">
        <button
          onClick={handleSave}
          disabled={!name.trim() || saving}
          className="bg-primary-600 hover:bg-primary-500 text-white px-4 py-2 rounded-lg text-sm disabled:bg-surface-700 disabled:text-surface-500"
        >
          {saving ? t('Saving…') : initial ? t('Save') : t('Create')}
        </button>
        <button onClick={onCancel} className="text-surface-400 hover:text-white px-3 py-2 text-sm">
          {t('Cancel')}
        </button>
        <div className="flex-1" />
        <span className="text-xs text-surface-400">
          {preview === null
            ? t('Checking matches…')
            : t('Matches {n} assets right now', { n: preview })}
        </span>
      </div>
    </div>
  );
};

export default SmartCollectionForm;
