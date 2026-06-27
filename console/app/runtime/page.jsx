'use client';

import { useState, useEffect, useCallback } from 'react';
import Link from 'next/link';
import LangSwitcher from '../../components/LangSwitcher';
import { useTranslation } from '../../i18n/context';
import * as api from '../../lib/api';

const statusClass = (s) => {
  if (!s) return '';
  const m = {
    running: 'status-ok', online: 'status-ok', active: 'status-ok', deployed: 'status-ok',
    starting: 'status-warn', pending: 'status-warn', degraded: 'status-warn',
    stopped: 'status-muted', failed: 'status-err', offline: 'status-err', disabled: 'status-err'
  };
  return m[s.toLowerCase()] || '';
};

export default function RuntimePage() {
  const { t } = useTranslation();
  const [runners, setRunners] = useState([]);
  const [services, setServices] = useState([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState(null);
  const [runtimeMap, setRuntimeMap] = useState({});
  const [expandedService, setExpandedService] = useState(null);
  const [logMap, setLogMap] = useState({});
  const [invokeModal, setInvokeModal] = useState(null);
  const [deploying, setDeploying] = useState({});
  const [actionLoading, setActionLoading] = useState({}); // { [serviceId]: 'start'|'stop'|'restart'|'delete' }
  const [toast, setToast] = useState(null); // { type: 'ok'|'err', text }
  const [skillConfigs, setSkillConfigs] = useState({});
  const [serviceTools, setServiceTools] = useState({});
  const [registerModal, setRegisterModal] = useState(null); // { serviceId, tags }
  const [toolsModalData, setToolsModalData] = useState(null);
  const [historyModalData, setHistoryModalData] = useState(null);
  const [connectors, setConnectors] = useState([]);
  const [availableTools, setAvailableTools] = useState([]);

  const showToast = useCallback((type, text) => {
    setToast({ type, text });
    setTimeout(() => setToast(null), 4000);
  }, []);

  const load = useCallback(async () => {
    try {
      setLoading(true);
      let run = await api.getRunners();
      
      // Auto-register default local runner if none exists
      if (run.length === 0) {
        try {
          await api.registerRunner({
            node_name: 'local-runner',
            node_type: 'local',
            base_url: 'http://127.0.0.1:18181',
            host_label: 'localhost',
            capabilities: ['process-lifecycle', 'managed-local'],
          });
          run = await api.getRunners(); // re-fetch after auto-register
        } catch (regErr) {
          console.error("Auto-register runner failed:", regErr);
        }
      }

      const svcs = await api.getServices();
      setRunners(run);
      setServices(svcs);
      setConnectors(svcs.filter(s => s.service_type === 'connectors'));

      const runnables = svcs.filter(s => s.service_type === 'mcp' || s.service_type === 'http');
      const instancesResults = await Promise.all(
        runnables.map(async (s) => {
          try {
            const insts = await api.getServiceRuntime(s.id);
            return { id: s.id, insts };
          } catch {
            return { id: s.id, insts: [] };
          }
        })
      );
      const newRuntimeMap = {};
      instancesResults.forEach(r => { newRuntimeMap[r.id] = r.insts; });
      setRuntimeMap(prev => ({ ...prev, ...newRuntimeMap }));
    } catch (e) {
      setError(e.message);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { load(); }, [load]);

  const loadRuntimes = async (serviceId) => {
    if (expandedService === serviceId) { setExpandedService(null); return; }
    setExpandedService(serviceId);
    try {
      const instances = await api.getServiceRuntime(serviceId);
      setRuntimeMap((prev) => ({ ...prev, [serviceId]: instances }));
      
      const svc = services.find(s => s.id === serviceId);
      if (svc && svc.service_type === 'skills') {
        const cfg = await api.getSkillConfig(serviceId).catch(() => null);
        if (cfg) setSkillConfigs(prev => ({ ...prev, [serviceId]: cfg }));
      }
      if (svc && svc.service_type === 'mcp') {
        const tools = await api.getServiceTools(serviceId).catch(() => []);
        setServiceTools(prev => ({ ...prev, [serviceId]: tools }));
      }
    } catch {
      setRuntimeMap((prev) => ({ ...prev, [serviceId]: [] }));
    }
  };

  const handleStart = async (serviceId) => {
    setActionLoading(prev => ({ ...prev, [serviceId]: 'start' }));
    try {
      const result = await api.startRuntime(serviceId);
      showToast('ok', `🚀 ${t('runtime.start')} — instance ${result.instance_id} [${result.status}]`);
      loadRuntimes(serviceId);
    } catch (e) {
      showToast('err', `${t('runtime.start_failed')} ${e.message}`);
    } finally {
      setActionLoading(prev => { const n = { ...prev }; delete n[serviceId]; return n; });
    }
  };

  const handleStop = async (serviceId) => {
    setActionLoading(prev => ({ ...prev, [serviceId]: 'stop' }));
    try {
      const result = await api.stopRuntime(serviceId);
      showToast('ok', `🛑 ${t('runtime.stop')} — [${result.status}]`);
      loadRuntimes(serviceId);
    } catch (e) {
      showToast('err', `${t('runtime.stop_failed')} ${e.message}`);
    } finally {
      setActionLoading(prev => { const n = { ...prev }; delete n[serviceId]; return n; });
    }
  };

  const handleDeploy = async (service) => {
    setDeploying(prev => ({ ...prev, [service.id]: true }));
    try {
      let sourceType = null;
      let sourceUrl = null;
      let packageName = null;
      let targetDir = null;

      if (service.service_type === 'skills') {
        const cfg = await api.getSkillConfig(service.id).catch(() => null);
        if (cfg) {
          sourceType = cfg.source_type;
          sourceUrl = cfg.git_url;
          packageName = cfg.package_name;
          targetDir = cfg.local_dir;
        }
      }

      const result = await api.deployRuntime(service.id, {
        service_id: service.id,
        service_type: service.service_type,
        source_type: sourceType,
        source_url: sourceUrl,
        package_name: packageName,
        target_dir: targetDir,
      });
      alert(t('runtime.deployed', { dir: result.deployed_dir }));
      await loadRuntimes(service.id);
    } catch (e) {
      alert(t('runtime.deploy_failed') + e.message);
    } finally {
      setDeploying(prev => ({ ...prev, [service.id]: false }));
    }
  };

  const handleRestart = async (serviceId) => {
    setActionLoading(prev => ({ ...prev, [serviceId]: 'restart' }));
    try {
      const result = await api.restartRuntime(serviceId);
      showToast('ok', `🔄 ${t('runtime.restart')} — [${result.status}]`);
      loadRuntimes(serviceId);
    } catch (e) {
      showToast('err', `${t('runtime.restart_failed')} ${e.message}`);
    } finally {
      setActionLoading(prev => { const n = { ...prev }; delete n[serviceId]; return n; });
    }
  };

  const handleDelete = async (serviceId) => {
    if (!confirm('Delete this runtime instance?')) return;
    setActionLoading(prev => ({ ...prev, [serviceId]: 'delete' }));
    try {
      const result = await api.deleteRuntime(serviceId);
      showToast('ok', `🗑️ ${t('runtime.delete')} — [${result.status}]`);
      loadRuntimes(serviceId);
    } catch (e) {
      if (e.message.includes('404') || e.message.includes('no active runtime instance')) {
        showToast('ok', `🗑️ Deleted (no active instance)`);
        loadRuntimes(serviceId);
      } else {
        showToast('err', `${t('runtime.delete_failed')} ${e.message}`);
      }
    } finally {
      setActionLoading(prev => { const n = { ...prev }; delete n[serviceId]; return n; });
    }
  };

  const handleLogs = async (instanceId) => {
    try {
      const res = await api.getRuntimeLogs(instanceId);
      setLogMap((prev) => ({ ...prev, [instanceId]: res.logs || '(empty)' }));
    } catch (e) {
      setLogMap((prev) => ({ ...prev, [instanceId]: `[Error] ${e.message}` }));
    }
  };

  const handleHealthcheck = async (instanceId) => {
    try {
      const res = await api.runInstanceHealthcheck(instanceId);
      showToast('ok', `健康检查正常 — ${JSON.stringify(res).slice(0, 80)}`);
    } catch (e) {
      showToast('err', `💔 Healthcheck failed — ${e.message}`);
    }
  };

  const openInvokeModal = async (inst) => {
    setInvokeModal({ instance: inst, toolName: '', argsJson: '{\n  \n}', result: null, invoking: false });
    try {
      const tools = await api.getServiceTools(inst.service_id);
      setAvailableTools(tools || []);
    } catch (e) {
      setAvailableTools([]);
    }
  };

  const handleInvoke = async () => {
    if (!invokeModal?.toolName) return;
    setInvokeModal(prev => ({ ...prev, invoking: true, result: null }));
    try {
      let args = {};
      try { args = JSON.parse(invokeModal.argsJson); } catch (e) { throw new Error('Invalid JSON arguments'); }
      const res = await api.invokeRuntimeMcp(invokeModal.instance.id, {
        tool_name: invokeModal.toolName,
        arguments: args,
      });
      setInvokeModal(prev => ({ ...prev, result: JSON.stringify(res, null, 2), invoking: false }));
    } catch (e) {
      setInvokeModal(prev => ({ ...prev, result: t('common.error_prefix') + e.message, invoking: false }));
    }
  };

  const handleRegisterSubmit = async (connectorId) => {
    if (!registerModal) return;
    try {
      const { serviceId, tags } = registerModal;
      const newTag = `connector:${connectorId}`;
      let newTags = [...tags];
      if (!newTags.includes(newTag)) {
        newTags.push(newTag);
      }
      await api.updateServiceTags(serviceId, newTags);
      showToast('ok', `🔗 Registered to ${connectorId}`);
      setRegisterModal(null);
    } catch (e) {
      showToast('err', `Registration failed: ${e.message}`);
    }
  };

  // Filter services that have runtime-relevant configs (MCP only)
  const runtimeServices = services.filter(s =>
    s.service_type === 'mcp'
  );

  return (
    <main className="shell">
      {/* Toast */}
      {toast && (
        <div style={{
          position: 'fixed', bottom: 24, right: 24, zIndex: 9999,
          background: toast.type === 'ok' ? 'var(--accent)' : '#c0392b',
          color: '#fff', padding: '12px 20px', borderRadius: 8,
          boxShadow: '0 4px 16px rgba(0,0,0,0.25)', fontSize: 14, maxWidth: 420,
        }}>
          {toast.text}
          <button onClick={() => setToast(null)} style={{ marginLeft: 10, background: 'none', border: 'none', color: '#fff', cursor: 'pointer', fontWeight: 700 }}>✕</button>
        </div>
      )}
      <nav className="nav">
        <Link href="/">{t('nav.overview')}</Link>
        <Link href="/services">{t('nav.services')}</Link>
        <Link href="/market?type=mcp">{t('nav.mcp_market')}</Link><Link href="/market?type=skills">{t('nav.skills_market')}</Link>
        <Link href="/runtime">{t('nav.runtime')}</Link>
        <Link href="/connectors">{t('nav.connectors')}</Link>
        <Link href="/environment">{t('nav.settings')}</Link>
        <LangSwitcher />
      </nav>

      <div className="card">
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 24, flexWrap: 'wrap', gap: 16 }}>
          <div>
            <h2 style={{ margin: 0 }}>{t('runtime.title')}</h2>
            <p className="muted" style={{ margin: 0 }}>{t('runtime.description')}</p>
          </div>
          <div style={{ display: 'flex', gap: 16, alignItems: 'center' }}>
            <button className="btn-secondary" onClick={load}>{t('common.refresh')}</button>
          </div>
        </div>

      {loading && <div style={{ textAlign: 'center', padding: 24, color: 'var(--muted)' }}>{t('common.loading')}</div>}
      {error && <p className="error">{t('common.error_prefix')} {error}</p>}

      {!loading && !error && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 32 }}>
          <section>
            <h2 className="section-title" style={{ marginBottom: 16 }}>{t('runtime.runner_nodes', { count: runners.length })}</h2>
            {runners.length === 0 ? (
              <div style={{ padding: 24, textAlign: 'center', color: 'var(--muted)' }}>
                <p>{t('runtime.no_runners')}</p>
                <p style={{ marginTop: '8px', fontSize: '14px', color: 'var(--accent)' }}>
                  Auto-registering local runner...
                </p>
              </div>
            ) : (
              <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(300px, 1fr))', gap: 16 }}>
                {runners.map((r) => (
                  <div key={r.id} className="card runner-card" style={{ margin: 0 }}>
                    <div className="card-header">
                      <span className={`badge ${statusClass(r.status)}`}>{t('status.' + (r.status||'').toLowerCase())}</span>
                      <span className="badge badge-type">{t('status.' + (r.node_type||'').toLowerCase())}</span>
                    </div>
                    <h3 style={{ margin: '0 0 8px 0', fontSize: 16 }}>{r.node_name}</h3>
                    <p className="mono" style={{ margin: '0 0 4px 0', fontSize: 12 }}>{r.base_url}</p>
                    {r.host_label && <p className="muted" style={{ margin: 0, fontSize: 12 }}>{r.host_label}</p>}
                    {r.capabilities_json && (
                      <p className="muted" style={{ fontSize: 11, margin: '8px 0 0 0' }}>
                        {t('runtime.capabilities')}: {(() => {
                          try { return JSON.parse(r.capabilities_json).join(', '); } catch { return r.capabilities_json; }
                        })()}
                      </p>
                    )}
                    {r.last_heartbeat_at && <p className="mono muted" style={{ margin: '8px 0 0 0', fontSize: 11 }}>{t('runtime.heartbeat', { time: new Date(r.last_heartbeat_at).toLocaleString() })}</p>}
                  </div>
                ))}
              </div>
            )}
          </section>

          <section>
            <h2 className="section-title" style={{ marginBottom: 16 }}>{t('runtime.instances_title')}</h2>
            {runtimeServices.length === 0 ? (
              <div style={{ padding: 24, textAlign: 'center', color: 'var(--muted)' }}>{t('runtime.no_mcp_services')}</div>
            ) : (
              <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(300px, 1fr))', gap: 16 }}>
                {runtimeServices.map((svc) => (
                  <div key={svc.id} className="card" style={{ display: 'flex', flexDirection: 'column', margin: 0 }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', cursor: 'pointer' }} onClick={() => loadRuntimes(svc.id)}>
                      <div>
                        <h3 style={{ margin: '0 0 8px 0', fontSize: 16 }}>{svc.display_name}</h3>
                        <div style={{ display: 'flex', gap: 6 }}>
                          <span className={`badge badge-${svc.service_type}`}>{svc.service_type}</span>
                          {(() => {
                            const insts = runtimeMap[svc.id];
                            if (!insts || insts.length === 0) return <span className="badge badge-inactive">{t('status.inactive')}</span>;
                            if (insts.some(i => i.status === 'running')) return <span className="badge badge-active">{t('status.running') || 'Running'}</span>;
                            if (insts.some(i => i.status === 'error' || i.status === 'failed')) return <span className="badge badge-error">{t('status.failed') || 'Failed'}</span>;
                            return <span className="badge badge-inactive">{t('status.stopped') || 'Stopped'}</span>;
                          })()}
                        </div>
                      </div>
                    </div>
                    
                    <div style={{ display: 'flex', gap: 6, marginTop: 16, flexWrap: 'wrap' }}>
                      <button className="btn-xs" onClick={() => handleDeploy(svc)} disabled={deploying[svc.id] || !!actionLoading[svc.id]}>
                        {deploying[svc.id] ? t('runtime.deploying') : t('runtime.deploy')}
                      </button>
                      <button className="btn-xs" onClick={() => handleStart(svc.id)} disabled={!!actionLoading[svc.id]}>
                        {actionLoading[svc.id] === 'start' ? '...' : t('runtime.start')}
                      </button>
                      <button className="btn-xs" onClick={() => handleRestart(svc.id)} disabled={!!actionLoading[svc.id]}>
                        {actionLoading[svc.id] === 'restart' ? '...' : t('runtime.restart')}
                      </button>
                      <button className="btn-xs btn-danger" onClick={() => handleStop(svc.id)} disabled={!!actionLoading[svc.id]}>
                        {actionLoading[svc.id] === 'stop' ? '...' : t('runtime.stop')}
                      </button>
                      <button className="btn-xs btn-danger" onClick={() => handleDelete(svc.id)} disabled={!!actionLoading[svc.id]}>
                        {actionLoading[svc.id] === 'delete' ? '...' : t('runtime.delete')}
                      </button>
                    </div>

                    {expandedService === svc.id && (
                      <div className="runtime-instances" style={{ marginTop: 16, paddingTop: 16, borderTop: '1px solid var(--line)' }}>
                        {(!runtimeMap[svc.id] || runtimeMap[svc.id].length === 0) ? (
                          <p className="muted" style={{ fontSize: 13 }}>{t('runtime.no_instances')}</p>
                        ) : (
                          (() => {
                            const allInsts = [...runtimeMap[svc.id]].sort((a,b) => (b.created_at || '').localeCompare(a.created_at || ''));
                            const runningInst = allInsts.find(i => i.status === 'running');
                            const targetInst = runningInst || allInsts[0];
                            const historyCount = allInsts.length;

                            return (
                              <>
                                <div style={{ marginBottom: 12 }}>
                                  <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap', fontSize: 13 }}>
                                    <span className={`badge ${statusClass(targetInst.status)}`}>
                                      {t('status.' + (targetInst.status||'').toLowerCase())}
                                    </span>
                                    <span className="mono">{targetInst.id.slice(0, 16)}...</span>
                                    {targetInst.resolved_endpoint && <span className="mono" style={{ fontSize: 11 }}>{targetInst.resolved_endpoint}</span>}
                                  </div>
                                  <div style={{ display: 'flex', gap: 6, marginTop: 8 }}>
                                    <button className="btn-xs" onClick={() => handleLogs(targetInst.id)}>{t('runtime.logs')}</button>
                                    <button className="btn-xs" onClick={() => handleHealthcheck(targetInst.id)}>{t('runtime.healthcheck')}</button>
                                    <button className="btn-xs" onClick={() => openInvokeModal(targetInst)}>{t('runtime.invoke')}</button>
                                  </div>
                                  {targetInst.last_error && <p className="error-text" style={{ fontSize: 12, marginTop: 4 }}>{targetInst.last_error}</p>}
                                  {logMap[targetInst.id] && (
                                    <pre className="code-block" style={{ margin: '8px 0 0 0', fontSize: 11, maxHeight: 150, padding: 8 }}>{logMap[targetInst.id]}</pre>
                                  )}
                                </div>
                                
                                {historyCount > 1 && (
                                  <div style={{ marginTop: 8, paddingTop: 8, borderTop: '1px dashed var(--line)' }}>
                                    <button className="btn-sm" onClick={() => setHistoryModalData({ serviceId: svc.id, serviceName: svc.display_name, instances: allInsts })}>
                                      启动记录 ({historyCount})
                                    </button>
                                  </div>
                                )}
                              </>
                            );
                          })()
                        )}
                        {/* Display Tools for MCP Services via Button/Modal */}
                        {serviceTools[svc.id] && (
                          <div style={{ marginTop: 16, paddingTop: 16, borderTop: '1px solid var(--line)' }}>
                            <button className="btn-sm" onClick={() => setToolsModalData({ serviceId: svc.id, serviceName: svc.display_name, tools: serviceTools[svc.id] })}>
                              {t('nav.tools') || 'Tools'} ({serviceTools[svc.id].length}) - 详情
                            </button>
                          </div>
                        )}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            )}
          </section>

          {invokeModal && (
            <div className="modal-overlay" onClick={() => setInvokeModal(null)}>
              <div className="modal" onClick={e => e.stopPropagation()} style={{ width: 600, maxWidth: '90vw' }}>
                <h2>Invoke Tool on Instance</h2>
                <p className="muted mono" style={{ fontSize: 12 }}>{invokeModal.instance.id}</p>
                
                <div className="form-row" style={{ marginTop: 16 }}>
                  <label>Select Tool</label>
                  <select 
                    value={invokeModal.toolName}
                    onChange={e => {
                      const tool = availableTools.find(t => t.name === e.target.value);
                      let defaultArgs = '{\n  \n}';
                      if (tool && tool.input_schema) {
                        try {
                          const schema = JSON.parse(tool.input_schema);
                          if (schema.properties) {
                            const obj = {};
                            for (const key of Object.keys(schema.properties)) {
                              obj[key] = "";
                            }
                            defaultArgs = JSON.stringify(obj, null, 2);
                          }
                        } catch(e) {}
                      }
                      setInvokeModal(prev => ({ ...prev, toolName: e.target.value, argsJson: defaultArgs, result: null }));
                    }}
                  >
                    <option value="">-- Select a tool --</option>
                    {availableTools.map(t => (
                      <option key={t.id} value={t.name}>{t.name} ({t.description || 'no description'})</option>
                    ))}
                  </select>
                </div>

                <div className="form-row" style={{ marginTop: 16 }}>
                  <label>Or manually enter Tool Name</label>
                  <input 
                    type="text" 
                    value={invokeModal.toolName} 
                    onChange={e => setInvokeModal(prev => ({ ...prev, toolName: e.target.value }))} 
                    placeholder="e.g. hello_world" 
                  />
                </div>

                <div className="form-row">
                  <label>Arguments (JSON)</label>
                  <textarea 
                    value={invokeModal.argsJson} 
                    onChange={e => setInvokeModal(prev => ({ ...prev, argsJson: e.target.value }))}
                    rows={6}
                    className="mono"
                  />
                </div>
                
                <div className="form-actions" style={{ display: 'flex', gap: 8, marginTop: 16 }}>
                  <button className="btn-primary" onClick={handleInvoke} disabled={invokeModal.invoking || !invokeModal.toolName}>
                    {invokeModal.invoking ? 'Invoking...' : 'Send Request'}
                  </button>
                  <button className="btn-secondary" onClick={() => setInvokeModal(null)}>{t('common.cancel')}</button>
                </div>
                {invokeModal.result && (
                  <div style={{ marginTop: 16 }}>
                    <label>Result:</label>
                    <pre className="code-block mono" style={{ maxHeight: 200, overflow: 'auto', padding: 8, background: 'rgba(0,0,0,0.05)', borderRadius: 8 }}>{invokeModal.result}</pre>
                  </div>
                )}
              </div>
            </div>
          )}

          {toolsModalData && (
            <div className="modal-overlay" onClick={() => setToolsModalData(null)}>
              <div className="modal" onClick={e => e.stopPropagation()} style={{ width: 600, maxWidth: '90vw', maxHeight: '80vh', display: 'flex', flexDirection: 'column' }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 16 }}>
                  <h2 style={{ margin: 0 }}>Tools: {toolsModalData.serviceName}</h2>
                  <button className="btn-sm" onClick={() => setToolsModalData(null)}>Close</button>
                </div>
                <div style={{ overflowY: 'auto', flex: 1, paddingRight: 4 }}>
                  {toolsModalData.tools.length === 0 ? (
                    <p className="muted" style={{ fontSize: 12 }}>No tools available.</p>
                  ) : (
                    <div style={{ display: 'grid', gap: 12 }}>
                      {toolsModalData.tools.map(tool => (
                        <div key={tool.id} style={{ border: '1px solid var(--line)', padding: '12px', borderRadius: '6px' }}>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                            <strong className="mono">{tool.name}</strong>
                            <span className={`badge badge-active`}>active</span>
                          </div>
                          {tool.description && <p className="muted" style={{ fontSize: 12, marginTop: 8, marginBottom: 0 }}>{tool.description}</p>}
                          {tool.input_schema && (
                            <div style={{ marginTop: 8 }}>
                              <span className="muted" style={{ fontSize: 12 }}>Schema:</span>
                              <pre className="code-block mono" style={{ fontSize: 11, margin: '4px 0 0 0', maxHeight: 100, overflow: 'auto', padding: 8 }}>
                                {JSON.stringify(typeof tool.input_schema === 'string' ? JSON.parse(tool.input_schema) : tool.input_schema, null, 2)}
                              </pre>
                            </div>
                          )}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </div>
            </div>
          )}

          {historyModalData && (
            <div className="modal-overlay" onClick={() => setHistoryModalData(null)}>
              <div className="modal" onClick={e => e.stopPropagation()} style={{ width: 600, maxWidth: '90vw', maxHeight: '80vh', display: 'flex', flexDirection: 'column' }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 16 }}>
                  <h2 style={{ margin: 0 }}>启动记录: {historyModalData.serviceName}</h2>
                  <button className="btn-sm" onClick={() => setHistoryModalData(null)}>Close</button>
                </div>
                <div style={{ overflowY: 'auto', flex: 1, paddingRight: 4 }}>
                  {historyModalData.instances.map((inst) => (
                    <div key={inst.id} style={{ marginBottom: 16, paddingBottom: 16, borderBottom: '1px solid var(--line)' }}>
                      <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap', fontSize: 13 }}>
                        <span className={`badge ${statusClass(inst.status)}`}>
                          {t('status.' + (inst.status||'').toLowerCase())}
                        </span>
                        <span className="mono">{inst.id.slice(0, 16)}...</span>
                        <span className="muted" style={{ fontSize: 12 }}>{inst.created_at ? new Date(inst.created_at).toLocaleString() : ''}</span>
                        {inst.resolved_endpoint && <span className="mono" style={{ fontSize: 11 }}>{inst.resolved_endpoint}</span>}
                      </div>
                      <div style={{ display: 'flex', gap: 6, marginTop: 8 }}>
                        <button className="btn-xs" onClick={() => handleLogs(inst.id)}>{t('runtime.logs')}</button>
                        <button className="btn-xs" onClick={() => handleHealthcheck(inst.id)}>{t('runtime.healthcheck')}</button>
                        <button className="btn-xs" onClick={() => openInvokeModal(inst)}>{t('runtime.invoke')}</button>
                      </div>
                      {inst.last_error && <p className="error-text" style={{ fontSize: 12, marginTop: 4 }}>{inst.last_error}</p>}
                      {logMap[inst.id] && (
                        <pre className="code-block" style={{ margin: '8px 0 0 0', fontSize: 11, maxHeight: 150, padding: 8 }}>{logMap[inst.id]}</pre>
                      )}
                    </div>
                  ))}
                </div>
              </div>
            </div>
          )}

        </div>
      )}
      </div>
    </main>
  );
}