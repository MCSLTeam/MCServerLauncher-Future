export interface InstanceSummary {
  id: string;
  name: string;
  desired_state: "stopped" | "running" | string;
  observed_state:
    | "stopped"
    | "starting"
    | "running"
    | "stopping"
    | "crashed"
    | "orphaned_log_only"
    | string;
  health_state: "unknown" | "starting" | "healthy" | "degraded" | "unhealthy" | string;
  runtime_id: string | null;
  version: number;
  created_at_ms: number;
  updated_at_ms: number;
}

export interface ProcessSnapshot {
  instance_id: string;
  pid: number | null;
  observed_state: string;
  console_attachable: boolean;
  log_only_after_restart: boolean;
  exit_code: number | null;
}

export interface RuntimeRecord {
  id: string;
  kind: "java" | "dotnet" | "node" | "python";
  version: string;
  executable_path: string;
  is_default: boolean;
}

export interface DirEntry {
  name: string;
  is_dir: boolean;
  size: number;
}

export interface AuditEntry {
  id: string;
  timestamp_ms: number;
  principal: string;
  action: string;
  target: string | null;
  details: unknown;
}

export interface WebhookRecord {
  id: string;
  url: string;
  events: string[];
  enabled: boolean;
}

export interface OperationRecord {
  id: string;
  kind: string;
  status: string;
  stage: string;
  version: number;
}

export interface DaemonNodeEntry {
  id: string;
  name: string;
  endpointUrl: string;
  token: string;
  tofuFingerprint?: string;
}

export interface MonitoringSnapshot {
  timestamp: number;
  uptime_ms: number;
  os: string;
  arch: string;
  instance_count: number;
}
