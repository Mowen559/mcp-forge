'use client';

import { useState, useEffect, useCallback } from 'react';
import Link from 'next/link';
import LangSwitcher from '../../components/LangSwitcher';
import { useTranslation } from '../../i18n/context';
import * as api from '../../lib/api';
import RuntimeTab from './RuntimeTab';

export default function ServicesPage() {
  const { t } = useTranslation();
  const [services, setServices] = useState([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState(null);
  const [showForm, setShowForm] = useState(false);
  const [viewingConfig, setViewingConfig] = useState(null);
  const [expandedId, setExpandedId] = useState(null);
  const [tools, setTools] = useState({});
  const [bootstrap, setBootstrap] = useState(null);
  const [activeCategory, setActiveCategory] = useState('all');
  const [searchQuery, setSearchQuery] = useState('');

  const load = useCallback(async () => {
    try {
      setLoading(true);
      const [svcs, boot] = await Promise.all([api.getServices(), api.getBootstrap()]);
      setServices(svcs);
      setBootstrap(boot);
    } catch (e) {
      setError(e.message);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { load(); }, [load]);

  const handleCreate = async (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    const tagsRaw = fd.get('tags') || '';
    try {
      const svc = await api.createService({
        tenant_id: fd.get('tenant_id') || 'default',
        project_id: fd.get('project_id') || null,
        environment: fd.get('environment') || null,
        service_type: fd.get('service_type'),
        name: fd.get('name'),
        display_name: fd.get('display_name'),
        description: fd.get('description'),
        category: fd.get('category') || null,
        tags: tagsRaw.split(',').map(t => t.trim()).filter(Boolean),
        version: fd.get('version') || null,
      });
      setServices((prev) => [...prev, svc]);
      setShowForm(false);
      e.target.reset();
    } catch (e) {
      alert(t('common.create_failed') + e.message);
    }
  };

  const toggleExpand = async (serviceId) => {
    if (expandedId === serviceId) { setExpandedId(null); return; }
    setExpandedId(serviceId);
    try {
      const toolList = await api.getServiceTools(serviceId);
      setTools((prev) => ({ ...prev, [serviceId]: toolList }));
    } catch {
      setTools((prev) => ({ ...prev, [serviceId]: [] }));
    }
  };

  const handleDelete = async (serviceId) => {
    if (!confirm(t('services.confirm_delete_service'))) return;
    try {
      await api.deleteService(serviceId);
      setServices((prev) => prev.filter(s => s.id !== serviceId));
      if (expandedId === serviceId) setExpandedId(null);
    } catch (e) {
      alert(t('common.delete_failed') + e.message);
    }
  };

  const onToolsChanged = (serviceId) => {
    api.getServiceTools(serviceId).then((toolList) => {
      setTools((prev) => ({ ...prev, [serviceId]: toolList }));
    }).catch(() => {});
  };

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

      <div className="card">
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 24, flexWrap: 'wrap', gap: 16 }}>
          <div>
            <h2 style={{ margin: 0 }}>{t('services.title')}</h2>
            <p className="muted" style={{ margin: 0 }}>{t('services.description')}</p>
          </div>
          <div style={{ display: 'flex', gap: 16, alignItems: 'center' }}>
            <button className="btn-primary" onClick={() => setShowForm(true)}>{t('services.new_service')}</button>
            <button className="btn-secondary" onClick={load}>{t('common.refresh')}</button>
          </div>
        </div>

      {showForm && (
        <div className="modal-overlay" onClick={() => setShowForm(false)} style={{ padding: '20px' }}>
          <div className="modal" onClick={(e) => e.stopPropagation()} style={{ display: 'flex', flexDirection: 'column', padding: 0, maxHeight: 'calc(100vh - 40px)', height: 'auto' }}>
            <div style={{ padding: '32px 32px 16px', flexShrink: 0 }}>
              <h2 style={{ margin: 0 }}>{t('services.create_service_title')}</h2>
            </div>
            <form onSubmit={handleCreate} style={{ display: 'flex', flexDirection: 'column', overflow: 'hidden', flex: 1 }}>
              <div style={{ overflowY: 'auto', padding: '0 32px', flex: 1 }}>
                <div className="form-row">
                  <label>{t('services.form_name')}</label>
                  <input name="name" required placeholder={t('services.form_placeholder_name')} />
                </div>
                <div className="form-row">
                  <label>{t('services.form_display_name')}</label>
                  <input name="display_name" required placeholder={t('services.form_placeholder_display')} />
                </div>
                <div className="form-row">
                  <label>{t('services.form_type')}</label>
                  <select name="service_type" required>
                    <option value="http">HTTP</option>
                    <option value="mcp">MCP</option>
                    <option value="skills">Skills</option>
                    <option value="grpc">gRPC</option>
                  </select>
                </div>
                <div className="form-row">
                  <label>{t('services.form_description')}</label>
                  <textarea name="description" placeholder={t('services.form_placeholder_description')} rows={2} />
                </div>
                <div className="form-row">
                  <label>{t('services.form_tenant')}</label>
                  <input name="tenant_id" defaultValue="default" />
                </div>
                <div className="form-row">
                  <label>{t('services.form_project')}</label>
                  <input name="project_id" placeholder={t('services.form_placeholder_project')} />
                </div>
                <div className="form-row">
                  <label>{t('services.form_environment')}</label>
                  <input name="environment" placeholder={t('services.form_placeholder_env')} />
                </div>
                <div className="form-row">
                  <label>{t('services.form_category')}</label>
                  <input name="category" placeholder={t('services.form_placeholder_category')} />
                </div>
                <div className="form-row">
                  <label>{t('services.form_tags')}</label>
                  <input name="tags" placeholder={t('services.form_placeholder_tags')} />
                </div>
                <div className="form-row">
                  <label>{t('services.form_version')}</label>
                  <input name="version" placeholder="1.0.0" />
                </div>
              </div>
              <div className="form-actions" style={{ padding: '16px 32px 32px', flexShrink: 0, marginTop: 0, borderTop: '1px solid var(--line)', background: 'var(--panel-strong)', borderRadius: '0 0 28px 28px' }}>
                <button type="submit" className="btn-primary">{t('services.create_btn')}</button>
                <button type="button" className="btn-secondary" onClick={() => setShowForm(false)}>{t('services.cancel_btn')}</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {loading && <div style={{ textAlign: 'center', padding: 24, color: 'var(--muted)' }}>{t('common.loading')}</div>}
      {error && <p className="error">{t('common.error_prefix')} {error}</p>}

      {!loading && !error && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 24 }}>
          <div style={{ display: 'flex', gap: 16, alignItems: 'center', flexWrap: 'wrap', borderBottom: '1px solid var(--line)', paddingBottom: 16 }}>
            <div style={{ display: 'flex', gap: 8 }}>
              {['all', 'http', 'grpc', 'mcp', 'skills'].map(cat => (
                <button
                  key={cat}
                  className={activeCategory === cat ? 'btn-primary' : 'btn-secondary'}
                  onClick={() => setActiveCategory(cat)}
                  style={{ textTransform: 'uppercase', padding: '6px 12px' }}
                >
                  {cat}
                </button>
              ))}
            </div>
            <input
              type="text"
              className="input"
              placeholder={t('services.search_placeholder')}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              style={{ flex: 1, minWidth: 200, maxWidth: 300, marginLeft: 'auto' }}
            />
            <Link href="/recycle-bin">
              <button className="btn-secondary" style={{ padding: '8px 16px', display: 'flex', alignItems: 'center', gap: 6 }}>
                <span style={{ fontSize: 16 }}>🗑️</span> {t('recycle.title')}
              </button>
            </Link>
          </div>

          <div>
            {(() => {
              const filteredServices = services.filter(svc => {
                if (activeCategory !== 'all' && svc.service_type !== activeCategory) return false;
                if (searchQuery) {
                  const q = searchQuery.toLowerCase();
                  if (!svc.name?.toLowerCase().includes(q) &&
                      !svc.display_name?.toLowerCase().includes(q) &&
                      !svc.description?.toLowerCase().includes(q)) {
                    return false;
                  }
                }
                return true;
              });

              if (filteredServices.length === 0) {
                return (
                  <div style={{ textAlign: 'center', padding: 48, color: 'var(--muted)' }}>
                    {t('services.search_empty')}
                  </div>
                );
              }

              const grouped = filteredServices.reduce((acc, svc) => {
                const t = svc.service_type || 'unknown';
                if (!acc[t]) acc[t] = [];
                acc[t].push(svc);
                return acc;
              }, {});

              const renderGroup = (type, items) => {
                if (!items || items.length === 0) return null;
                return (
                  <div key={type} style={{ marginBottom: 32 }}>
                    <h3 style={{ textTransform: 'uppercase', letterSpacing: '0.05em', marginBottom: 16, borderBottom: '1px solid var(--line)', paddingBottom: 8 }}>
                      {t('services.type_group', { type, count: items.length })}
                    </h3>
                    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(300px, 1fr))', gap: 16 }}>
                      {items.map((svc) => (
                        <div key={svc.id} style={{ breakInside: 'avoid' }}>
                          <article
                            className="card clickable"
                            onClick={() => setExpandedId(svc.id)}
                          >
                            <div className="card-header">
                              <span className={`badge badge-${svc.service_type}`}>{svc.service_type}</span>
                              <span className={`badge badge-${svc.status}`}>{t('status.' + (svc.status||'').toLowerCase()) || svc.status}</span>
                            </div>
                            <h2>{svc.display_name}</h2>
                            <p className="mono">{svc.name}</p>
                            <p>{svc.description}</p>
                            <p className="mono muted">id: {svc.id.slice(0, 20)}...</p>
                          </article>
                        </div>
                      ))}
                    </div>
                  </div>
                );
              };

              const predefinedTypes = ['mcp', 'http', 'grpc', 'skill', 'skills'];
              const otherTypes = Object.keys(grouped).filter(k => !predefinedTypes.includes(k));

              return (
                <>
                  {predefinedTypes.map(t => renderGroup(t, grouped[t]))}
                  {otherTypes.map(t => renderGroup(t, grouped[t]))}
                </>
              );
            })()}
          </div>
        </div>
      )}
      </div>

      {expandedId && (() => {
        const svc = services.find(s => s.id === expandedId);
        if (!svc) return null;
        return (
          <div className="modal-overlay" onClick={() => setExpandedId(null)}>
            <div className="modal" onClick={e => e.stopPropagation()} style={{ maxWidth: 1000, width: '100%', maxHeight: '90vh', display: 'flex', flexDirection: 'column' }}>
              <div className="modal-header" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 16 }}>
                <div>
                  <h2 style={{ margin: 0, fontSize: 20, display: 'flex', alignItems: 'center', gap: 8 }}>
                    {svc.display_name || svc.name}
                    <span className={`badge badge-${svc.service_type}`}>{svc.service_type}</span>
                  </h2>
                </div>
                <button className="btn-icon" onClick={() => setExpandedId(null)} style={{ cursor: 'pointer', background: 'transparent', border: 'none', fontSize: 20 }}>✕</button>
              </div>
              <div style={{ flex: 1, overflowY: 'auto', paddingRight: 8 }}>
                <ServiceDetailPanel
                  service={svc}
                  serviceId={svc.id}
                  serviceType={svc.service_type}
                  tools={tools[svc.id] || []}
                  bootstrap={bootstrap}
                  onToolsChanged={() => onToolsChanged(svc.id)}
                  onDelete={() => { handleDelete(svc.id); setExpandedId(null); }}
                />
              </div>
            </div>
          </div>
        );
      })()}
    </main>
  );
}

