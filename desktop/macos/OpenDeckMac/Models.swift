import Foundation

/// Response of the server's `GET /status` endpoint.
struct ServerStatus: Decodable {
    let clients: Int
    let desktop_width: Int
    let desktop_height: Int
    let fps: Int
    /// Latest host stats snapshot (same fields as the WS `stats` message).
    let stats: HostStats?
}

/// Host metrics embedded in `/status` — the compact subset the status meter
/// needs; remaining fields are ignored by the decoder.
struct HostStats: Decodable {
    let cpu_percent: Double?
    let mem_used: UInt64?
    let mem_total: UInt64?
    let disk_used: UInt64?
    let disk_total: UInt64?
    let disk_free: UInt64?
    let disk_purgeable: UInt64?
}

/// One entry of `GET /devices` — a connected phone/remote.
struct DeviceInfo: Decodable, Identifiable {
    let id: Int
    let name: String
    let addr: String
    let connected_at: Int
}

/// One entry of `GET /actions` — a server-side action the desktop can trigger.
struct ActionInfo: Decodable, Identifiable {
    let name: String
    let kind: String
    let detail: String?

    var id: String { name }
}
