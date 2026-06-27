import React, { useState, useEffect, useCallback } from 'react';
import { useTranslation } from '../../i18n/context';
import * as api from '../../lib/api';

export default function RuntimeTab({ serviceId, serviceType, serviceName }) {
  const { t } = useTranslation();
  const [instances, setInstances] = useState([]);
  const [loading, setLoading] = useState(true);
  const [deploying, setDeploying] = useState(false);
  const [actionLoading, setActionLoading] = useState({});
  const [logs, setLogs] = useState({});
  const [showToolsModal, setShowToolsModal] = useState(false);
  const [modalTools, setModalTools] = useState([]);
  const [loadingTools, setLoadingTools] = useState(false);
  const [expandedToolId, setExpandedToolId] = useState(null);
  const [expandedToolConfig, setExpandedToolConfig] = useState(null);

  const handleViewTools = async () => {
    setShowToolsModal(true);
    setLoadingTools(true);
    try {
      const tools = await api.getServiceTools(serviceId);
      setModalTools(tools || []);
    } catch (e) {
      console.error(e);
      alert('Failed to load tools: ' + e.message);
    } finally {
      setLoadingTools(false);
    }
  };

  const handleExpandTool = async (toolId) => {
    if (expandedToolId === toolId) {
      setExpandedToolId(null);
      setExpandedToolConfig(null);
      return;
    }
    setExpandedToolId(toolId);
    setExpandedToolConfig(null);
    try {
      const fetchFn = serviceType === 'http' ? api.getHttpToolConfig : api.getMcpToolConfig;
      const cfg = await fetchFn(toolId);
      setExpandedToolConfig(cfg);
    } catch (e) {
      console.error(e);
    }
  };

  const loadInstances = useCallback(async () => {
    try {
      const res = await api.listRuntimeInstances(serviceId);
      setInstances(res);
    } catch (e) {
      console.error(e);
    } finally {
      setLoading(false);
    }
  }, [serviceId]);

  useEffect(() => {
    loadInstances();
  }, [loadInstances]);

  const handleDeploy = async () => {
    setDeploying(true);
    try {
      await api.deployRuntime(serviceId, {
        service_id: serviceId,
        service_type: serviceType,
        source_type: 'mcp'
      });
      loadInstances();
    } catch (e) {
      alert(t('runtime.deploy_failed') + e.message);
    } finally {
      setDeploying(false);
    }
  };

  const doAction = async (action, instId, fn) => {
    setActionLoading(prev => ({ ...prev, [instId]: action }));
    try {
      await fn(instId);
      setTimeout(loadInstances, 1000);
    } catch (e) {
      alert(t('common.action_failed', { action }) + e.message);
    } finally {
      setActionLoading(prev => { const n = { ...prev }; delete n[instId]; return n; });
    }
  };

  const handleStart = (id) => doAction('start', id, api.startRuntime);
  const handleRestart = (id) => doAction('restart', id, api.restartRuntime);
  const handleStop = (id) => doAction('stop', id, api.stopRuntime);
  const handleDelete = (id) => doAction('delete', id, api.deleteRuntime);

  const handleLogs = async (id) => {
    try {
      const logData = await api.getRuntimeLogs(id);
      setLogs(prev => ({ ...prev, [id]: logData.logs }));
    } catch (e) {
      alert(t('services.get_logs_failed') + e.message);
    }
  };

  if (loading) return <p className="muted">{t('common.loading')}</p>;

  return (
    <div className="runtime-tab" style={{ padding: '16px 0' }}>
      <div style={{ marginBottom: 16 }}>
        <button className="btn-sm" onClick={handleDeploy} disabled={deploying}>
          {deploying ? t('runtime.deploying') : t('runtime.deploy')}
        </button>
      </div>

      {instances.length === 0 ? (
        <p className="muted">{t('runtime.no_instances')}</p>
      ) : (
        <div style={{ display: 'grid', gap: 16 }}>
          {instances.map(inst => (
            <div key={inst.id} style={{ border: '1px solid var(--line)', padding: 16, borderRadius: 6 }}>
              <div style={{ display: 'flex', gap: 8, alignItems: 'center', marginBottom: 12 }}>
                <span className={`badge badge-${inst.status === 'running' ? 'mcp' : inst.status === 'error' ? 'grpc' : 'http'}`}>
                  {inst.status}
                </span>
                <span className="mono">{inst.id.slice(0, 16)}...</span>
                {inst.resolved_endpoint && <span className="mono muted" style={{ fontSize: 11 }}>{inst.resolved_endpoint}</span>}
              </div>
              
              <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                <button className="btn-xs" onClick={() => handleStart(inst.id)} disabled={!!actionLoading[inst.id]}>{t('runtime.start')}</button>
                <button className="btn-xs" onClick={() => handleRestart(inst.id)} disabled={!!actionLoading[inst.id]}>{t('runtime.restart')}</button>
                <button className="btn-xs btn-danger" onClick={() => handleStop(inst.id)} disabled={!!actionLoading[inst.id]}>{t('runtime.stop')}</button>
                <button className="btn-xs btn-danger" onClick={() => handleDelete(inst.id)} disabled={!!actionLoading[inst.id]}>{t('runtime.delete')}</button>
                <button className="btn-xs btn-secondary" onClick={() => handleLogs(inst.id)}>{t('runtime.logs')}</button>
                <button className="btn-xs btn-secondary" onClick={handleViewTools}>View Tools</button>
              </div>

              {inst.last_error && <p className="error-text" style={{ fontSize: 12, marginTop: 8 }}>{inst.last_error}</p>}
              
              {logs[inst.id] && (
                <pre className="code-block" style={{ marginTop: 12, maxHeight: 200, fontSize: 11, padding: 8 }}>
                  {logs[inst.id]}
                </pre>
              )}
            </div>
          ))}
        </div>
      )}

      {showToolsModal && (
        <div style={{ position: 'fixed', top: 0, left: 0, right: 0, bottom: 0, background: 'rgba(0,0,0,0.5)', display: 'flex', alignItems: 'center', justifyContent: 'center', zIndex: 1000 }}>
          <div className="card" style={{ width: 600, maxWidth: '90%', maxHeight: '80vh', background: 'var(--bg)', border: '1px solid var(--line)', display: 'flex', flexDirection: 'column' }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '0 0 16px 0', borderBottom: '1px solid var(--line)', marginBottom: 16 }}>
              <h3 style={{ margin: 0 }}>Tools: {serviceName}</h3>
              <button className="btn-sm" onClick={() => setShowToolsModal(false)}>Close</button>
            </div>
            <div style={{ overflowY: 'auto', flex: 1, paddingRight: 4 }}>
              {loadingTools ? (
                <p className="muted">Loading tools...</p>
              ) : modalTools.length === 0 ? (
                <p className="muted">No tools found for this service.</p>
              ) : (
                <div style={{ display: 'grid', gap: 12 }}>
                  {modalTools.map(tool => (
                    <div key={tool.id} style={{ border: '1px solid var(--line)', padding: '12px', borderRadius: '6px' }}>
                      <div 
                        style={{ display: 'flex', alignItems: 'center', gap: 8, cursor: 'pointer' }}
                        onClick={() => handleExpandTool(tool.id)}
                      >
                        <strong className="mono">{tool.tool_name}</strong>
                        <span className={`badge badge-${tool.status}`}>{tool.status}</span>
                        <div style={{ marginLeft: 'auto', fontSize: 12, color: 'var(--accent)' }}>
                          {expandedToolId === tool.id ? 'Hide Details ▲' : 'Show Details ▼'}
                        </div>
                      </div>
                      
                      {tool.description && (
                        <p className="muted" style={{ fontSize: 12, marginTop: 8, marginBottom: 0 }}>
                          {tool.description}
                        </p>
                      )}
                      
                      {expandedToolId === tool.id && (
                        <div style={{ marginTop: 12, paddingTop: 12, borderTop: '1px dashed var(--line)' }}>
                          {!expandedToolConfig ? (
                            <p className="muted" style={{ fontSize: 12, margin: 0 }}>Loading configuration...</p>
                          ) : (
                            <div>
                              <strong style={{ fontSize: 12, display: 'block', marginBottom: 4 }}>Input Schema</strong>
                              <pre className="code-block" style={{ fontSize: 11, padding: 8, margin: 0, maxHeight: 200, overflowY: 'auto' }}>
                                {serviceType === 'mcp' 
                                  ? JSON.stringify(JSON.parse(expandedToolConfig.mcp_input_schema_json || '{}'), null, 2)
                                  : JSON.stringify(JSON.parse(expandedToolConfig.http_req_schema_json || '{}'), null, 2)}
                              </pre>
                            </div>
                          )}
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
    </div>
  );
}