function ServiceDetailPanel({ service, serviceId, serviceType, tools, bootstrap, onToolsChanged, onDelete }) {
  const { t } = useTranslation();
  const [activeTab, setActiveTab] = useState('tools');
  return (
    <div className="detail-panel">
      <div className="detail-tabs" style={{ display: 'flex', justifyContent: 'space-between' }}>
        <div>
          <button className={`tab ${activeTab === 'tools' ? 'active' : ''}`} onClick={() => setActiveTab('tools')}>{t('services.tab_tools')}</button>
          <button className={`tab ${activeTab === 'config' ? 'active' : ''}`} onClick={() => setActiveTab('config')}>{t('services.tab_config')}</button>
          {serviceType === 'http' && (
            <button className={`tab ${activeTab === 'invoke' ? 'active' : ''}`} onClick={() => setActiveTab('invoke')}>{t('services.tab_invoke')}</button>
          )}
          {serviceType === 'mcp' && (
            <button className={`tab ${activeTab === 'runtime' ? 'active' : ''}`} onClick={() => setActiveTab('runtime')}>{t('nav.runtime')}</button>
          )}
        </div>
        <button className="btn-xs btn-danger" style={{ alignSelf: 'center', marginRight: 16 }} onClick={onDelete}>{t('services.delete_service')}</button>
      </div>

      {activeTab === 'tools' && (
        <ToolsTab serviceId={serviceId} serviceType={serviceType} tools={tools} bootstrap={bootstrap} onToolsChanged={onToolsChanged} />
      )}
      {activeTab === 'config' && (
        <ConfigTab service={service} serviceId={serviceId} serviceType={serviceType} />
      )}
      {activeTab === 'invoke' && (
        <InvokeTab serviceId={serviceId} tools={tools} />
      )}
      {activeTab === 'runtime' && (
        <RuntimeTab serviceId={serviceId} serviceType={serviceType} serviceName={service?.name} />
      )}
    </div>
  );
}

