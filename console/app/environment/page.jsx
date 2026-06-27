'use client';

import { useState, useEffect, useCallback } from 'react';
import Link from 'next/link';
import LangSwitcher from '../../components/LangSwitcher';
import { useTranslation } from '../../i18n/context';
import * as api from '../../lib/api';

export default function EnvironmentPage() {
  const { t } = useTranslation();
  const [envStatus, setEnvStatus] = useState(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState(null);
  const [installing, setInstalling] = useState({});
  const [toast, setToast] = useState(null);

  const showToast = useCallback((type, text) => {
    setToast({ type, text });
    setTimeout(() => setToast(null), 4000);
  }, []);

  const handleInstall = async (toolName) => {
    setInstalling(prev => ({ ...prev, [toolName]: true }));
    try {
      showToast('ok', `Starting installation for ${toolName}...`);
      await api.installEnvironmentTool(toolName);
      showToast('ok', `${toolName} installed successfully!`);
      load();
    } catch (err) {
      showToast('err', `Install failed: ${err.message}`);
    } finally {
      setInstalling(prev => ({ ...prev, [toolName]: false }));
    }
  };

  const load = useCallback(async () => {
    try {
      setLoading(true);
      const status = await api.getEnvironmentStatus();
      console.log("ENV STATUS LOADED:", status);
      setEnvStatus(status);
    } catch (e) {
      console.error("ENV STATUS ERROR:", e);
      setError(e.message);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { load(); }, [load]);

  return (
    <main className="shell">
      <nav className="nav">
        <Link href="/">{t('nav.overview')}</Link>
        <Link href="/services">{t('nav.services')}</Link>
        <Link href="/market?type=mcp">{t('nav.mcp_market')}</Link>
        <Link href="/market?type=skills">{t('nav.skills_market')}</Link>
        <Link href="/runtime">{t('nav.runtime')}</Link>
        <Link href="/connectors">{t('nav.connectors')}</Link>
        <Link href="/environment" className="active">{t('nav.settings')}</Link>
        <LangSwitcher />
      </nav>

      <div className="p-8 max-w-7xl mx-auto font-sans">
        <div className="flex justify-between items-center mb-8">
          <div>
            <h1 className="text-4xl font-bold text-gray-900 tracking-tight">{t('nav.settings')} / Environment Config</h1>
            <p className="text-gray-500 mt-2">Manage local toolchains for running MCP servers.</p>
          </div>
          <div className="space-x-4">
            <button onClick={load} className="px-4 py-2 bg-blue-600 text-white rounded-xl hover:bg-blue-700 transition-colors shadow-sm">
              Refresh
            </button>
          </div>
        </div>

      {error && (
        <div className="p-4 bg-red-50 text-red-700 rounded-xl mb-6 border border-red-100 flex justify-between items-center">
          {error}
          <button onClick={() => setError(null)} className="text-red-400 hover:text-red-600">×</button>
        </div>
      )}

      {loading ? (
        <div className="flex justify-center p-12">
          <div className="animate-spin rounded-full h-8 w-8 border-b-2 border-blue-600"></div>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
          {envStatus?.tools.map(tool => (
            <div key={tool.name} className="bg-white border rounded-2xl p-6 shadow-sm hover:shadow-md transition-shadow">
              <div className="flex items-start justify-between mb-4">
                <div className="flex items-center space-x-3">
                  <div className={`w-10 h-10 rounded-full flex items-center justify-center ${tool.installed ? 'bg-green-100 text-green-600' : 'bg-red-100 text-red-600'}`}>
                    {tool.installed ? (
                      <svg className="w-6 h-6" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M5 13l4 4L19 7" /></svg>
                    ) : (
                      <svg className="w-6 h-6" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M6 18L18 6M6 6l12 12" /></svg>
                    )}
                  </div>
                  <div>
                    <h3 className="font-semibold text-lg text-gray-900">{tool.name}</h3>
                    <p className="text-sm text-gray-500 font-mono">{tool.version || 'Not installed'}</p>
                  </div>
                </div>
              </div>
              
              <div className="space-y-3">
                <div className="text-sm">
                  <span className="text-gray-500 block mb-1">Path:</span>
                  <span className="font-mono bg-gray-50 px-2 py-1 rounded text-gray-700 block truncate" title={tool.path || 'N/A'}>
                    {tool.path || 'N/A'}
                  </span>
                </div>
                
                <div className="text-sm">
                  <span className="text-gray-500 block mb-1">Type:</span>
                  <span className="capitalize text-gray-700">{tool.type}</span>
                </div>
              </div>

              {!tool.installed && (
                <div className="mt-6">
                  <button 
                    className="w-full py-2 bg-gray-900 text-white rounded-lg hover:bg-gray-800 transition-colors font-medium disabled:opacity-50"
                    disabled={installing[tool.name]}
                    onClick={() => handleInstall(tool.name)}
                  >
                    {installing[tool.name] ? `Installing ${tool.name}...` : `Install ${tool.name}`}
                  </button>
                </div>
              )}
            </div>
          ))}
        </div>
      )}

      {/* Toast */}
      {toast && (
        <div style={{
          position: 'fixed', bottom: 30, right: 30,
          background: toast.type === 'ok' ? 'var(--accent)' : '#c0392b',
          color: '#fff', padding: '12px 24px', borderRadius: 8,
          boxShadow: '0 10px 25px rgba(0,0,0,0.2)', zIndex: 99999,
          display: 'flex', alignItems: 'center', gap: 12
        }}>
          {toast.text}
          <button onClick={() => setToast(null)} style={{ marginLeft: 10, background: 'none', border: 'none', color: '#fff', cursor: 'pointer', fontWeight: 700 }}>✕</button>
        </div>
      )}
    </div>
    </main>
  );
}
