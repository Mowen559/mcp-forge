create table if not exists airepo_services (
  id text primary key,
  tenant_id text not null,
  project_id text null,
  environment text null,
  service_type text not null,
  name text not null,
  display_name text not null,
  description text not null default '',
  status text not null,
  category text null,
  tags_json text null default '[]',
  version text null,
  owner_subject_type text null,
  owner_subject_id text null,
  created_at text not null default current_timestamp,
  updated_at text not null default current_timestamp,
  deleted_at text null
);

create unique index if not exists uk_airepo_services_scope_name
  on airepo_services (tenant_id, ifnull(project_id, ''), ifnull(environment, ''), name);

create table if not exists airepo_service_http_configs (
  service_id text primary key,
  base_url text not null,
  registration_mode text not null,
  openapi_source_type text not null,
  openapi_source_value text null,
  default_headers_json text null,
  default_timeout_ms integer null,
  auth_config_id text null,
  updated_at text not null default current_timestamp,
  foreign key (service_id) references airepo_services (id) on delete cascade
);

create table if not exists airepo_tools (
  id text primary key,
  service_id text not null,
  tool_name text not null,
  display_name text not null,
  description text not null default '',
  status text not null,
  adapter_kind text null,
  timeout_ms integer null,
  input_schema_id text null,
  output_schema_id text null,
  tags_json text null default '[]',
  created_at text not null default current_timestamp,
  updated_at text not null default current_timestamp,
  foreign key (service_id) references airepo_services (id) on delete cascade
);

create unique index if not exists uk_airepo_tools_service_name
  on airepo_tools (service_id, tool_name);

create table if not exists airepo_tool_http_configs (
  tool_id text primary key,
  path text not null,
  method text not null,
  query_schema_json text null,
  header_schema_json text null,
  body_schema_json text null,
  response_extract_path text null,
  response_schema_json text null,
  updated_at text not null default current_timestamp,
  foreign key (tool_id) references airepo_tools (id) on delete cascade
);

create table if not exists airepo_invocation_records (
  id text primary key,
  trace_id text not null,
  service_id text not null,
  tool_id text not null,
  invoker_subject_type text null default 'user',
  invoker_subject_id text null,
  request_snapshot text null,
  response_snapshot text null,
  success integer not null,
  error_code text null,
  duration_ms integer null,
  created_at text not null default current_timestamp,
  foreign key (service_id) references airepo_services (id) on delete cascade,
  foreign key (tool_id) references airepo_tools (id) on delete cascade
);

create table if not exists airepo_service_mcp_configs (
  service_id text primary key,
  mode text not null,
  transport text not null,
  endpoint text null,
  command text null,
  args_json text null,
  env_json text null,
  working_dir text null,
  default_timeout_ms integer null,
  runner_node_id text null,
  initialize_policy text null,
  sync_policy text null,
  source_type text null,
  package_name text null,
  git_url text null,
  git_ref text null,
  updated_at text not null default current_timestamp,
  foreign key (service_id) references airepo_services (id) on delete cascade
);

create table if not exists airepo_tool_mcp_configs (
  tool_id text primary key,
  remote_tool_name text not null,
  mcp_input_schema_json text null,
  last_synced_at text null,
  sync_source_hash text null,
  updated_at text not null default current_timestamp,
  foreign key (tool_id) references airepo_tools (id) on delete cascade
);

create table if not exists airepo_runner_nodes (
  id text primary key,
  node_name text not null,
  node_type text not null,
  host_label text null,
  base_url text not null,
  status text not null,
  capabilities_json text null,
  last_heartbeat_at text null,
  last_seen_version text null,
  created_at text not null default current_timestamp,
  updated_at text not null default current_timestamp
);

create unique index if not exists uk_airepo_runner_nodes_name
  on airepo_runner_nodes (node_name);

create table if not exists airepo_runtime_specs (
  id text primary key,
  service_id text not null,
  runner_node_id text not null,
  command text not null,
  args_json text null,
  env_json text null,
  working_dir text null,
  transport text not null,
  endpoint_hint text null,
  healthcheck_type text null,
  healthcheck_config_json text null,
  launch_mode text null,
  restart_policy text not null default 'on_failure',
  startup_timeout_ms integer not null default 30000,
  shutdown_timeout_ms integer not null default 10000,
  created_at text not null default current_timestamp,
  updated_at text not null default current_timestamp,
  foreign key (service_id) references airepo_services (id) on delete cascade,
  foreign key (runner_node_id) references airepo_runner_nodes (id) on delete cascade
);

create table if not exists airepo_runtime_instances (
  id text primary key,
  runtime_spec_id text not null,
  service_id text not null,
  runner_node_id text not null,
  status text not null,
  process_ref text null,
  resolved_endpoint text null,
  started_at text null,
  last_heartbeat_at text null,
  last_error text null,
  metadata_json text null,
  created_at text not null default current_timestamp,
  updated_at text not null default current_timestamp,
  foreign key (runtime_spec_id) references airepo_runtime_specs (id) on delete cascade,
  foreign key (service_id) references airepo_services (id) on delete cascade,
  foreign key (runner_node_id) references airepo_runner_nodes (id) on delete cascade
);

-- Auth configs
create table if not exists airepo_auth_configs (
  id text primary key,
  service_id text not null,
  auth_type text not null,
  config_json text not null,
  created_at text not null default current_timestamp,
  updated_at text not null default current_timestamp,
  foreign key (service_id) references airepo_services (id) on delete cascade
);

create unique index if not exists uk_airepo_auth_configs_service
  on airepo_auth_configs (service_id);

-- Skill service configs
create table if not exists airepo_service_skill_configs (
  service_id text primary key,
  source_type text not null,
  git_url text null,
  git_ref text null,
  package_name text null,
  package_manager text null,
  entry_point text null,
  params_schema_json text null,
  local_dir text null,
  updated_at text not null default current_timestamp,
  foreign key (service_id) references airepo_services (id) on delete cascade
);

-- Normalized schemas
create table if not exists airepo_schemas (
  id text primary key,
  schema_kind text not null,
  format text not null,
  content text not null,
  content_hash text not null,
  source_type text null,
  source_ref text null,
  created_at text not null default current_timestamp
);

-- Connector export snapshots
create table if not exists airepo_connector_export_snapshots (
  id text primary key,
  tenant_id text not null,
  connector_type text not null,
  scope_type text not null,
  scope_id text not null,
  payload_format text not null,
  payload_content text not null,
  generated_by text not null,
  generated_at text not null default current_timestamp
);

-- gRPC service configs
create table if not exists airepo_service_grpc_configs (
  service_id text primary key,
  proto_file text null,
  service_name text null,
  method_name text null,
  request_schema_json text null,
  response_schema_json text null,
  endpoint text null,
  updated_at text not null default current_timestamp,
  foreign key (service_id) references airepo_services (id) on delete cascade
);