/* ---------- Tools tab ---------- */
function ToolsTab({ serviceId, serviceType, tools, bootstrap, onToolsChanged }) {
  const { t } = useTranslation();
  const [creating, setCreating] = useState(false);
  const [selectedToolId, setSelectedToolId] = useState(null);
  const [detectedAgents, setDetectedAgents] = useState([]);

  useEffect(() => {
    api.detectAgents().then(res => {
      setDetectedAgents(res.agents || []);
    }).catch(err => {
      console.error('Failed to detect agents:', err);
    });
  }, []);

  const handleCreate = async (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    try {
      await api.createTool(serviceId, {
        tool_name: fd.get('tool_name'),
        display_name: fd.get('display_name'),
        description: fd.get('description'),
      });
      setCreating(false);
      e.target.reset();
      onToolsChanged();
    } catch (e) {
      alert(t('services.error_prefix') + e.message);
    }
  };

  const handleImport = async () => {
    try {
      const result = await api.importHttpOpenapi(serviceId);
      alert(t('services.import_result', { created: result.created, updated: result.updated }));
      onToolsChanged();
    } catch (e) {
      alert(t('services.import_failed') + e.message);
    }
  };

  const handleSync = async () => {
    try {
      const result = await api.syncMcpTools(serviceId);
      alert(t('services.sync_result', { created: result.created_count, updated: result.updated_count }));
      onToolsChanged();
    } catch (e) {
      alert(t('services.sync_failed') + e.message);
    }
  };

  const handleDeleteTool = async (e, tool) => {
    e.stopPropagation();
    if (!confirm(t('services.confirm_delete_tool', { name: tool.tool_name }))) return;
    try {
      await api.deleteTool(tool.id);
      onToolsChanged();
    } catch (err) {
      alert(t('common.delete_failed') + err.message);
    }
  };

  const handleLinkAgent = async (e, tool) => {
    e.stopPropagation();
    const agentType = e.target.value;
    if (!agentType) return;
    try {
      const currentTags = tool.tags || [];
      const newTag = `connector:${agentType}`;
      if (!currentTags.includes(newTag)) {
        await api.updateToolTags(tool.id, [...currentTags, newTag]);
        onToolsChanged();
      }
    } catch (err) {
      alert(t('common.link_failed') + err.message);
    }
    e.target.value = ''; // Reset select
  };

  const handleUnlinkAgent = async (e, tool, tag) => {
    e.stopPropagation();
    try {
      const newTags = (tool.tags || []).filter(t => t !== tag);
      await api.updateToolTags(tool.id, newTags);
      onToolsChanged();
    } catch (err) {
      alert(t('common.unlink_failed') + err.message);
    }
  };

  const supportedConnectors = bootstrap?.supported_connectors || [];

  return (
    <div>
      <div className="detail-header">
        <strong>{t('services.tool_count', { count: tools.length })}</strong>
        <div style={{ display: 'flex', gap: 6 }}>
          <button className="btn-sm" onClick={() => setCreating(true)}>{t('services.new_tool')}</button>
          {serviceType === 'http' && <button className="btn-sm" onClick={handleImport}>{t('services.openapi_import')}</button>}
          {serviceType === 'mcp' && <button className="btn-sm" onClick={handleSync}>Sync Tools</button>}
        </div>
      </div>

      {creating && (
        <form onSubmit={handleCreate} style={{ marginBottom: 12 }}>
          <div className="form-row"><label>{t('services.tool_form_name')}</label><input name="tool_name" required placeholder={t('services.tool_placeholder_name')} /></div>
          <div className="form-row"><label>{t('services.tool_form_display')}</label><input name="display_name" required placeholder={t('services.tool_placeholder_display')} /></div>
          <div className="form-row"><label>{t('services.tool_form_description')}</label><textarea name="description" rows={1} /></div>
          <div className="form-actions">
            <button type="submit" className="btn-sm" style={{ background: 'var(--accent)', color: '#fff' }}>{t('services.create_btn')}</button>
            <button type="button" className="btn-sm" onClick={() => setCreating(false)}>{t('services.cancel_btn')}</button>
          </div>
        </form>
      )}

      <div className="tool-list">
        {tools.length === 0 && <p className="muted">{t('services.no_tools')}</p>}
        {tools.map((tool) => {
          const connectorTags = (tool.tags || []).filter(t => t.startsWith('connector:'));
          
          return (
            <div key={tool.id}>
              <div className="tool-item" onClick={() => setSelectedToolId(selectedToolId === tool.id ? null : tool.id)} style={{ cursor: 'pointer', display: 'flex', flexDirection: 'column', gap: 8, padding: '12px 16px' }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <span className="mono">{tool.tool_name}</span>
                  <span className={`badge badge-${tool.status}`}>{t('status.' + (tool.status||'').toLowerCase()) || tool.status}</span>
                  <div style={{ marginLeft: 'auto', display: 'flex', alignItems: 'center', gap: 12 }}>
                    <span className="muted" style={{ fontSize: 11 }}>{t('services.click_edit_config')}</span>
                    <button className="btn-xs btn-danger" onClick={(e) => handleDeleteTool(e, tool)}>{t('services.delete_tool')}</button>
                  </div>
                </div>
                
                {tool.description && (
                  <div className="muted" style={{ fontSize: 13, lineHeight: 1.4 }}>{tool.description}</div>
                )}
                
                <div style={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap', gap: 8 }} onClick={e => e.stopPropagation()}>
                  <span className="muted" style={{ fontSize: 12 }}>Bound Agents:</span>
                  {connectorTags.map(tag => (
                    <span key={tag} className="badge" style={{ display: 'flex', alignItems: 'center', gap: 4, background: 'var(--bg-secondary)', border: '1px solid var(--line)' }}>
                      {tag.replace('connector:', '')}
                      <span style={{ cursor: 'pointer', color: 'var(--muted)', fontSize: 14 }} onClick={(e) => handleUnlinkAgent(e, tool, tag)}>×</span>
                    </span>
                  ))}
                  {connectorTags.length === 0 && <span className="muted" style={{ fontSize: 12, fontStyle: 'italic' }}>None</span>}
                  
                  <select 
                    className="input" 
                    style={{ fontSize: 12, padding: '2px 8px', height: 24, marginLeft: 8 }} 
                    onChange={(e) => handleLinkAgent(e, tool)}
                    value=""
                  >
                    <option value="" disabled>+ Link Agent...</option>
                    {detectedAgents
                      .filter(agent => agent.detected && !connectorTags.includes(`connector:${agent.agent_type}`))
                      .map(agent => (
                        <option key={agent.agent_type} value={agent.agent_type}>{agent.label}</option>
                      ))}
                  </select>
                </div>
              </div>
              
              {selectedToolId === tool.id && (
                <ToolConfigEditor toolId={tool.id} serviceType={serviceType} />
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}

/* ---------- Tool config editor ---------- */
function ToolConfigEditor({ toolId, serviceType }) {
  const { t } = useTranslation();
  const [config, setConfig] = useState(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    if (serviceType !== 'http' && serviceType !== 'mcp') { setLoading(false); return; }
    setLoading(true);
    const fetchFn = serviceType === 'http' ? api.getHttpToolConfig : api.getMcpToolConfig;
    fetchFn(toolId).then(setConfig).catch(() => setConfig(null)).finally(() => setLoading(false));
  }, [toolId, serviceType]);

  if (loading) return <p className="muted" style={{ padding: '8px 0 8px 20px' }}>{t('services.loading_config')}</p>;
  if (serviceType !== 'http' && serviceType !== 'mcp') return <p className="muted" style={{ padding: '8px 0 8px 20px' }}>{t('services.mcp_config_synced')}</p>;

  if (!config) return <p className="muted" style={{ padding: '8px 0 8px 20px' }}>{serviceType === 'http' ? t('services.no_http_config') : 'No MCP config found'}</p>;

  return (
    <div style={{ padding: '10px 0 10px 20px', borderTop: '1px solid var(--line)', marginTop: 4 }}>
      {serviceType === 'http' ? (
        <ToolConfigForm toolId={toolId} initial={config} onSaved={(cfg) => setConfig(cfg)} />
      ) : (
        <McpToolConfigForm toolId={toolId} initial={config} onSaved={(cfg) => setConfig(cfg)} />
      )}
    </div>
  );
}

function McpToolConfigForm({ toolId, initial, onSaved }) {
  const { t } = useTranslation();
  const handleSave = async (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    try {
      const cfg = await api.upsertMcpToolConfig(toolId, {
        mcp_input_schema_json: fd.get('mcp_input_schema_json') || null,
      });
      onSaved(cfg);
      alert(t('common.config_saved', { type: 'MCP' }));
    } catch (e) {
      alert(t('common.save_failed') + e.message);
    }
  };

  return (
    <form onSubmit={handleSave}>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr', gap: 8, fontSize: 13 }}>
        <div className="form-row">
          <label>Remote Tool Name: {initial?.remote_tool_name}</label>
        </div>
        <div className="form-row">
          <label>MCP Input Schema (JSON)</label>
          <input name="mcp_input_schema_json" defaultValue={initial?.mcp_input_schema_json || ''} placeholder='{"type":"object"}' />
        </div>
      </div>
      <button type="submit" className="btn-sm" style={{ marginTop: 8, background: 'var(--accent)', color: '#fff' }}>{t('services.config_save')}</button>
    </form>
  );
}

function ToolConfigForm({ toolId, initial, onSaved }) {
  const { t } = useTranslation();
  const handleSave = async (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    try {
      const cfg = await api.upsertHttpToolConfig(toolId, {
        path: fd.get('path'),
        method: fd.get('method'),
        query_schema_json: fd.get('query_schema_json') || null,
        header_schema_json: fd.get('header_schema_json') || null,
        body_schema_json: fd.get('body_schema_json') || null,
        response_extract_path: fd.get('response_extract_path') || null,
        response_schema_json: fd.get('response_schema_json') || null,
      });
      onSaved(cfg);
      alert(t('services.http_config_saved'));
    } catch (e) {
      alert(t('common.save_failed') + e.message);
    }
  };

  return (
    <form onSubmit={handleSave}>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8, fontSize: 13 }}>
        <div className="form-row"><label>{t('services.config_field_path')}</label><input name="path" defaultValue={initial?.path || '/api/endpoint'} required /></div>
        <div className="form-row">
          <label>{t('services.config_field_method')}</label>
          <select name="method" defaultValue={initial?.method || 'get'}>
            {['get','post','put','patch','delete'].map(m => <option key={m} value={m}>{m.toUpperCase()}</option>)}
          </select>
        </div>
        <div className="form-row"><label>{t('services.config_field_query_schema')}</label><input name="query_schema_json" defaultValue={initial?.query_schema_json || ''} placeholder='{"type":"object"}' /></div>
        <div className="form-row"><label>{t('services.config_field_header_schema')}</label><input name="header_schema_json" defaultValue={initial?.header_schema_json || ''} /></div>
        <div className="form-row" style={{ gridColumn: '1 / -1' }}><label>{t('services.config_field_body_schema')}</label><input name="body_schema_json" defaultValue={initial?.body_schema_json || ''} /></div>
        <div className="form-row" style={{ gridColumn: '1 / -1' }}><label>{t('services.config_field_extract_path')}</label><input name="response_extract_path" defaultValue={initial?.response_extract_path || ''} placeholder="data.result" /></div>
        <div className="form-row" style={{ gridColumn: '1 / -1' }}><label>{t('services.config_field_response_schema')}</label><input name="response_schema_json" defaultValue={initial?.response_schema_json || ''} placeholder='{"type":"object"}' /></div>
      </div>
      <button type="submit" className="btn-sm" style={{ marginTop: 8, background: 'var(--accent)', color: '#fff' }}>{t('services.config_save')}</button>
    </form>
  );
}

/* ---------- Config tab ---------- */
function ConfigTab({ service, serviceId, serviceType }) {
  const { t } = useTranslation();
  const [config, setConfig] = useState(null);
  const [authConfig, setAuthConfig] = useState(null);
  const [loading, setLoading] = useState(true);
  const [editing, setEditing] = useState(false);
  const [editingAuth, setEditingAuth] = useState(false);
  const [deploying, setDeploying] = useState(false);

  const handleDownloadSkill = async () => {
    if (!config) return;
    setDeploying(true);
    try {
      const result = await api.deploySkill(serviceId, {
        service_id: serviceId,
        service_type: 'skills',
        source_type: config.source_type,
        source_url: config.git_url,
        package_name: config.package_name,
        target_dir: config.local_dir || `(Managed by system)`,
      });
      alert(t('runtime.deployed', { dir: result.deployed_dir || 'success' }));
    } catch (e) {
      alert(t('runtime.deploy_failed') + " " + e.message);
    } finally {
      setDeploying(false);
    }
  };

  const handleDeployMcp = async () => {
    if (!config) return;
    setDeploying(true);
    try {
      const result = await api.deployServiceRuntime(serviceId, {
        service_id: serviceId,
        service_type: 'mcp',
        source_type: config.source_type || 'git_repo',
        source_url: config.git_url,
        package_name: config.package_name,
      });
      alert(t('runtime.deployed', { dir: result.deployed_dir || 'success' }));
      // Reload config
      const cfg = await api.getMcpServiceConfig(serviceId);
      setConfig(cfg);
    } catch (e) {
      alert(t('runtime.deploy_failed') + " " + e.message);
    } finally {
      setDeploying(false);
    }
  };

  const handleUndeployMcp = async () => {
    if (!confirm("Are you sure you want to completely uninstall this deployment?")) return;
    try {
      await api.undeployServiceRuntime(serviceId);
      alert("Uninstall completed.");
      // Reload config
      const cfg = await api.getMcpServiceConfig(serviceId);
      setConfig(cfg);
    } catch (e) {
      alert("Uninstall failed: " + e.message);
    }
  };

  useEffect(() => {
    setLoading(true);
    const configFn = {
      http: api.getHttpServiceConfig,
      mcp: api.getMcpServiceConfig,
      skills: api.getSkillConfig,
      grpc: api.getGrpcConfig,
    }[serviceType] || api.getHttpServiceConfig;
    
    Promise.all([
      configFn(serviceId).catch(() => null),
      api.getAuthConfig(serviceId).catch(() => null),
    ]).then(([cfg, auth]) => {
      setConfig(cfg);
      setAuthConfig(auth);
    }).finally(() => setLoading(false));
  }, [serviceId, serviceType]);

  if (loading) return <p className="muted">{t('services.loading_config')}</p>;

  if ((!config || editing) && serviceType !== 'skills' && serviceType !== 'grpc') {
    return <ServiceConfigForm serviceId={serviceId} serviceType={serviceType} initial={config} onSaved={(cfg) => { setConfig(cfg); setEditing(false); }} />;
  }

  if (serviceType === 'skills' && (!config || editing)) {
    return <SkillConfigForm serviceId={serviceId} initial={config} onSaved={(cfg) => { setConfig(cfg); setEditing(false); }} />;
  }

  if (serviceType === 'grpc' && (!config || editing)) {
    return <GrpcConfigForm serviceId={serviceId} initial={config} onSaved={(cfg) => { setConfig(cfg); setEditing(false); }} />;
  }

  return (
    <div className="config-preview">
      <div className="detail-header">
        <strong>{t(`services.config_label_${serviceType}`)}</strong>
        <div style={{ display: 'flex', gap: 6 }}>
          {serviceType === 'skills' && config && (
            <button className="btn-sm" onClick={handleDownloadSkill} disabled={deploying}>
              {deploying ? t('services.deploying') : (config.local_dir ? t('services.redeploy_update') : t('services.deploy_clone'))}
            </button>
          )}
          {serviceType === 'mcp' && config && (
            <>
              <button className="btn-sm" onClick={handleDeployMcp} disabled={deploying}>
                {deploying ? 'Deploying...' : (config.working_dir ? 'Redeploy' : 'Deploy')}
              </button>
              {config.working_dir && (
                <button className="btn-sm btn-danger" onClick={handleUndeployMcp} disabled={deploying}>
                  Uninstall
                </button>
              )}
            </>
          )}
          <button className="btn-sm" onClick={() => setEditing(true)}>{t('services.config_edit')}</button>
          <button className="btn-sm" onClick={() => setEditingAuth(!editingAuth)}>
            {authConfig ? t('services.auth_edit') : t('services.auth_add')}
          </button>
        </div>
      </div>
      {serviceType === 'http' && (
        <>
          <p className="mono">base_url: {config.base_url}</p>
          <p className="mono">mode: {config.registration_mode}</p>
          <p className="mono">openapi: {config.openapi_source_type}</p>
          {config.openapi_source_value && <p className="mono">source: {config.openapi_source_value}</p>}
          {config.default_timeout_ms && <p className="mono">timeout: {config.default_timeout_ms}ms</p>}
          {config.auth_config_id && <p className="mono">auth: {config.auth_config_id}</p>}
        </>
      )}
      {serviceType === 'mcp' && (
        <>
          <p className="mono">mode: {config.mode}</p>
          <p className="mono">transport: {config.transport}</p>
          {config.endpoint && <p className="mono">endpoint: {config.endpoint}</p>}
          {config.command && <p className="mono">command: {config.command}</p>}
          <p className="mono">working_dir (local): {config.working_dir || `runtime/deployments/${serviceId}`}</p>
          {config.runner_node_id && <p className="mono">runner: {config.runner_node_id}</p>}
          {config.default_timeout_ms && <p className="mono">timeout: {config.default_timeout_ms}ms</p>}
        </>
      )}
      {serviceType === 'skills' && config && (
        <>
          <p className="mono">source: {config.source_type}</p>
          {config.git_url && <p className="mono">git_url: {config.git_url}</p>}
          {config.package_name && <p className="mono">package: {config.package_name}</p>}
          <p className="mono">
            local_dir: {config.local_dir || `(Managed by system)`}
            {!config.local_dir && <span style={{ marginLeft: 8, color: 'var(--success)', fontSize: 11, fontWeight: 'bold' }}>✓ Usable by local agent</span>}
          </p>
          {config.entry_point && <p className="mono">entry: {config.entry_point}</p>}
        </>
      )}
      {serviceType === 'grpc' && config && (
        <>
          {config.proto_file && <p className="mono">proto: {config.proto_file}</p>}
          {config.service_name && <p className="mono">service: {config.service_name}</p>}
          {config.method_name && <p className="mono">method: {config.method_name}</p>}
          {config.endpoint && <p className="mono">endpoint: {config.endpoint}</p>}
        </>
      )}
      {editingAuth && (
        <AuthConfigEditor serviceId={serviceId} initial={authConfig} onSaved={(cfg) => { setAuthConfig(cfg); setEditingAuth(false); }} />
      )}
      <ConnectorAssignmentEditor service={service} />
    </div>
  );
}

function ConnectorAssignmentEditor({ service }) {
  const { t } = useTranslation();
  const [editing, setEditing] = useState(false);
  const [tagsStr, setTagsStr] = useState(service?.tags?.join(', ') || '');
  const [detectedAgents, setDetectedAgents] = useState([]);
  
  useEffect(() => {
    if (editing && detectedAgents.length === 0) {
      api.detectAgents().then(res => {
        setDetectedAgents(res.agents || []);
      }).catch(err => console.error(err));
    }
  }, [editing, detectedAgents.length]);

  const currentConnectors = (service?.tags || [])
    .filter(t => t.startsWith('connector:'))
    .map(t => t.replace('connector:', ''));

  const handleSave = async (e) => {
    e.preventDefault();
    try {
      const tagsArray = tagsStr.split(',').map(s => s.trim()).filter(Boolean);
      await api.updateServiceTags(service.id, tagsArray);
      alert(t('services.tags_updated'));
      setEditing(false);
    } catch (err) {
      alert(t('services.tags_update_failed') + err.message);
    }
  };

  const handleCheckboxChange = (agentType, checked) => {
    let currentTags = tagsStr.split(',').map(s => s.trim()).filter(Boolean);
    const connectorTag = `connector:${agentType}`;
    if (checked && !currentTags.includes(connectorTag)) {
      currentTags.push(connectorTag);
    } else if (!checked) {
      currentTags = currentTags.filter(t => t !== connectorTag);
    }
    setTagsStr(currentTags.join(', '));
  };

  return (
    <div style={{ marginTop: 24, padding: 12, border: '1px solid var(--line)', borderRadius: 8 }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
        <strong>{t('services.assigned_connectors')}</strong>
        {!editing && (
          <button className="btn-sm" onClick={() => {
            setTagsStr(service?.tags?.join(', ') || '');
            setEditing(true);
          }}>
            {t('common.edit')}
          </button>
        )}
      </div>
      
      {!editing ? (
        <div style={{ marginTop: 8 }}>
          {currentConnectors.length > 0 ? (
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
              {currentConnectors.map(c => (
                <span key={c} className="badge" style={{ background: 'var(--accent)', color: '#fff' }}>{c}</span>
              ))}
            </div>
          ) : (
            <p className="muted" style={{ fontSize: 13 }}>{t('services.no_connectors')}</p>
          )}
          {service?.tags?.filter(t => !t.startsWith('connector:')).length > 0 && (
            <div style={{ marginTop: 8, fontSize: 12, color: 'var(--text-muted)' }}>
              {t('services.other_tags')} {service.tags.filter(t => !t.startsWith('connector:')).join(', ')}
            </div>
          )}
        </div>
      ) : (
        <form onSubmit={handleSave} style={{ marginTop: 12 }}>
          <div className="form-row" style={{ marginBottom: 12 }}>
            <label>{t('services.link_local_agents')}</label>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(150px, 1fr))', gap: 8, marginTop: 4 }}>
              {detectedAgents.map(agent => {
                const isChecked = tagsStr.split(',').map(s => s.trim()).includes(`connector:${agent.agent_type}`);
                return (
                  <label key={agent.agent_type} style={{ display: 'flex', alignItems: 'center', gap: 6, cursor: 'pointer' }}>
                    <input 
                      type="checkbox" 
                      checked={isChecked} 
                      onChange={(e) => handleCheckboxChange(agent.agent_type, e.target.checked)} 
                    />
                    {agent.label} {agent.detected && <span style={{ color: 'var(--success)', fontSize: 10 }}>●</span>}
                  </label>
                );
              })}
            </div>
          </div>
          <div className="form-row">
            <label>{t('services.tags_comma')}</label>
            <input 
              value={tagsStr} 
              onChange={e => setTagsStr(e.target.value)} 
              placeholder="connector:codex, my-custom-tag"
            />
          </div>
          <div className="form-actions" style={{ marginTop: 12 }}>
            <button type="submit" className="btn-sm" style={{ background: 'var(--accent)', color: '#fff' }}>{t('services.save_tags')}</button>
            <button type="button" className="btn-sm" onClick={() => setEditing(false)}>{t('common.cancel')}</button>
          </div>
        </form>
      )}
    </div>
  );
}

function ServiceConfigForm({ serviceId, serviceType, initial, onSaved }) {
  const { t } = useTranslation();
  const typeLabel = serviceType === 'http' ? 'HTTP' : 'MCP';
  const [aiLoading, setAiLoading] = useState(false);

  const handleSave = async (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    try {
      let cfg;
      if (serviceType === 'http') {
        cfg = await api.upsertHttpServiceConfig(serviceId, {
          base_url: fd.get('base_url'),
          registration_mode: fd.get('registration_mode'),
          openapi_source_type: fd.get('openapi_source_type'),
          openapi_source_value: fd.get('openapi_source_value') || null,
          default_headers_json: fd.get('default_headers_json') || null,
          default_timeout_ms: fd.get('default_timeout_ms') ? parseInt(fd.get('default_timeout_ms')) : null,
        });
      } else {
        cfg = await api.upsertMcpServiceConfig(serviceId, {
          mode: fd.get('mode'),
          transport: fd.get('transport'),
          endpoint: fd.get('endpoint') || null,
          command: fd.get('command') || null,
          args_json: fd.get('args_json') || null,
          env_json: fd.get('env_json') || null,
          working_dir: fd.get('working_dir') || null,
          default_timeout_ms: fd.get('default_timeout_ms') ? parseInt(fd.get('default_timeout_ms')) : null,
          source_type: fd.get('source_type') || null,
          package_name: fd.get('package_name') || null,
          git_url: fd.get('git_url') || null,
          git_ref: fd.get('git_ref') || null,
        });
      }
      onSaved(cfg);
      alert(t('common.config_saved', { type: 'Skill' }));
    } catch (e) {
      alert(t('common.save_failed') + e.message);
    }
  };

  const handleAiConfigure = async () => {
    const gitUrl = document.querySelector('input[name="git_url"]')?.value;
    const packageName = document.querySelector('input[name="package_name"]')?.value;
    
    if (!gitUrl && !packageName) {
      alert(t('services.enter_url_first'));
      return;
    }

    setAiLoading(true);
    try {
      const data = await api.parseGithubMcp(gitUrl);

      if (data.env_keys && data.env_keys.length > 0) {
        const envObj = {};
        data.env_keys.forEach(k => {
          envObj[k] = `TODO`;
        });
        document.querySelector('input[name="env_json"]').value = JSON.stringify(envObj, null, 2);
      }

      if (data.run_command) {
        const parts = data.run_command.split(' ').filter(Boolean);
        if (parts.length > 0) {
          const cmdInput = document.querySelector('input[name="command"]');
          if (cmdInput) cmdInput.value = parts[0];
          const argsInput = document.querySelector('input[name="args_json"]');
          if (argsInput) {
            argsInput.value = parts.length > 1 ? JSON.stringify(parts.slice(1)) : '[]';
          }
        }
      }

      alert(t('services.ai_config_applied') || 'Config applied');
    } catch (e) {
      alert((t('services.ai_config_failed') || 'Failed: ') + e.message);
    } finally {
      setAiLoading(false);
    }
  };

  return (
    <form onSubmit={handleSave}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 8 }}>
        <strong style={{ display: 'block' }}>{initial ? t('services.config_edit_title', { type: typeLabel }) : t('services.config_create_title', { type: typeLabel })} {serviceType === 'http' ? 'HTTP' : 'MCP'} Config</strong>
        {serviceType === 'mcp' && (
          <button type="button" className="btn-sm" onClick={handleAiConfigure} disabled={aiLoading} style={{ background: 'var(--success)', color: '#fff' }}>
            {aiLoading ? '🪄 Analyzing...' : '🪄 Auto Configure (AI)'}
          </button>
        )}
      </div>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8, fontSize: 13 }}>
        {serviceType === 'http' ? (
          <>
            <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>{t('services.config_field_base_url')}</label><input name="base_url" defaultValue={initial?.base_url || ''} required placeholder="https://api.example.com" /></div>
            <div className="form-row"><label>{t('services.config_field_reg_mode')}</label><select name="registration_mode" defaultValue={initial?.registration_mode || 'manual'}><option value="manual">manual</option><option value="openapi_import">openapi_import</option></select></div>
            <div className="form-row"><label>{t('services.config_field_openapi_type')}</label><select name="openapi_source_type" defaultValue={initial?.openapi_source_type || 'none'}><option value="none">none</option><option value="url">url</option><option value="file">file</option></select></div>
            <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>{t('services.config_field_openapi_value')}</label><input name="openapi_source_value" defaultValue={initial?.openapi_source_value || ''} placeholder="https://example.com/openapi.json" /></div>
            <div className="form-row"><label>{t('services.config_field_headers')}</label><input name="default_headers_json" defaultValue={initial?.default_headers_json || ''} /></div>
            <div className="form-row"><label>{t('services.config_field_timeout')}</label><input name="default_timeout_ms" type="number" defaultValue={initial?.default_timeout_ms || ''} /></div>
          </>
        ) : (
          <>
            <div className="form-row"><label>{t('services.config_field_mode')}</label><select name="mode" defaultValue={initial?.mode || 'managed_local'}><option value="external">external</option><option value="managed_local">managed_local</option><option value="managed_remote">managed_remote</option></select></div>
            <div className="form-row"><label>Source Type</label>
              <select name="source_type" defaultValue={initial?.source_type || 'local_dir'}>
                <option value="local_dir">Local / Command</option>
                <option value="npm_package">npm Package</option>
                <option value="pip_package">pip Package</option>
                <option value="git_repo">Git Repository</option>
              </select>
            </div>
            <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>Git URL</label><input name="git_url" defaultValue={initial?.git_url || ''} placeholder="https://github.com/org/mcp-repo" /></div>
            <div className="form-row"><label>Git Ref</label><input name="git_ref" defaultValue={initial?.git_ref || 'main'} /></div>
            <div className="form-row"><label>Package Name</label><input name="package_name" defaultValue={initial?.package_name || ''} placeholder="@modelcontextprotocol/server-sqlite" /></div>
            
            <div className="form-row"><label>{t('services.config_field_transport')}</label><select name="transport" defaultValue={initial?.transport || 'stdio'}><option value="streamable_http">streamable_http</option><option value="sse">sse</option><option value="stdio">stdio</option></select></div>
            <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>{t('services.config_field_endpoint')}</label><input name="endpoint" defaultValue={initial?.endpoint || ''} placeholder="https://mcp.example.com" /></div>
            <div className="form-row"><label>{t('services.config_field_command')}</label><input name="command" defaultValue={initial?.command || ''} placeholder="npx" /></div>
            <div className="form-row"><label>{t('services.config_field_args')}</label><input name="args_json" defaultValue={initial?.args_json || ''} placeholder='["-y", "@modelcontextprotocol/server-sqlite"]' /></div>
            <div className="form-row"><label>{t('services.config_field_env')}</label><input name="env_json" defaultValue={initial?.env_json || ''} placeholder='{"FOO":"BAR"}' /></div>
            <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>{t('services.config_field_working_dir')}</label><input name="working_dir" defaultValue={initial?.working_dir || ''} /></div>
            <div className="form-row"><label>{t('services.config_field_timeout')}</label><input name="default_timeout_ms" type="number" defaultValue={initial?.default_timeout_ms || ''} /></div>
          </>
        )}
      </div>
      <div className="form-actions">
        <button type="submit" className="btn-sm" style={{ background: 'var(--accent)', color: '#fff' }}>{t('services.config_save')}</button>
        <button type="button" className="btn-sm" onClick={() => onSaved(initial)}>{t('services.config_cancel')}</button>
      </div>
    </form>
  );
}

/* ---------- Invoke tab ---------- */
function InvokeTab({ serviceId, tools }) {
  const { t } = useTranslation();
  const [toolName, setToolName] = useState('');
  const [argumentsJson, setArgumentsJson] = useState('{}');
  const [result, setResult] = useState(null);
  const [invoking, setInvoking] = useState(false);

  const handleInvoke = async () => {
    setInvoking(true);
    setResult(null);
    try {
      let args = {};
      try { args = JSON.parse(argumentsJson); } catch {}
      const res = await api.invokeTool(toolName, { arguments: args });
      setResult(res);
    } catch (e) {
      setResult({ is_error: true, content: [{ type: 'text', text: e.message }] });
    } finally {
      setInvoking(false);
    }
  };

  return (
    <div>
      <strong>{t('services.invoke_title')}</strong>
      <div style={{ marginTop: 8, display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'flex-end' }}>
        <div className="form-row" style={{ flex: 1, minWidth: 200 }}>
          <label>{t('services.invoke_tool_label')}</label>
          <select value={toolName} onChange={(e) => setToolName(e.target.value)}>
            <option value="">-- Select --</option>
            {tools.map((t) => <option key={t.id} value={t.tool_name}>{t.tool_name}</option>)}
          </select>
        </div>
        <div className="form-row" style={{ flex: 2, minWidth: 250 }}>
          <label>{t('services.invoke_arguments')}</label>
          <input value={argumentsJson} onChange={(e) => setArgumentsJson(e.target.value)} />
        </div>
        <button className="btn-sm" style={{ background: 'var(--accent)', color: '#fff' }} onClick={handleInvoke} disabled={!toolName || invoking}>
          {invoking ? t('services.invoking_btn') : t('services.invoke_btn')}
        </button>
      </div>

      {result && (
        <div className="code-block" style={{ marginTop: 10, whiteSpace: 'pre-wrap' }}>
          {result.is_error && <div style={{ color: '#dc2626', fontWeight: 700, marginBottom: 4 }}>{t('services.invoke_error')}</div>}
          {JSON.stringify(result, null, 2)}
        </div>
      )}
    </div>
  );
}

/* ---------- Skill config form ---------- */
function SkillConfigForm({ serviceId, initial, onSaved }) {
  const { t } = useTranslation();
  const [aiLoading, setAiLoading] = useState(false);

  const handleSave = async (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    try {
      const cfg = await api.upsertSkillConfig(serviceId, {
        source_type: fd.get('source_type'),
        git_url: fd.get('git_url') || null,
        git_ref: fd.get('git_ref') || null,
        package_name: fd.get('package_name') || null,
        package_manager: fd.get('package_manager') || null,
        entry_point: fd.get('entry_point') || null,
        params_schema_json: fd.get('params_schema_json') || null,
        local_dir: fd.get('local_dir') || null,
      });
      onSaved(cfg);
      alert(t('common.config_saved', { type: 'Skill' }));
    } catch (e) {
      alert(t('common.save_failed') + e.message);
    }
  };

  const handleAiConfigure = async () => {
    const gitUrl = document.querySelector('input[name="git_url"]')?.value;
    const packageName = document.querySelector('input[name="package_name"]')?.value;
    
    if (!gitUrl && !packageName) {
      alert(t('services.enter_url_first'));
      return;
    }

    setAiLoading(true);
    try {
      const data = await api.parseGithubMcp(gitUrl);

      if (data.run_command) {
        const parts = data.run_command.split(' ').filter(Boolean);
        if (parts.length > 0) {
          const cmdInput = document.querySelector('input[name="command"]');
          if (cmdInput) cmdInput.value = parts[0];
          const argsInput = document.querySelector('input[name="args_json"]');
          if (argsInput) {
            argsInput.value = parts.length > 1 ? JSON.stringify(parts.slice(1)) : '[]';
          }
        }
      }

      alert(t('services.ai_config_applied_entry') || 'Config applied');
    } catch (e) {
      alert((t('services.ai_config_failed') || 'Failed: ') + e.message);
    } finally {
      setAiLoading(false);
    }
  };

  return (
    <form onSubmit={handleSave}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 8 }}>
        <strong style={{ display: 'block' }}>{t('services.skills_config')}</strong>
        <button type="button" className="btn-sm" onClick={handleAiConfigure} disabled={aiLoading} style={{ background: 'var(--success)', color: '#fff' }}>
          {aiLoading ? '🪄 Analyzing...' : '🪄 Auto Configure (AI)'}
        </button>
      </div>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8, fontSize: 13 }}>
        <div className="form-row">
          <label>{t('services.source_type')}</label>
          <select name="source_type" defaultValue={initial?.source_type || 'git_repo'}>
            <option value="git_repo">{t('services.source_git')}</option>
            <option value="npm_package">{t('services.source_npm')}</option>
            <option value="pip_package">{t('services.source_pip')}</option>
            <option value="local_dir">{t('services.source_local')}</option>
          </select>
        </div>
        <div className="form-row"><label>{t('services.git_ref')}</label><input name="git_ref" defaultValue={initial?.git_ref || 'main'} placeholder="main" /></div>
        <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>{t('services.git_url')}</label><input name="git_url" defaultValue={initial?.git_url || ''} placeholder="https://github.com/org/repo" /></div>
        <div className="form-row"><label>{t('services.package_name')}</label><input name="package_name" defaultValue={initial?.package_name || ''} placeholder="my-skill" /></div>
        <div className="form-row"><label>{t('services.package_manager')}</label><input name="package_manager" defaultValue={initial?.package_manager || ''} placeholder="npm/pip" /></div>
        <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>{t('services.entry_point')}</label><input name="entry_point" defaultValue={initial?.entry_point || ''} placeholder="index.js" /></div>
        <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>{t('services.local_directory')}</label><input name="local_dir" defaultValue={initial?.local_dir || ''} placeholder="~/.gemini/config/skills/my-skill" /></div>
        <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>{t('services.params_schema')}</label><input name="params_schema_json" defaultValue={initial?.params_schema_json || ''} placeholder='{"type":"object"}' /></div>
      </div>
      <div className="form-actions">
        <button type="submit" className="btn-sm" style={{ background: 'var(--accent)', color: '#fff' }}>{t('common.save')}</button>
        <button type="button" className="btn-sm" onClick={() => onSaved(initial)}>{t('common.cancel')}</button>
      </div>
    </form>
  );
}

