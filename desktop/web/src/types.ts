export interface HelloMsg {
  type: "hello";
  desktop_width: number;
  desktop_height: number;
  stream_width: number;
  stream_height: number;
  fps: number;
}

export interface StatsMsg {
  type?: string;
  cpu_percent: number | null;
  mem_used: number;
  mem_total: number;
  swap_used: number;
  swap_total: number;
  disk_used: number;
  disk_total: number;
  net_rx_rate: number;
  net_tx_rate: number;
  uptime_secs: number;
  battery_percent: number | null;
  battery_state: string | null;
  memory_pressure?: number | null;
  net_interfaces: { name: string }[];
  host_model?: string;
  cpu_brand?: string;
  physical_cores?: number;
  logical_cores?: number;
  load_avg_1?: number;
  load_avg_5?: number;
  load_avg_15?: number;
  mem_active?: number;
  mem_wired?: number;
  mem_compressed?: number;
  mem_cached?: number;
  mem_inactive?: number;
  mem_free?: number;
  disk_free?: number;
  disk_purgeable?: number;
}

export interface StatusMsg {
  clients: number;
  desktop_width: number;
  desktop_height: number;
  fps: number;
  stats?: StatsMsg;
}

export interface DeviceInfo {
  id: number;
  name: string;
  addr: string;
  connected_at: number;
}

export interface ActionInfo {
  name: string;
  kind: string;
  detail: string;
}

export interface PortEntry {
  protocol: string;
  address: string;
  port: number;
  state: string;
  pid: number;
  process: string;
}

export interface AppEntry {
  pid: number;
  name: string;
  cpu_percent: number;
  mem_bytes: number;
}

export interface ClipboardEntry {
  id: number;
  content: string;
  is_url: boolean;
  created_at: number;
  copied_count: number;
}

export interface NormalizedRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface WorkspaceWindow {
  id: string;
  app: string;
  title: string | null;
  screen_id: string | null;
  zone: NormalizedRect;
}

export interface Workspace {
  id: string;
  name: string;
  windows: WorkspaceWindow[];
  created_at: number;
  updated_at: number;
}

export interface WorkspacesResponse {
  supported: boolean;
  permission: "granted" | "needed" | "unsupported";
  workspaces: Workspace[];
}

export interface WorkspaceRestoreResult {
  launched: string[];
  failed_launch: string[];
  placed: number;
  failed: number;
}
