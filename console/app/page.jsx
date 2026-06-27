'use client';

import { useState, useEffect, useCallback } from 'react';
import Link from 'next/link';
import LangSwitcher from '../components/LangSwitcher';
import { useTranslation } from '../i18n/context';
import * as api from '../lib/api';

export default function HomePage() {
  const { t } = useTranslation();
  const [services, setServices] = useState([]);
  const [tools, setTools] = useState([]);
  const [runners, setRunners] = useState([]);
  const [bootstrap, setBootstrap] = useState(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState(null);
  const [lastRefresh, setLastRefresh] = useState(null);

  const load = useCallback(async () => {
    try {
      setLoading(true);
      const [svcs, allTools, run, boot] = await Promise.all([
        api.getServices(),
        api.listAllTools(),
        api.getRunners(),
        api.getBootstrap(),
      ]);
      setServices(svcs);
      setTools(allTools);
      setRunners(run);
      setBootstrap(boot);
      setLastRefresh(new Date().toLocaleString());
    } catch (e) {
      setError(e.message);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { load(); }, [load]);

  const httpCount = services.filter((s) => s.service_type === 'http').length;
  const mcpCount = services.filter((s) => s.service_type === 'mcp').length;
  const activeCount = services.filter((s) => s.status === 'active').length;
  const onlineRunners = runners.filter((r) => r.status === 'online').length;
  const connTypes = bootstrap?.supported_connectors || [];

  return (
    <main className="shell">
      <nav className="nav">
        <Link href="/">{t('nav.overview')}</Link>
        <Link href="/services">{t('nav.services')}</Link>
        <Link href="/market?type=mcp">{t('nav.mcp_market')}</Link><Link href="/market?type=skills">{t('nav.skills_market')}</Link>
        <Link href="/runtime">{t('nav.runtime')}</Link>
        <Link href="/connectors">{t('nav.connectors')}</Link>
        <Link href="/environment">{t('nav.settings')}</Link>
        <LangSwitcher />
      </nav>

      <section className="hero">
        <p className="eyebrow">{t('home.eyebrow')}</p>
        <h1>{t('home.title')}</h1>
        <p>{t('home.description')}</p>
        <div className="pill-row">
          <span className="pill">{t('home.pill.core')}</span>
          <span className="pill">{t('home.pill.console')}</span>
          <span className="pill">{t('home.pill.vue')}</span>
          <span className="pill">{t('home.pill.permission')}</span>
          <button className="btn-secondary" onClick={load} style={{ marginLeft: 'auto' }}>{t('common.refresh')}</button>
        </div>
        {lastRefresh && <p className="muted" style={{ margin: '8px 0 0', fontSize: 13 }}>{t('home.last_refreshed', { time: lastRefresh })}</p>}
      </section>

      {loading && <p className="loading">{t('common.loading')}</p>}
      {error && <p className="error">{t('common.error_prefix')} {error}</p>}

      {!loading && !error && (
        <>
          {/* Real-time stats */}
          <section className="grid">
            <div className="card stat-card">
              <Link href="/services" style={{ display: 'block' }}>
                <h2>{t('home.stat_services')}</h2>
                <p className="stat-number">{services.length}</p>
                <p className="muted">{t('home.stat_services_desc', { http: httpCount, mcp: mcpCount, active: activeCount })}</p>
              </Link>
            </div>
            <div className="card stat-card">
              <Link href="/connectors" style={{ display: 'block' }}>
                <h2>{t('home.stat_tools')}</h2>
                <p className="stat-number">{tools.length}</p>
                <p className="muted">{t('home.stat_tools_desc')}</p>
              </Link>
            </div>
            <div className="card stat-card">
              <Link href="/runtime" style={{ display: 'block' }}>
                <h2>{t('home.stat_runners')}</h2>
                <p className="stat-number">{runners.length}</p>
                <p className="muted">{t('home.stat_runners_desc', { online: onlineRunners, offline: runners.length - onlineRunners })}</p>
              </Link>
            </div>
          </section>

          {/* Bootstrap platform info */}
          {bootstrap && (
            <section className="grid" style={{ marginTop: 8 }}>
              <div className="card" style={{ gridColumn: '1 / -1' }}>
                <h2>{t('home.platform_info')}</h2>
                <div style={{ display: 'flex', gap: 24, flexWrap: 'wrap', marginTop: 8 }}>
                  <div>
                    <p className="muted">{t('home.field_platform')}</p>
                    <p className="mono">{bootstrap.platform}</p>
                  </div>
                  <div>
                    <p className="muted">{t('home.field_phase')}</p>
                    <p className="mono">{bootstrap.phase}</p>
                  </div>
                  <div>
                    <p className="muted">{t('home.field_service_types')}</p>
                    <p className="mono">{(bootstrap.supported_service_types || []).join(', ')}</p>
                  </div>
                  <div>
                    <p className="muted">{t('home.field_mcp_modes')}</p>
                    <p className="mono">{(bootstrap.supported_mcp_modes || []).join(', ')}</p>
                  </div>
                  <div>
                    <p className="muted">{t('home.field_connectors')}</p>
                    <p className="mono">{connTypes.join(', ')}</p>
                  </div>
                </div>
              </div>
            </section>
          )}

          {/* Description cards */}
          <section className="grid" style={{ marginTop: 8 }}>
            <article className="card">
              <h2>{t('home.section.repo.title')}</h2>
              <p>{t('home.section.repo.body')}</p>
            </article>
            <article className="card">
              <h2>{t('home.section.runtime.title')}</h2>
              <p>{t('home.section.runtime.body')}</p>
            </article>
            <article className="card">
              <h2>{t('home.section.mcp.title')}</h2>
              <p>{t('home.section.mcp.body')}</p>
            </article>
            <article className="card">
              <h2>{t('home.section.connector.title')}</h2>
              <p>{t('home.section.connector.body')}</p>
            </article>
            <article className="card">
              <h2>{t('home.section.phase1.title')}</h2>
              <ul>
                <li>{t('home.section.phase1.item1')}</li>
                <li>{t('home.section.phase1.item2')}</li>
                <li>{t('home.section.phase1.item3')}</li>
              </ul>
            </article>
            <article className="card">
              <h2>{t('home.section.module.title')}</h2>
              <p className="mono">{t('home.section.module.path')}</p>
              <p>{t('home.section.module.body')}</p>
            </article>
          </section>
        </>
      )}
    </main>
  );
}