/* ---------- gRPC config form ---------- */
function GrpcConfigForm({ serviceId, initial, onSaved }) {
  const { t } = useTranslation();
  const handleSave = async (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    try {
      const cfg = await api.upsertGrpcConfig(serviceId, {
        proto_file: fd.get('proto_file') || null,
        service_name: fd.get('service_name') || null,
        method_name: fd.get('method_name') || null,
        request_schema_json: fd.get('request_schema_json') || null,
        response_schema_json: fd.get('response_schema_json') || null,
        endpoint: fd.get('endpoint') || null,
      });
      onSaved(cfg);
      alert(t('common.config_saved', { type: 'gRPC' }));
    } catch (e) {
      alert(t('common.save_failed') + e.message);
    }
  };

  return (
    <form onSubmit={handleSave}>
      <strong style={{ display: 'block', marginBottom: 8 }}>gRPC Config</strong>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8, fontSize: 13 }}>
        <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>Proto File</label><input name="proto_file" defaultValue={initial?.proto_file || ''} placeholder="/path/to/service.proto" /></div>
        <div className="form-row"><label>Service Name</label><input name="service_name" defaultValue={initial?.service_name || ''} placeholder="MyService" /></div>
        <div className="form-row"><label>Method Name</label><input name="method_name" defaultValue={initial?.method_name || ''} placeholder="MyMethod" /></div>
        <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>Endpoint</label><input name="endpoint" defaultValue={initial?.endpoint || ''} placeholder="localhost:50051" /></div>
        <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>Request Schema (JSON)</label><input name="request_schema_json" defaultValue={initial?.request_schema_json || ''} /></div>
        <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>Response Schema (JSON)</label><input name="response_schema_json" defaultValue={initial?.response_schema_json || ''} /></div>
      </div>
      <div className="form-actions">
        <button type="submit" className="btn-sm" style={{ background: 'var(--accent)', color: '#fff' }}>Save</button>
        <button type="button" className="btn-sm" onClick={() => onSaved(initial)}>Cancel</button>
      </div>
    </form>
  );
}

