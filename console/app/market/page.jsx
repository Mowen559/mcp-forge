'use client';

import React, { useState, useEffect, useRef, useCallback, Suspense } from 'react';
import { useTranslation } from '../../i18n/context';
import { useSearchParams } from 'next/navigation';
import Link from 'next/link';
import LangSwitcher from '../../components/LangSwitcher';
import * as api from '../../lib/api';

function DeployModal({ item, onClose, onConfirm, t }) {
  const [loading, setLoading] = useState(true);
  const [config, setConfig] = useState({
    command: item.command || 'npm',
    args_json: item.args_json || '["start"]',
    env: {}
  });

  useEffect(() => {
    if (item.type !== 'mcp') {
      setLoading(false);
      return;
    }
    // Fetch smart defaults for MCP
    api.parseGithubMcp(item.html_url).then(res => {
      const newConfig = { ...config };
      if (res.run_command) {
        const parts = res.run_command.split(' ');
        newConfig.command = parts[0];
        newConfig.args_json = JSON.stringify(parts.slice(1));
      }
      if (res.env_keys && res.env_keys.length > 0) {
        res.env_keys.forEach(k => { newConfig.env[k] = ''; });
      }
      setConfig(newConfig);
    }).catch(err => {
      console.error('Failed to parse github mcp', err);
    }).finally(() => {
      setLoading(false);
    });
  }, [item]);

  return (
    <div style={{ position: 'fixed', top: 0, left: 0, right: 0, bottom: 0, background: 'rgba(0,0,0,0.5)', display: 'flex', alignItems: 'center', justifyContent: 'center', zIndex: 1000 }}>
      <div className="card" style={{ width: 500, maxWidth: '90%', background: 'var(--bg)', border: '1px solid var(--line)' }}>
        <h3 style={{ marginTop: 0 }}>Configure Deployment: {item.name}</h3>
        {loading ? (
          <p className="muted">Analyzing repository...</p>
        ) : (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            {item.type === 'mcp' && (
              <>
                <div>
                  <label className="muted" style={{ display: 'block', fontSize: 12, marginBottom: 4 }}>Command</label>
                  <input className="input" value={config.command} onChange={e => setConfig({...config, command: e.target.value})} style={{ width: '100%', padding: 8, borderRadius: 4, border: '1px solid var(--line)', background: 'var(--bg)', color: 'var(--fg)' }} />
                </div>
                <div>
                  <label className="muted" style={{ display: 'block', fontSize: 12, marginBottom: 4 }}>Arguments (JSON Array)</label>
                  <input className="input" value={config.args_json} onChange={e => setConfig({...config, args_json: e.target.value})} style={{ width: '100%', padding: 8, borderRadius: 4, border: '1px solid var(--line)', background: 'var(--bg)', color: 'var(--fg)' }} />
                </div>
                <div>
                  <label className="muted" style={{ display: 'block', fontSize: 12, marginBottom: 4 }}>Environment Variables</label>
                  {Object.keys(config.env).length === 0 ? (
                    <p style={{ fontSize: 13, margin: 0, color: 'var(--muted)' }}>No required variables detected.</p>
                  ) : (
                    <div style={{ display: 'grid', gap: 8 }}>
                      {Object.entries(config.env).map(([k, v]) => (
                        <div key={k} style={{ display: 'flex', gap: 8 }}>
                          <span style={{ fontSize: 13, width: 150, overflow: 'hidden', textOverflow: 'ellipsis' }}>{k}</span>
                          <input type="text" placeholder="Value" value={v} onChange={e => setConfig({...config, env: {...config.env, [k]: e.target.value}})} style={{ flex: 1, padding: '4px 8px', borderRadius: 4, border: '1px solid var(--line)', background: 'var(--bg)', color: 'var(--fg)' }} />
                        </div>
                      ))}
                    </div>
                  )}
                  <button className="btn" onClick={() => {
                    const key = prompt('New Environment Variable Key:');
                    if (key && !config.env[key]) setConfig({...config, env: {...config.env, [key]: ''}});
                  }} style={{ background: 'none', border: '1px solid var(--line)', color: 'var(--fg)', padding: '4px 8px', borderRadius: 4, marginTop: 8, cursor: 'pointer', fontSize: 12 }}>+ Add Env Var</button>
                </div>
              </>
            )}
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 12, marginTop: 16 }}>
              <button className="btn" style={{ background: 'var(--line)', color: 'var(--fg)' }} onClick={onClose}>Cancel</button>
              <button className="btn" onClick={() => onConfirm(config)}>Confirm & Deploy</button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

function MarketContent() {
  const { t } = useTranslation();
  const searchParams = useSearchParams();
  const typeParam = searchParams.get('type') || 'mcp';
  
  const [activeTab, setActiveTab] = useState(typeParam);
  
  useEffect(() => {
    setActiveTab(typeParam);
  }, [typeParam]);
  
  const [searchQuery, setSearchQuery] = useState('');
  const [items, setItems] = useState([]);
  const [page, setPage] = useState(1);
  const [loading, setLoading] = useState(false);
  const [hasMore, setHasMore] = useState(true);
  const [installingId, setInstallingId] = useState(null);
  const [deployModalItem, setDeployModalItem] = useState(null);
  const [marketError, setMarketError] = useState(null);   // { message, hint, rate_limited }
  const [toast, setToast] = useState(null);               // { type: 'ok'|'err', text }
  
  const observerRef = useRef(null);
  const [debouncedQuery, setDebouncedQuery] = useState('');

  // Debounce search query
  useEffect(() => {
    const handler = setTimeout(() => {
      setDebouncedQuery(searchQuery);
    }, 500);
    return () => clearTimeout(handler);
  }, [searchQuery]);

  // Reset and fetch when tab or query changes
  useEffect(() => {
    setItems([]);
    setPage(1);
    setHasMore(true);
    fetchData(1, debouncedQuery, activeTab, true);
  }, [activeTab, debouncedQuery]);

  // Fetch more when page increments
  useEffect(() => {
    if (page > 1) {
      fetchData(page, debouncedQuery, activeTab, false);
    }
  }, [page]);

  const fetchData = async (pageNum, query, type, isReset) => {
    if (loading) return;
    setLoading(true);
    if (isReset) setMarketError(null);
    try {
      const data = await api.getMarket(type, query, pageNum);

      if (data.rate_limited) {
        setMarketError({ message: data.error, hint: data.hint, rate_limited: true });
        if (isReset) setItems([]);
        return;
      }
      if (data.error) {
        setMarketError({ message: data.error, hint: null, rate_limited: false });
        if (isReset) setItems([]);
        return;
      }

      setItems(prev => isReset ? data.items : [...prev, ...data.items]);
      setHasMore(data.has_more);
    } catch (err) {
      console.error(err);
      setMarketError({ message: err.message, hint: null, rate_limited: false });
      if (isReset) setItems([]);
    } finally {
      setLoading(false);
    }
  };

  // Intersection Observer for Infinite Scroll
  const lastElementRef = useCallback(node => {
    if (loading) return;
    if (observerRef.current) observerRef.current.disconnect();
    observerRef.current = new IntersectionObserver(entries => {
      if (entries[0].isIntersecting && hasMore) {
        setPage(prev => prev + 1);
      }
    });
    if (node) observerRef.current.observe(node);
  }, [loading, hasMore]);

  const handleInstall = async (item, configOverride) => {
    setInstallingId(item.id);
    try {
      let runnerNodeId = null;
      try {
        let runners = await api.getRunners();
        if (!runners || runners.length === 0) {
          await api.registerRunner({
            node_name: 'local-runner',
            node_type: 'local',
            base_url: 'http://127.0.0.1:18181',
            host_label: 'localhost',
            capabilities: ['process-lifecycle', 'managed-local'],
          });
          runners = await api.getRunners();
        }
        if (runners && runners.length > 0) {
          const onlineRunner = runners.find(r => r.status === 'online') || runners[0];
          runnerNodeId = onlineRunner.id;
        }
      } catch (err) {
        console.warn('Could not assign runner node:', err);
      }

      const svc = await api.createService({
        tenant_id: 'default',
        project_id: 'default',
        environment: 'dev',
        service_type: item.type,
        name: item.name.toLowerCase().replace(/[^a-z0-9-]/g, '-'),
        display_name: item.name,
        description: item.description,
        tags: item.tags,
      });

      if (item.type === 'mcp') {
        const configParams = {
          mode: 'managed_local',
          transport: 'stdio',
          source_type: item.source_type,
          package_name: item.package_name,
          command: configOverride?.command || item.command,
          args_json: configOverride?.args_json || item.args_json,
          env_json: configOverride?.env ? JSON.stringify(configOverride.env) : "{}",
          git_url: item.git_url,
          git_ref: item.git_ref,
          runner_node_id: runnerNodeId,
        };
        await api.upsertMcpServiceConfig(svc.id, configParams);
        
        try {
          await api.deployRuntime(svc.id, {
            service_id: svc.id,
            service_type: 'mcp',
            source_type: item.source_type,
            source_url: item.git_url,
            package_name: item.package_name,
            env: configOverride?.env || {}
          });
        } catch (err) {
          console.warn('Auto-deploy for MCP failed:', err);
        }
      } else if (item.type === 'skills') {
        const configParams = {
          source_type: item.source_type,
          git_url: item.git_url,
          git_ref: item.git_ref,
          package_name: item.package_name,
          entry_point: item.entry_point,
        };
        await api.upsertSkillConfig(svc.id, configParams);

        try {
          await api.deploySkill(svc.id, {
            service_id: svc.id,
            service_type: 'skills',
            source_type: item.source_type,
            source_url: item.git_url,
            package_name: item.package_name,
            target_dir: `(Managed by system)`,
          });
        } catch (err) {
          console.warn('Auto-deploy for Skill failed:', err);
        }
      }

      setToast({ type: 'ok', text: `✅ ${t('market.success')} — ${item.name}` });
      loadServices();
    } catch (e) {
      setToast({ type: 'err', text: `❌ ${t('market.failed')} ${e.message}` });
    } finally {
      setInstallingId(null);
    }
  };

  return (
    <main className="shell">
      {deployModalItem && (
        <DeployModal
          item={deployModalItem}
          t={t}
          onClose={() => setDeployModalItem(null)}
          onConfirm={(configOverride) => {
            setDeployModalItem(null);
            handleInstall(deployModalItem, configOverride);
          }}
        />
      )}
      {/* Toast notification */}
      {toast && (
        <div style={{
          position: 'fixed', bottom: 24, right: 24, zIndex: 9999,
          background: toast.type === 'ok' ? 'var(--accent)' : '#c0392b',
          color: '#fff', padding: '12px 20px', borderRadius: 8,
          boxShadow: '0 4px 16px rgba(0,0,0,0.25)', fontSize: 14,
          maxWidth: 400, wordBreak: 'break-word',
        }}>
          {toast.text}
          <button onClick={() => setToast(null)} style={{ marginLeft: 12, background: 'none', border: 'none', color: '#fff', cursor: 'pointer', fontWeight: 700 }}>✕</button>
        </div>
      )}
      <nav className="nav">
        <Link href="/">{t('nav.overview')}</Link>
        <Link href="/services">{t('nav.services')}</Link>
        <Link href="/market?type=mcp" className={activeTab === 'mcp' ? 'active' : ''}>{t('nav.mcp_market')}</Link>
        <Link href="/market?type=skills" className={activeTab === 'skills' ? 'active' : ''}>{t('nav.skills_market')}</Link>
        <Link href="/runtime">{t('nav.runtime')}</Link>
        <Link href="/connectors">{t('nav.connectors')}</Link>
        <Link href="/environment">{t('nav.settings')}</Link>
        <LangSwitcher />
      </nav>
      <div className="card">
        {/* Rate-limit / error banner */}
        {marketError && (
          <div style={{
            background: marketError.rate_limited ? 'rgba(230,126,34,0.12)' : 'rgba(192,57,43,0.1)',
            border: `1px solid ${marketError.rate_limited ? '#e67e22' : '#c0392b'}`,
            borderRadius: 8, padding: '12px 16px', marginBottom: 16,
          }}>
            <strong style={{ color: marketError.rate_limited ? '#e67e22' : '#c0392b' }}>
              {marketError.rate_limited ? t('market.rate_limit_title') : t('market.error_title')}
            </strong>
            <p style={{ margin: '4px 0 0', fontSize: 13 }}>{marketError.message}</p>
            {marketError.hint && <p style={{ margin: '4px 0 0', fontSize: 12, color: 'var(--muted)' }}>{marketError.hint}</p>}
          </div>
        )}
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 24, flexWrap: 'wrap', gap: 16 }}>
          <div>
            <h2 style={{ margin: 0 }}>{t('market.title')}</h2>
            <p className="muted" style={{ margin: 0 }}>{t('market.description')}</p>
          </div>
          <div style={{ display: 'flex', gap: 16, alignItems: 'center' }}>
            {/* Nav replaces pill row entirely */}
            <input 
              type="text" 
              placeholder={t('market.search_placeholder')} 
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              style={{ padding: '8px 12px', borderRadius: 6, border: '1px solid var(--line)', background: 'var(--bg)', color: 'var(--fg)' }}
            />
          </div>
        </div>

        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(300px, 1fr))', gap: 16 }}>
          {items.map((item, index) => {
            const isLast = items.length === index + 1;
            return (
              <div 
                key={item.id} 
                ref={isLast ? lastElementRef : null}
                className="card" 
                style={{ display: 'flex', flexDirection: 'column' }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start' }}>
                  <h3 style={{ margin: '0 0 8px 0', fontSize: 16 }}>
                    <a href={item.html_url} target="_blank" rel="noreferrer" style={{ color: 'var(--fg)', textDecoration: 'none' }}>
                      {item.name}
                    </a>
                  </h3>
                  <span className={`badge badge-${item.type === 'mcp' ? 'success' : 'info'}`}>
                    {item.type.toUpperCase()}
                  </span>
                </div>
                <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 8 }}>
                  <img
                    src={item.avatar_url}
                    alt={item.owner}
                    onError={e => { e.currentTarget.style.display = 'none'; }}
                    style={{ width: 20, height: 20, borderRadius: '50%' }}
                  />
                  <span className="muted" style={{ fontSize: 12 }}>{item.owner}</span>
                  <span className="muted" style={{ fontSize: 12 }}>⭐ {item.stars}</span>
                </div>
                <p className="muted" style={{ flex: 1, fontSize: 13, marginBottom: 16, wordBreak: 'break-word' }}>
                  {item.description}
                </p>
                <div style={{ display: 'flex', gap: 6, marginBottom: 16, flexWrap: 'wrap' }}>
                  {item.tags.slice(0, 5).map(t => <span key={t} className="badge" style={{ fontSize: 11 }}>{t}</span>)}
                </div>
                <button
                  className="btn"
                  disabled={installingId === item.id}
                  onClick={() => setDeployModalItem(item)}
                >
                  {installingId === item.id ? t('market.installing') : t('market.install')}
                </button>
              </div>
            );
          })}
        </div>
        
        {loading && (
          <div style={{ textAlign: 'center', padding: 24, color: 'var(--muted)' }}>
            {t('market.loading')}
          </div>
        )}
        
        {!loading && items.length === 0 && (
          <div style={{ textAlign: 'center', padding: 48, color: 'var(--muted)' }}>
            {t('market.no_items')}
          </div>
        )}
        
        {!hasMore && items.length > 0 && (
          <div style={{ textAlign: 'center', padding: 24, color: 'var(--muted)' }}>
            {t('market.end_of_list')}
          </div>
        )}
      </div>
    </main>
  );
}

export default function MarketPage() {
  return (
    <Suspense fallback={<div>Loading...</div>}>
      <MarketContent />
    </Suspense>
  );
}
