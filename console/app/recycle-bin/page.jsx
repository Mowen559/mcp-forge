'use client';

import { useState, useEffect, useCallback } from 'react';
import Link from 'next/link';
import * as api from '../../lib/api';
import { useTranslation } from '../../i18n/context';

export default function RecycleBinPage() {
  const { t } = useTranslation();
  const [deletedServices, setDeletedServices] = useState([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState(null);
  const [processing, setProcessing] = useState(null);

  const load = useCallback(async () => {
    try {
      setLoading(true);
      const svcs = await api.getDeletedServices();
      setDeletedServices(svcs);
    } catch (e) {
      setError(e.message);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { load(); }, [load]);

  const handleRestore = async (id) => {
    if (!window.confirm(t('recycle.confirm_restore'))) return;
    setProcessing(id);
    try {
      await api.restoreService(id);
      await load();
    } catch (e) {
      alert(t('recycle.restore_failed') + e.message);
    } finally {
      setProcessing(null);
    }
  };

  const handleForceDelete = async (id) => {
    if (!window.confirm(t('recycle.confirm_delete'))) return;
    setProcessing(id);
    try {
      await api.forceDeleteService(id);
      await load();
    } catch (e) {
      alert(t('recycle.delete_failed') + e.message);
    } finally {
      setProcessing(null);
    }
  };

  return (
    <main style={{ padding: 24, maxWidth: 1200, margin: '0 auto' }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 24 }}>
        <h1 style={{ margin: 0, fontSize: 24, display: 'flex', alignItems: 'center', gap: 8 }}>
          <Link href="/services" style={{ textDecoration: 'none', color: 'var(--primary)' }}>{t('recycle.back')}</Link>
          <span style={{ color: 'var(--muted)', margin: '0 8px' }}>/</span>
          🗑️ {t('recycle.title')}
        </h1>
      </div>

      {loading && <div style={{ textAlign: 'center', padding: 24, color: 'var(--muted)' }}>{t('common.loading')}</div>}
      {error && <p className="error">{t('common.error_prefix')} {error}</p>}

      {!loading && !error && (
        <div>
          {deletedServices.length === 0 ? (
            <div className="card" style={{ textAlign: 'center', padding: 48, color: 'var(--muted)' }}>
              {t('recycle.empty')}
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
              {deletedServices.map(svc => (
                <div key={svc.id} className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                  <div>
                    <h3 style={{ margin: '0 0 8px 0', fontSize: 18 }}>
                      {svc.display_name} <span style={{ color: 'var(--muted)', fontSize: 14 }}>({svc.name})</span>
                    </h3>
                    <div style={{ fontSize: 13, color: 'var(--muted)', display: 'flex', gap: 16 }}>
                      <span><strong>{t('recycle.type')}</strong> {svc.service_type}</span>
                      <span><strong>{t('recycle.id')}</strong> {svc.id}</span>
                      <span><strong>{t('recycle.deleted_at')}</strong> {new Date(svc.deleted_at).toLocaleString()}</span>
                    </div>
                  </div>
                  <div style={{ display: 'flex', gap: 8 }}>
                    <button 
                      className="btn-primary" 
                      onClick={() => handleRestore(svc.id)}
                      disabled={processing === svc.id}
                    >
                      {processing === svc.id ? t('recycle.btn_restoring') : t('recycle.btn_restore')}
                    </button>
                    <button 
                      className="btn-secondary" 
                      onClick={() => handleForceDelete(svc.id)}
                      disabled={processing === svc.id}
                      style={{ color: 'var(--error)' }}
                    >
                      {processing === svc.id ? t('recycle.btn_deleting') : t('recycle.btn_delete')}
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </main>
  );
}