/* ---------- Auth config editor ---------- */
function AuthConfigEditor({ serviceId, initial, onSaved }) {
  const { t } = useTranslation();
  const handleSave = async (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    const authType = fd.get('auth_type');
    const configObj = {};
    
    // Build config object based on auth type
    if (authType === 'api_key') {
      configObj.header_name = fd.get('header_name');
      configObj.key_value = fd.get('key_value');
    } else if (authType === 'bearer_token') {
      configObj.token_value = fd.get('token_value');
    } else if (authType === 'oauth2') {
      configObj.client_id = fd.get('client_id');
      configObj.client_secret = fd.get('client_secret');
      configObj.token_url = fd.get('token_url');
      configObj.scopes = fd.get('scopes') || '';
    } else if (authType === 'basic_auth') {
      configObj.username = fd.get('username');
      configObj.password = fd.get('password');
    } else if (authType === 'custom_header') {
      configObj.header_name = fd.get('header_name');
      configObj.header_value = fd.get('header_value');
    } else if (authType === 'env_var_ref') {
      configObj.env_var_name = fd.get('env_var_name');
    }

    try {
      const cfg = await api.upsertAuthConfig(serviceId, {
        auth_type: authType,
        config_json: JSON.stringify(configObj),
      });
      onSaved(cfg);
      alert(t('common.config_saved', { type: 'Auth' }));
    } catch (e) {
      alert(t('common.save_failed') + e.message);
    }
  };

  const [authType, setAuthType] = useState(initial?.auth_type || 'none');

  return (
    <form onSubmit={handleSave} style={{ marginTop: 12, padding: 12, border: '1px solid var(--line)', borderRadius: 8 }}>
      <strong style={{ display: 'block', marginBottom: 8 }}>{t('services.auth_config')}</strong>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8, fontSize: 13 }}>
        <div className="form-row" style={{ gridColumn: '1 / -1' }}>
          <label>{t('services.auth_type')}</label>
          <select name="auth_type" value={authType} onChange={(e) => setAuthType(e.target.value)}>
            <option value="none">{t('common.none')}</option>
            <option value="api_key">API Key</option>
            <option value="bearer_token">Bearer Token</option>
            <option value="oauth2">OAuth2</option>
            <option value="basic_auth">Basic Auth</option>
            <option value="custom_header">Custom Header</option>
            <option value="env_var_ref">Environment Variable</option>
          </select>
        </div>
        
        {authType === 'api_key' && (
          <>
            <div className="form-row"><label>Header Name</label><input name="header_name" defaultValue="X-API-Key" required /></div>
            <div className="form-row"><label>Key Value</label><input name="key_value" required /></div>
          </>
        )}
        {authType === 'bearer_token' && (
          <div className="form-row" style={{ gridColumn: '1 / -1' }}><label>Token</label><input name="token_value" required /></div>
        )}
        {authType === 'oauth2' && (
          <>
            <div className="form-row"><label>Client ID</label><input name="client_id" required /></div>
            <div className="form-row"><label>Client Secret</label><input name="client_secret" type="password" required /></div>
            <div style={{ gridColumn: '1 / -1' }} className="form-row"><label>Token URL</label><input name="token_url" required placeholder="https://auth.example.com/token" /></div>
            <div className="form-row"><label>Scopes</label><input name="scopes" placeholder="read write" /></div>
          </>
        )}
        {authType === 'basic_auth' && (
          <>
            <div className="form-row"><label>Username</label><input name="username" required /></div>
            <div className="form-row"><label>Password</label><input name="password" type="password" required /></div>
          </>
        )}
        {authType === 'custom_header' && (
          <>
            <div className="form-row"><label>Header Name</label><input name="header_name" required /></div>
            <div className="form-row"><label>Header Value</label><input name="header_value" required /></div>
          </>
        )}
        {authType === 'env_var_ref' && (
          <div className="form-row" style={{ gridColumn: '1 / -1' }}><label>Environment Variable Name</label><input name="env_var_name" required placeholder="API_TOKEN" /></div>
        )}
      </div>
      <div className="form-actions">
        <button type="submit" className="btn-sm" style={{ background: 'var(--accent)', color: '#fff' }}>{t('services.save_auth')}</button>
        <button type="button" className="btn-sm" onClick={() => onSaved(initial)}>{t('common.cancel')}</button>
      </div>
    </form>
  );
}

