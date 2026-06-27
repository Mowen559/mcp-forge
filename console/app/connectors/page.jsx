'use client';

import { useState, useEffect, useCallback } from 'react';
import Link from 'next/link';
import LangSwitcher from '../../components/LangSwitcher';
import { useTranslation } from '../../i18n/context';
import * as api from '../../lib/api';

const connectorMeta = {
  codex: { icon: '🤖', color: '#6366f1', label: 'Codex' },
  claude: { icon: '🧠', color: '#d97706', label: 'Claude' },
  cursor: { icon: '💻', color: '#059669', label: 'Cursor' },
  openai: { icon: '✨', color: '#10a37f', label: 'OpenAI' },
  gemini: { icon: '🌌', color: '#8b5cf6', label: 'Gemini' },
};

const registerFnMap = {
  codex: api.registerCodex,
  claude: api.registerClaude,
  cursor: api.registerCursor,
  gemini: api.registerGemini,
};

export default function ConnectorsPage() {
  const { t } = useTranslation();
  const [bootstrap, setBootstrap] = useState(null);
  const [tools, setTools] = useState([]);
  const [schemas, setSchemas] = useState({});
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState(null);
  const [selectedConnector, setSelectedConnector] = useState(null);
  const [detectedAgents, setDetectedAgents] = useState(null);
  const [detecting, setDetecting] = useState(false);
  const [registering, setRegistering] = useState({});
  const [toast, setToast] = useState(null);

  const showToast = useCallback((type, text) => {
    setToast({ type, text });
    setTimeout(() => setToast(null), 4000);
  }, []);

  const [services, setServices] = useState([]);
  const [selectedAgentDetails, setSelectedAgentDetails] = useState(null);
  const [showLocalModal, setShowLocalModal] = useState(null);

  const load = useCallback(async () => {
    try {
      setLoading(true);
      const [boot, allTools, allServices] = await Promise.all([
        api.getBootstrap(),
        api.listAllTools(),
        api.getServices().catch(() => []),
      ]);
      setBootstrap(boot);
      setTools(allTools);
      setServices(allServices);

      // Fetch schema for each tool
      const schemaMap = {};
      for (const tool of allTools) {
        try {
          schemaMap[tool.tool_name] = await api.getToolSchema(tool.tool_name);
        } catch { schemaMap[tool.tool_name] = null; }
      }
      setSchemas(schemaMap);
    } catch (e) {
      setError(e.message);
    } finally {
      setLoading(false);
    }
  }, []);

  const handleDetect = useCallback(async () => {
    setDetecting(true);
    try {
      const result = await api.detectAgents();
      setDetectedAgents(result.agents);
    } catch (e) {
      alert(t('common.error_prefix') + e.message);
    } finally {
      setDetecting(false);
    }
  }, [t]);

  useEffect(() => { 
    load(); 
    handleDetect();
  }, [load, handleDetect]);

  const connectorDefs = bootstrap?.supported_connectors || [];
  const allTools = tools;

  const handleRegister = async (agentType) => {
    if (!confirm(t('connectors.register_confirm', { agent: agentType }))) return;
    setRegistering(prev => ({ ...prev, [agentType]: true }));
    try {
      const fn = registerFnMap[agentType];
      if (!fn) {
        showToast('err', t('connectors.register_failed') + t('connectors.unsupported_agent'));
        return;
      }
      const result = await fn();
      if (result.success) {
        showToast('ok', t('connectors.register_success'));
        handleDetect();
      } else {
        showToast('err', t('connectors.register_failed') + result.message);
      }
    } catch (e) {
      showToast('err', t('connectors.register_failed') + e.message);
    } finally {
      setRegistering(prev => ({ ...prev, [agentType]: false }));
    }
  };

  const isAgentDetected = (agentType) => {
    if (!detectedAgents) return false;
    const agent = detectedAgents.find(a => a.agent_type === agentType);
    return agent?.detected || false;
  };

  const generatePayload = (connector) => {
    const connectorTools = tools.filter(t => (t.tags || []).includes(`connector:${connector}`));
    switch (connector) {
      case 'codex':
        return {
          schema_version: 'v1',
          tools: connectorTools.map((t) => {
            const s = schemas[t.tool_name];
            return {
              name: t.tool_name,
              description: t.description,
              input_schema: s?.input_schema || { type: 'object' },
            };
          }),
        };
      case 'claude':
        return {
          mcpServers: {
            'ai-service-repository': {
              command: 'ai-service-repository-server',
              args: ['--mcp-gateway'],
              env: {},
            }
          }
        };
      case 'cursor':
        return {
          mcp_tools: connectorTools.map((t) => t.tool_name),
          mcp_servers: {
            'ai-service-repository': {
              command: 'ai-service-repository-server',
              args: ['--mcp-gateway'],
              env: {},
            }
          }
        };
      case 'gemini':
        return {
          mcpServers: {
            'ai-service-repository': {
              command: 'ai-service-repository-server',
              args: ['--mcp-gateway'],
              env: {},
            }
          }
        };
      case 'openai':
        return {
          functions: connectorTools.map((t) => ({
            name: t.tool_name,
            description: t.description,
            parameters: schemas[t.tool_name]?.input_schema || { type: 'object' },
          })),
        };
      default:
        return { exported_tools: connectorTools.map((t) => t.tool_name) };
    }
  };

  const handleDownload = (connector) => {
    const payload = generatePayload(connector);
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${connector}-export.json`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleUnlink = async (service, connector) => {
    if (!confirm(`Unlink ${service.name} from ${connector}?`)) return;
    try {
      const newTags = service.tags.filter(t => t !== `connector:${connector}`);
      await api.updateServiceTags(service.id, newTags);
      
      if (service.service_type === 'skills') {
        try {
          // Attempt to also physically uninstall it so the agent stops detecting it
          await api.uninstallSkill(connector, service.name);
        } catch (err) {
          console.warn("Could not uninstall local skill:", err);
        }
      }
      
      load();
      handleDetect();
    } catch (e) {
      showToast('err', t('connectors.unlink_service_failed') + e.message);
    }
  };

  const handleLink = async (serviceId, connector) => {
    try {
      const service = services.find(s => s.id === serviceId);
      if (!service) return;
      const newTags = [...(service.tags || []), `connector:${connector}`];
      await api.updateServiceTags(service.id, newTags);
      load();
      handleDetect();
    } catch (e) {
      showToast('err', t('connectors.link_service_failed') + e.message);
    }
  };

  const handleUnlinkTool = async (tool, connector) => {
    if (!confirm(`Unlink tool ${tool.tool_name} from ${connector}?`)) return;
    try {
      const newTags = (tool.tags || []).filter(t => t !== `connector:${connector}`);
      await api.updateToolTags(tool.id, newTags);
      load();
      handleDetect();
    } catch (e) {
      showToast('err', t('connectors.unlink_tool_failed') + e.message);
    }
  };

  const handleLinkTool = async (toolId, connector) => {
    try {
      const tool = tools.find(t => t.id === toolId);
      if (!tool) return;
      const newTags = [...(tool.tags || []), `connector:${connector}`];
      await api.updateToolTags(tool.id, newTags);
      load();
      handleDetect();
    } catch (e) {
      showToast('err', t('connectors.link_tool_failed') + e.message);
    }
  };

  const handleUninstallLocal = async (skillName, connector) => {
    if (!confirm(`Uninstall local skill ${skillName} from ${connector}?\nThis will physically delete the skill directory from the agent's config.`)) return;
    try {
      await api.uninstallSkill(connector, skillName);
      load();
      handleDetect();
    } catch (e) {
      showToast('err', t('connectors.uninstall_skill_failed') + e.message);
    }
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
            <h2 style={{ margin: 0 }}>{t('connectors.title')}</h2>
            <p className="muted" style={{ margin: 0 }}>{t('connectors.description')}</p>
          </div>
          <div style={{ display: 'flex', gap: 16, alignItems: 'center' }}>
            <button className="btn-secondary" onClick={load}>{t('common.refresh')}</button>
          </div>
        </div>

        <div style={{ background: 'var(--bg-secondary)', border: '1px solid var(--line)', borderRadius: 8, padding: 16, marginBottom: 24 }}>
          <h3 style={{ margin: '0 0 8px 0', fontSize: 16, display: 'flex', alignItems: 'center', gap: 8 }}>
            <span>🌐</span> Universal MCP Gateway
          </h3>
          <p className="muted" style={{ margin: '0 0 12px 0', fontSize: 14 }}>
            The platform acts as a unified MCP Gateway. You can connect external agents (like Dify, FastGPT, or Claude Desktop) directly to this endpoint to access all deployed tools at once.
          </p>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <code style={{ background: 'var(--bg)', padding: '6px 12px', borderRadius: 4, border: '1px solid var(--line)', fontSize: 13, userSelect: 'all', flex: 1 }}>
              http://127.0.0.1:18180/mcp/gateway
            </code>
            <button className="btn-secondary btn-sm" onClick={() => {
              navigator.clipboard.writeText('http://127.0.0.1:18180/mcp/gateway');
              alert(t('connectors.copied'));
            }}>Copy URL</button>
          </div>
        </div>

      {loading && <div style={{ textAlign: 'center', padding: 24, color: 'var(--muted)' }}>{t('common.loading')}</div>}
      {error && <p className="error">{t('common.error_prefix')} {error}</p>}

      {!loading && !error && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 32 }}>
          <section>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(200px, 1fr))', gap: 16 }}>
              <div className="card stat-card" style={{ margin: 0 }}>
                <h2 style={{ fontSize: 14 }}>{t('connectors.stat_tools')}</h2>
                <p className="stat-number">{allTools.length}</p>
                <p className="muted" style={{ fontSize: 12 }}>{t('connectors.stat_tools_desc')}</p>
              </div>
              <div className="card stat-card" style={{ margin: 0 }}>
                <h2 style={{ fontSize: 14 }}>{t('connectors.stat_connectors')}</h2>
                <p className="stat-number">{connectorDefs.length}</p>
                <p className="muted" style={{ fontSize: 12 }}>{t('connectors.stat_connectors_desc')}</p>
              </div>
              <div className="card stat-card" style={{ margin: 0 }}>
                <h2 style={{ fontSize: 14 }}>{t('connectors.stat_schemas')}</h2>
                <p className="stat-number">{Object.keys(schemas).filter(k => schemas[k]).length}</p>
                <p className="muted" style={{ fontSize: 12 }}>{t('connectors.stat_schemas_desc', { loaded: Object.keys(schemas).filter(k => schemas[k]).length, total: allTools.length })}</p>
              </div>
            </div>
          </section>

          <section>
            <h2 className="section-title" style={{ marginBottom: 16 }}>{t('connectors.connectors_title')}</h2>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: 18 }}>
            {connectorDefs.map((conn) => {
              const meta = connectorMeta[conn] || { icon: '🔌', color: '#6b7280', label: conn };
              const agentDetected = isAgentDetected(conn);
              const assignedServices = services.filter(s => (s.tags || []).includes(`connector:${conn}`));
              return (
                <div key={conn}>
                  <article
                    className="card connector-card"
                    style={{ margin: 0, cursor: 'pointer' }}
                    onClick={() => setSelectedAgentDetails(conn)}
                  >
                    <div className="card-header">
                      <span style={{ fontSize: 28, color: meta.color }}>{meta.icon}</span>
                      {agentDetected && <span className="badge status-ok" style={{ fontSize: 10 }}>{t('connectors.detected')}</span>}
                    </div>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginTop: 12 }}>
                      <h2 style={{ textTransform: 'capitalize', fontSize: 16, margin: 0 }}>{meta.label}</h2>
                      <button 
                        className="btn-xs btn-secondary" 
                        onClick={(e) => { e.stopPropagation(); setSelectedAgentDetails(conn); }}
                      >
                        {t('common.details')}
                      </button>
                    </div>
                    <p className="muted" style={{ margin: '4px 0 0 0', fontSize: 13 }}>{t('connectors.registered_services_count', { count: assignedServices.length })}</p>
                  </article>
                </div>
              );
            })}
            </div>
          </section>


        </div>
      )}

      </div>
      {selectedAgentDetails && (
        <div className="modal-overlay" onClick={() => setSelectedAgentDetails(null)}>
          <div className="modal" onClick={e => e.stopPropagation()} style={{ maxWidth: 680, width: '100%' }}>
            <div className="modal-header" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', marginBottom: 16 }}>
              <h3 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}>
                <span style={{ fontSize: 24, color: connectorMeta[selectedAgentDetails]?.color || '#6b7280' }}>
                  {connectorMeta[selectedAgentDetails]?.icon || '🔌'}
                </span>
                {connectorMeta[selectedAgentDetails]?.label || selectedAgentDetails}
              </h3>
              <button style={{ background: 'none', border: 'none', fontSize: 18, cursor: 'pointer', color: 'var(--muted)', padding: 4, lineHeight: 1 }} onClick={() => setSelectedAgentDetails(null)}>✕</button>
            </div>
            <div className="modal-body">
              {(() => {
                const agentInfo = detectedAgents?.find(a => a.agent_type === selectedAgentDetails);
                const assignedServices = services.filter(s => (s.tags || []).includes(`connector:${selectedAgentDetails}`));
                const assignedTools = tools.filter(t => (t.tags || []).includes(`connector:${selectedAgentDetails}`));
                
                return (
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 24 }}>
                    {agentInfo && (
                      <div>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 12 }}>
                          <span className={`badge ${agentInfo.detected ? 'status-ok' : 'status-muted'}`}>
                            {agentInfo.detected ? t('connectors.status_detected') : t('connectors.status_not_detected')}
                          </span>
                          {agentInfo.detected && <span className="muted" style={{ fontSize: 12 }}>{t('connectors.agent_found', { agent: agentInfo.label })}</span>}
                        </div>
                        
                        {agentInfo.detected && (
                          <div style={{ background: 'var(--bg-secondary)', padding: 12, borderRadius: 6, display: 'flex', flexDirection: 'column', gap: 8 }}>
                            {agentInfo.config_path && <div style={{ fontSize: 12 }}><strong className="muted">{t('connectors.config_path')}:</strong><br/><span className="mono" style={{ wordBreak: 'break-all' }}>{agentInfo.config_path}</span></div>}
                            {agentInfo.mcp_path && <div style={{ fontSize: 12 }}><strong className="muted">{t('connectors.mcp_path')}:</strong><br/><span className="mono" style={{ wordBreak: 'break-all' }}>{agentInfo.mcp_path}</span></div>}
                            {agentInfo.skills_path && <div style={{ fontSize: 12 }}><strong className="muted">{t('connectors.skills_path')}:</strong><br/><span className="mono" style={{ wordBreak: 'break-all' }}>{agentInfo.skills_path}</span></div>}
                          </div>
                        )}
                      </div>
                    )}

                    {agentInfo?.registered_services?.length > 0 && (() => {
                      const mcpLocals = agentInfo.registered_services.filter(s => s.command);
                      const skillLocals = agentInfo.registered_services.filter(s => !s.command);
                      return (
                        <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
                          {mcpLocals.length > 0 && (
                            <div>
                              <div className="detail-header" style={{ marginBottom: 12, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                                <div>
                                  <strong style={{ fontSize: 16 }}>{t('connectors.local_config_mcp')}</strong>
                                  <p className="muted" style={{ fontSize: 12, margin: '4px 0 0 0' }}>{t('connectors.local_config_mcp_desc', { count: mcpLocals.length })}</p>
                                </div>
                                <button className="btn-sm" onClick={() => setShowLocalModal('mcp')}>{t('common.details')}</button>
                              </div>
                            </div>
                          )}
                          {skillLocals.length > 0 && (
                            <div>
                              <div className="detail-header" style={{ marginBottom: 12, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                                <div>
                                  <strong style={{ fontSize: 16 }}>{t('connectors.local_config_skills')}</strong>
                                  <p className="muted" style={{ fontSize: 12, margin: '4px 0 0 0' }}>{t('connectors.local_config_skills_desc', { count: skillLocals.length })}</p>
                                </div>
                                <button className="btn-sm" onClick={() => setShowLocalModal('skills')}>{t('common.details')}</button>
                              </div>
                            </div>
                          )}
                        </div>
                      );
                    })()}

                    <hr style={{ borderTop: '1px solid var(--line)', borderBottom: 'none', margin: '16px 0' }} />

                    <div>
                      <div className="detail-header" style={{ marginBottom: 16, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                        <strong style={{ fontSize: 16 }}>{t('connectors.registered_services_tools')}</strong>
                        <Link href="/services"><button className="btn-sm">{t('connectors.manage_services')}</button></Link>
                      </div>
                      
                      {(() => {
                        const mcpServices = assignedServices.filter(s => s.service_type === 'mcp');
                        const skillServices = assignedServices.filter(s => s.service_type === 'skills');
                        
                        return (
                          <div style={{ display: 'flex', flexDirection: 'column', gap: 24 }}>
                            {/* MCP SECTION */}
                            <div style={{ padding: 12, border: '1px solid var(--line)', borderRadius: 8 }}>
                              <strong style={{ display: 'block', marginBottom: 12 }}>{t('connectors.mcp_servers')}</strong>
                              {mcpServices.length === 0 ? (
                                <p className="muted" style={{ fontSize: 13, margin: '0 0 12px 0' }}>{t('connectors.no_mcp_assigned')}</p>
                              ) : (
                                <div style={{ display: 'grid', gap: 8, marginBottom: 16 }}>
                                  {mcpServices.map(svc => (
                                    <div key={svc.id} style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '8px 12px', border: '1px solid var(--line)', borderRadius: 6 }}>
                                      <div>
                                        <strong style={{ fontSize: 14 }}>{svc.display_name || svc.name}</strong>
                                        <div className="mono muted" style={{ fontSize: 11, marginTop: 4 }}>{svc.name}</div>
                                      </div>
                                      <button className="btn-xs btn-danger" onClick={() => handleUnlink(svc, selectedAgentDetails)}>{t('connectors.unlink')}</button>
                                    </div>
                                  ))}
                                </div>
                              )}
                              
                              <div style={{ borderTop: '1px dashed var(--line)', paddingTop: 12 }}>
                                {(() => {
                                  const unlinkedMcp = services.filter(s => s.service_type === 'mcp' && !(s.tags || []).includes(`connector:${selectedAgentDetails}`));
                                  if (unlinkedMcp.length === 0) return <p className="muted" style={{ fontSize: 12, margin: 0 }}>{t('connectors.all_linked')}</p>;
                                  return (
                                    <div style={{ display: 'flex', gap: 8 }}>
                                      <select id="link-mcp-select" className="input" style={{ flex: 1, padding: '4px 8px', fontSize: 13 }}>
                                        <option value="">{t('connectors.select_mcp_link')}</option>
                                        {unlinkedMcp.map(svc => <option key={svc.id} value={svc.id}>{svc.display_name || svc.name}</option>)}
                                      </select>
                                      <button className="btn-sm btn-secondary" onClick={() => {
                                        const sel = document.getElementById('link-mcp-select');
                                        if (sel && sel.value) {
                                          handleLink(sel.value, selectedAgentDetails);
                                          sel.value = '';
                                        }
                                      }}>{t('connectors.link')}</button>
                                    </div>
                                  );
                                })()}
                              </div>
                            </div>

                            {/* SKILLS SECTION */}
                            <div style={{ padding: 12, border: '1px solid var(--line)', borderRadius: 8 }}>
                              <strong style={{ display: 'block', marginBottom: 12 }}>{t('connectors.skills_tools')}</strong>
                              {skillServices.length === 0 ? (
                                <p className="muted" style={{ fontSize: 13, margin: '0 0 12px 0' }}>{t('connectors.no_skills_assigned')}</p>
                              ) : (
                                <div style={{ display: 'grid', gap: 8, marginBottom: 16 }}>
                                  {skillServices.map(svc => {
                                    const svcTools = tools.filter(t => t.service_id === svc.id);
                                    return (
                                    <div key={svc.id} style={{ display: 'flex', flexDirection: 'column', gap: 12, padding: '12px', border: '1px solid var(--line)', borderRadius: 6 }}>
                                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                                        <div>
                                          <strong style={{ fontSize: 14 }}>[SERVICE] {svc.display_name || svc.name}</strong>
                                          <div className="mono muted" style={{ fontSize: 11, marginTop: 4 }}>{svc.name}</div>
                                        </div>
                                        <button className="btn-xs btn-danger" onClick={() => handleUnlink(svc, selectedAgentDetails)}>{t('connectors.unlink')}</button>
                                      </div>
                                      
                                      {/* Sub-level individual skills binding */}
                                      {svcTools.length > 0 && (
                                        <div style={{ paddingTop: 12, borderTop: '1px dashed var(--line)' }}>
                                          <strong style={{ fontSize: 12, color: 'var(--text-muted)', display: 'block', marginBottom: 8 }}>{t('connectors.individual_tools') || 'Individual Skills'}:</strong>
                                          <div style={{ display: 'grid', gap: 6 }}>
                                            {svcTools.map(tool => {
                                              const isLinked = (tool.tags || []).includes(`connector:${selectedAgentDetails}`);
                                              return (
                                                <div key={tool.id} style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '6px 10px', background: 'var(--bg-secondary)', borderRadius: 4 }}>
                                                  <div>
                                                    <span style={{ fontSize: 13 }}>{tool.tool_name}</span>
                                                    <span className="mono muted" style={{ fontSize: 10, marginLeft: 8 }}>{tool.status}</span>
                                                  </div>
                                                  {isLinked ? (
                                                    <button className="btn-xs btn-danger" onClick={() => handleUnlinkTool(tool, selectedAgentDetails)}>{t('connectors.unlink')}</button>
                                                  ) : (
                                                    <button className="btn-xs btn-primary" onClick={() => handleLinkTool(tool.id, selectedAgentDetails)}>{t('connectors.link')}</button>
                                                  )}
                                                </div>
                                              );
                                            })}
                                          </div>
                                        </div>
                                      )}
                                    </div>
                                  )})}
                                </div>
                              )}
                              
                              <div style={{ borderTop: '1px dashed var(--line)', paddingTop: 12 }}>
                                {(() => {
                                  const unlinkedSkillSvcs = services.filter(s => s.service_type === 'skills' && !(s.tags || []).includes(`connector:${selectedAgentDetails}`));
                                  if (unlinkedSkillSvcs.length === 0) return <p className="muted" style={{ fontSize: 12, margin: 0 }}>{t('connectors.all_linked')}</p>;
                                  return (
                                    <div style={{ display: 'flex', gap: 8 }}>
                                      <select id="link-skill-select" className="input" style={{ flex: 1, padding: '4px 8px', fontSize: 13 }}>
                                        <option value="">{t('connectors.select_skill_link')}</option>
                                        {unlinkedSkillSvcs.length > 0 && (
                                          <optgroup label={t('connectors.skill_services')}>
                                            {unlinkedSkillSvcs.map(svc => <option key={`svc_${svc.id}`} value={`svc_${svc.id}`}>{svc.display_name || svc.name}</option>)}
                                          </optgroup>
                                        )}
                                      </select>
                                      <button className="btn-sm btn-secondary" onClick={() => {
                                        const sel = document.getElementById('link-skill-select');
                                        if (sel && sel.value) {
                                          if (sel.value.startsWith('svc_')) handleLink(sel.value.replace('svc_', ''), selectedAgentDetails);
                                          sel.value = '';
                                        }
                                      }}>{t('connectors.link')}</button>
                                    </div>
                                  );
                                })()}
                              </div>
                            </div>
                          </div>
                        );
                      })()}
                    </div>

                    <div style={{ borderTop: '1px solid var(--line)', paddingTop: 16, display: 'flex', gap: 8, justifyContent: 'flex-end', flexWrap: 'wrap' }}>
                      {registerFnMap[selectedAgentDetails] && (
                        <button
                          className="btn-primary"
                          onClick={() => handleRegister(selectedAgentDetails)}
                          disabled={registering[selectedAgentDetails]}
                        >
                          {registering[selectedAgentDetails] ? t('connectors.registering') : t('connectors.auto_register')}
                        </button>
                      )}
                      <button className="btn-secondary" onClick={() => handleDownload(selectedAgentDetails)}>{t('connectors.download')}</button>
                      <button className="btn-secondary" onClick={() => {
                        navigator.clipboard.writeText(JSON.stringify(generatePayload(selectedAgentDetails), null, 2));
                        alert(t('connectors.copied'));
                      }}>{t('connectors.copy')}</button>
                    </div>

                  </div>
                );

              })()}
            </div>
          </div>
        </div>
      )}

      {showLocalModal && (
        <div className="modal-overlay" onClick={() => setShowLocalModal(null)} style={{ zIndex: 1100 }}>
          <div className="modal" onClick={e => e.stopPropagation()} style={{ maxWidth: 680, width: '100%', maxHeight: '80vh', display: 'flex', flexDirection: 'column' }}>
            <div className="modal-header" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', marginBottom: 16 }}>
              <h3 style={{ margin: 0 }}>
                {showLocalModal === 'skills' ? t('connectors.local_config_skills') : t('connectors.local_config_mcp')}
              </h3>
              <button style={{ background: 'none', border: 'none', fontSize: 18, cursor: 'pointer', color: 'var(--muted)', padding: 4, lineHeight: 1 }} onClick={() => setShowLocalModal(null)}>✕</button>
            </div>
            <div className="modal-body" style={{ overflowY: 'auto', flex: 1, paddingRight: 8 }}>
              {(() => {
                const agentInfo = detectedAgents?.find(a => a.agent_type === selectedAgentDetails);
                if (!agentInfo) return null;
                const items = showLocalModal === 'skills' 
                  ? agentInfo.registered_services.filter(s => !s.command)
                  : agentInfo.registered_services.filter(s => s.command);
                
                return (
                  <div style={{ display: 'grid', gap: 8 }}>
                    {items.map((svc, i) => (
                      <div key={`modal_loc_${i}`} style={{ display: 'flex', flexDirection: 'column', padding: '8px 12px', border: '1px solid var(--line)', borderRadius: 6, background: 'var(--bg-secondary)' }}>
                        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                          <strong style={{ fontSize: 14 }}>{svc.name}</strong>
                          <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
                            <span className="badge" style={{ fontSize: 10, background: 'rgba(255,255,255,0.1)' }}>{t('connectors.local_config')}</span>
                            {showLocalModal === 'skills' && (
                               <button className="btn-xs btn-danger" onClick={(e) => { e.stopPropagation(); handleUninstallLocal(svc.name, selectedAgentDetails); }}>{t('connectors.uninstall')}</button>
                            )}
                          </div>
                        </div>
                        {showLocalModal === 'mcp' && (
                          <div className="mono muted" style={{ fontSize: 11, marginTop: 4 }}>$ {svc.command}</div>
                        )}
                      </div>
                    ))}
                  </div>
                );
              })()}
            </div>
          </div>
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
    </main>
  );
}
