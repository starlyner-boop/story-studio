import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { Button } from '../../components/common/Button.jsx';
import { TechnicalDetail } from '../../components/common/UserMessage.jsx';
import { presentStoredError, presentUserMessage } from '../../i18n/userMessage.js';
import { isTauriRuntime } from '../../utils/tauriRuntime';

/**
 * Clé XXTEA personnelle des packs au format appareil. Elle est gardée côté
 * Rust, qui ne renvoie que sa forme masquée ; elle n'est jamais conservée ici.
 */
export function PackUserKey({ bridge = { invoke, openDialog } }) {
  const { t } = useTranslation('settings');
  const [masked, setMasked] = useState(null);
  const [text, setText] = useState('');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState(null);

  useEffect(() => {
    if (!isTauriRuntime()) return undefined;
    let active = true;
    bridge.invoke('pack_user_key_status').then(value => { if (active) setMasked(value ?? null); }).catch(() => {});
    return () => { active = false; };
  }, [bridge]);

  async function run(action) {
    setBusy(true); setNotice(null);
    try {
      const value = await action();
      if (value === undefined) return;
      setMasked(value);
      setText('');
      setNotice(value ? { state: 'ok', message: { key: 'settings:packKey.reanalyze.hint' } } : null);
    } catch (error) {
      setNotice({ state: 'error', message: { userMessage: error, codedOnly: true } });
    } finally { setBusy(false); }
  }

  const loadFile = () => run(async () => {
    const path = await bridge.openDialog({ multiple: false, directory: false, title: t('settings:packKey.file.title') });
    if (!path) return undefined;
    return bridge.invoke('pack_user_key_load_file', { path });
  });
  const applyText = () => run(() => bridge.invoke('pack_user_key_set', { text }));
  const clear = () => run(async () => { await bridge.invoke('pack_user_key_clear'); return null; });

  return <>
    <div className="opts-row">
      <div className="opts-row-info">
        <div className="opts-row-label">{t('settings:packKey.label')}</div>
        <div className="opts-row-sub">{t('settings:packKey.description')}</div>
        <div className="opts-row-sub">{masked ? t('settings:packKey.status.loaded', { key: masked }) : t('settings:packKey.status.none')}</div>
      </div>
      <Button disabled={busy} onClick={() => void loadFile()}>{t('settings:packKey.file.action')}</Button>
      {masked && <Button disabled={busy} onClick={() => void clear()}>{t('settings:packKey.clear.action')}</Button>}
    </div>
    <div className="opts-row">
      <input
        className="xtts-input"
        type="password"
        autoComplete="off"
        spellCheck={false}
        aria-label={t('settings:packKey.label')}
        placeholder={t('settings:packKey.text.placeholder')}
        value={text}
        onChange={event => setText(event.target.value)}
      />
      <Button disabled={busy || !text.trim()} onClick={() => void applyText()}>{t('settings:packKey.text.action')}</Button>
    </div>
    {notice && <div className={`info-box ${notice.state === 'error' ? 'warn' : ''}`} aria-live="polite">
      {presentStoredError(notice.message)}
      {notice.state === 'error' && <TechnicalDetail value={presentUserMessage(notice.message.userMessage).technicalDetail} />}
    </div>}
  </>;
}