/* ---------- Discovery Modal ---------- */
function DiscoveryModal({ onClose, onImported }) {
  const { t } = useTranslation();
  const [data, setData] = useState({ discovered_mcps: [], discovered_skills: [] });
  const [loading, setLoading] = useState(true);
  const [importing, setImporting] = useState(false);

  useEffect(() => {
    api.discoverLocalServices().then(res => {
      setData(res);
      setLoading(false);
    }).catch(e => {
      alert('Discovery failed: ' + e.message);
      setLoading(false);
    });
  }, []);

  const handleImportMcp = async (mcp) => {
    setImporting(true);
    try {
      const svc = await api.createService({
        tenant_id: 'default',
        service_type: 'mcp',
        name: `mcp-${mcp.server_name}`,
        display_name: `${mcp.server_name} (${mcp.source_agent})`,
        description: `Imported from ${mcp.source_agent} MCP config`,
      });
      await api.upsertMcpServiceConfig(svc.id, {
        mode: 'external',
        transport: 'stdio',
        command: mcp.command,
        args_json: JSON.stringify(mcp.args),
        env_json: JSON.stringify(mcp.env),
      });
      alert(`Imported MCP: ${mcp.server_name}`);
      onImported();
    } catch (e) {
      alert('Import failed: ' + e.message);
    } finally {
      setImporting(false);
    }
  };

  const handleImportSkill = async (skill) => {
    setImporting(true);
    try {
      const svc = await api.createService({
        tenant_id: 'default',
        service_type: 'skills',
        name: `skill-${skill.skill_name}`,
        display_name: skill.skill_name,
        description: skill.description || 'Imported Skill',
      });
      await api.upsertSkillConfig(svc.id, {
        source_type: 'local_dir',
        local_dir: skill.local_dir,
      });
      alert(`Imported Skill: ${skill.skill_name}`);
      onImported();
    } catch (e) {
      alert('Import failed: ' + e.message);
    } finally {
      setImporting(false);
    }
  };

  return (
    <div className="modal-overlay" onClick={onClose}>
      <div className="modal" onClick={e => e.stopPropagation()} style={{ maxWidth: 800 }}>
        <h2>Local Discovery</h2>
        <p className="muted" style={{ marginBottom: 16 }}>Scanning local Claude, Cursor, Gemini MCP configs, and Antigravity Skills...</p>
        
        {loading ? <p>Loading...</p> : (
          <div style={{ maxHeight: '60vh', overflowY: 'auto' }}>
            {data.discovered_mcps.length === 0 && data.discovered_skills.length === 0 && (
              <p className="muted">No local services found.</p>
            )}

            {data.discovered_mcps.length > 0 && (
              <div style={{ marginBottom: 24 }}>
                <h3 style={{ borderBottom: '1px solid var(--line)', paddingBottom: 8, marginBottom: 12 }}>Discovered MCP Servers</h3>
                <div style={{ display: 'grid', gap: 12 }}>
                  {data.discovered_mcps.map((mcp, i) => (
                    <div key={i} style={{ border: '1px solid var(--line)', padding: 12, borderRadius: 6, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                      <div>
                        <strong style={{ fontSize: 16 }}>{mcp.server_name}</strong>
                        <span className="badge badge-mcp" style={{ marginLeft: 8 }}>{mcp.source_agent}</span>
                        <p className="mono muted" style={{ fontSize: 12, marginTop: 4 }}>{mcp.command} {mcp.args.join(' ')}</p>
                      </div>
                      <button className="btn-sm" style={{ background: 'var(--accent)', color: '#fff' }} disabled={importing} onClick={() => handleImportMcp(mcp)}>Import</button>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {data.discovered_skills.length > 0 && (
              <div>
                <h3 style={{ borderBottom: '1px solid var(--line)', paddingBottom: 8, marginBottom: 12 }}>Discovered Local Skills</h3>
                <div style={{ display: 'grid', gap: 12 }}>
                  {data.discovered_skills.map((skill, i) => (
                    <div key={i} style={{ border: '1px solid var(--line)', padding: 12, borderRadius: 6, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                      <div>
                        <strong style={{ fontSize: 16 }}>{skill.skill_name}</strong>
                        <span className="badge badge-skills" style={{ marginLeft: 8 }}>{skill.source}</span>
                        <p className="muted" style={{ fontSize: 13, marginTop: 4 }}>{skill.description}</p>
                        <p className="mono muted" style={{ fontSize: 11, marginTop: 2 }}>{skill.local_dir}</p>
                      </div>
                      <button className="btn-sm" style={{ background: 'var(--accent)', color: '#fff' }} disabled={importing} onClick={() => handleImportSkill(skill)}>Import</button>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}

        <div className="form-actions" style={{ marginTop: 24 }}>
          <button type="button" className="btn-secondary" onClick={onClose}>Close</button>
        </div>
      </div>
    </div>
  );
}
