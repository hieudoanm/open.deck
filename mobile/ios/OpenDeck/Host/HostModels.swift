import Foundation

/// `GET /ports` row — a listening TCP socket or bound UDP endpoint on the
/// desktop host (server `hostinfo.rs`).
struct PortEntry: Decodable, Identifiable, Hashable {
    var id: String { "\(protocolType):\(address):\(port):\(pid)" }

    var protocolType: String
    var address: String
    var port: Int
    var state: String
    var pid: Int
    var process: String

    enum CodingKeys: String, CodingKey {
        case protocolType = "protocol"
        case address, port, state, pid, process
    }

    var endpoint: String {
        "\(address == "*" ? "0.0.0.0" : address):\(port)"
    }

    func matches(_ query: String) -> Bool {
        let q = query.lowercased()
        return process.lowercased().contains(q)
            || address.lowercased().contains(q)
            || String(port).contains(q)
            || String(pid).contains(q)
            || protocolType.lowercased().contains(q)
    }
}

/// `GET /apps` row — a running process on the desktop host.
struct AppEntry: Decodable, Identifiable, Hashable {
    var id: Int { pid }

    var pid: Int
    var name: String
    var cpuPercent: Double
    var memBytes: UInt64

    enum CodingKeys: String, CodingKey {
        case pid, name
        case cpuPercent = "cpu_percent"
        case memBytes = "mem_bytes"
    }

    func matches(_ query: String) -> Bool {
        let q = query.lowercased()
        return name.lowercased().contains(q)
            || String(pid).contains(q)
    }
}

/// Desktop clipboard entry — `GET /clipboard` row (server `clipboard.rs`).
struct ClipboardEntry: Decodable, Identifiable, Hashable {
    var id: UInt64
    var content: String
    var isUrl: Bool
    var createdAt: UInt64
    var copiedCount: UInt32

    enum CodingKeys: String, CodingKey {
        case id, content
        case isUrl = "is_url"
        case createdAt = "created_at"
        case copiedCount = "copied_count"
    }
}

/// `GET /controls` row — host hardware control (server `controls.rs`).
struct ControlInfo: Decodable, Identifiable, Hashable {
    var id: String
    var label: String
    /// `toggle` | `cycle` | `level`
    var kind: String
    var supported: Bool
    var on: Bool?
    /// 0-100 for `level` controls.
    var value: Int?
    var detail: String?
}

struct ControlsResponse: Decodable {
    var platform: String
    var controls: [ControlInfo]
}

// MARK: - Workspaces (server `workspaces.rs`)

/// 0...1 rect relative to a screen's visible frame, top-left origin.
struct NormalizedRect: Codable, Hashable {
    var x: Double
    var y: Double
    var width: Double
    var height: Double
}

struct WorkspaceWindow: Codable, Identifiable, Hashable {
    var id: String
    var app: String
    var title: String?
    var screenId: String?
    var zone: NormalizedRect

    enum CodingKeys: String, CodingKey {
        case id, app, title, zone
        case screenId = "screen_id"
    }
}

struct Workspace: Codable, Identifiable, Hashable {
    var id: String
    var name: String
    var windows: [WorkspaceWindow]
    var createdAt: UInt64
    var updatedAt: UInt64

    enum CodingKeys: String, CodingKey {
        case id, name, windows
        case createdAt = "created_at"
        case updatedAt = "updated_at"
    }
}

struct WorkspacesResponse: Decodable {
    var supported: Bool
    /// `granted` | `needed` | `unsupported`
    var permission: String
    var workspaces: [Workspace]
}

struct WorkspaceRestoreResult: Decodable {
    var launched: [String]
    var failedLaunch: [String]
    var placed: Int
    var failed: Int

    enum CodingKeys: String, CodingKey {
        case launched, placed, failed
        case failedLaunch = "failed_launch"
    }
}

/// Thin client for the server's host-introspection HTTP endpoints.
/// Base URL is derived from the connect form's host/port; `token` is the
/// pairing token required by the destructive/sensitive routes.
struct HostAPI {
    let base: URL
    var token: String

    init?(host: String, port: String, token: String = "", secure: Bool = false) {
        var h = host.trimmingCharacters(in: .whitespaces)
        if h.isEmpty { return nil }
        // Accept bare IPs/hostnames; strip any scheme the user pasted.
        if h.contains("://") {
            guard let u = URL(string: h) else { return nil }
            h = u.host ?? ""
        }
        let p = port.trimmingCharacters(in: .whitespaces).isEmpty ? "47821" : port
        let scheme = secure ? "https" : "http"
        guard let url = URL(string: "\(scheme)://\(h):\(p)") else { return nil }
        base = url
        self.token = token.trimmingCharacters(in: .whitespaces)
    }

    func ports() async throws -> [PortEntry] {
        try await get("ports")
    }

    func apps() async throws -> [AppEntry] {
        try await get("apps")
    }

    /// `POST /ports/kill` — SIGTERM, or SIGKILL when `force`.
    func killPort(pid: Int, force: Bool = false) async throws {
        var comps = URLComponents(url: base.appendingPathComponent("ports/kill"), resolvingAgainstBaseURL: false)!
        comps.queryItems = [URLQueryItem(name: "token", value: token)]
        var req = URLRequest(url: comps.url!)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONSerialization.data(withJSONObject: ["pid": pid, "force": force])
        let (_, resp) = try await URLSession.shared.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
    }

    /// `GET /clipboard` — desktop clipboard history.
    func clipboard() async throws -> [ClipboardEntry] {
        try await get("clipboard")
    }

    /// `POST /clipboard` — write text to the desktop clipboard + record it.
    func clipboardWrite(_ content: String) async throws {
        var comps = URLComponents(url: base.appendingPathComponent("clipboard"), resolvingAgainstBaseURL: false)!
        comps.queryItems = [URLQueryItem(name: "token", value: token)]
        var req = URLRequest(url: comps.url!)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONSerialization.data(withJSONObject: ["content": content])
        let (_, resp) = try await URLSession.shared.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
    }

    /// `GET /controls` — host hardware controls (wifi/sound/bluetooth/keyboard/brightness).
    func controls() async throws -> ControlsResponse {
        try await get("controls")
    }

    /// `POST /controls` — `action` is `toggle`, `next` (cycle), or `set` (level + `value`).
    func controlAct(id: String, action: String, value: Int? = nil) async throws {
        var comps = URLComponents(url: base.appendingPathComponent("controls"), resolvingAgainstBaseURL: false)!
        comps.queryItems = [URLQueryItem(name: "token", value: token)]
        var req = URLRequest(url: comps.url!)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        var body: [String: Any] = ["id": id, "action": action]
        if let value { body["value"] = value }
        req.httpBody = try JSONSerialization.data(withJSONObject: body)
        let (_, resp) = try await URLSession.shared.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
    }

    /// `POST /open` — open `url` on the host desktop's default browser.
    func openUrl(_ url: String) async throws {
        var comps = URLComponents(url: base.appendingPathComponent("open"), resolvingAgainstBaseURL: false)!
        comps.queryItems = [URLQueryItem(name: "token", value: token)]
        var req = URLRequest(url: comps.url!)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONSerialization.data(withJSONObject: ["url": url])
        let (_, resp) = try await URLSession.shared.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
    }

    /// `GET /workspaces` — saved layouts + platform support/permission.
    func workspaces() async throws -> WorkspacesResponse {
        try await get("workspaces")
    }

    /// `POST /workspaces` — capture the current window layout.
    func captureWorkspace(name: String) async throws -> Workspace {
        var comps = URLComponents(url: base.appendingPathComponent("workspaces"), resolvingAgainstBaseURL: false)!
        comps.queryItems = [URLQueryItem(name: "token", value: token)]
        var req = URLRequest(url: comps.url!)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONSerialization.data(withJSONObject: ["name": name])
        let (data, resp) = try await URLSession.shared.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
        return try JSONDecoder().decode(Workspace.self, from: data)
    }

    /// `POST /workspaces/{id}/restore` — launch missing apps and place windows.
    func restoreWorkspace(id: String) async throws -> WorkspaceRestoreResult {
        var comps = URLComponents(
            url: base.appendingPathComponent("workspaces/\(id)/restore"),
            resolvingAgainstBaseURL: false
        )!
        comps.queryItems = [URLQueryItem(name: "token", value: token)]
        var req = URLRequest(url: comps.url!)
        req.httpMethod = "POST"
        let (data, resp) = try await URLSession.shared.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
        return try JSONDecoder().decode(WorkspaceRestoreResult.self, from: data)
    }

    /// `DELETE /workspaces/{id}`.
    func deleteWorkspace(id: String) async throws {
        var comps = URLComponents(
            url: base.appendingPathComponent("workspaces/\(id)"),
            resolvingAgainstBaseURL: false
        )!
        comps.queryItems = [URLQueryItem(name: "token", value: token)]
        var req = URLRequest(url: comps.url!)
        req.httpMethod = "DELETE"
        let (_, resp) = try await URLSession.shared.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
    }

    /// `DELETE /clipboard` — clear desktop clipboard history.
    func clipboardClear() async throws {
        var comps = URLComponents(url: base.appendingPathComponent("clipboard"), resolvingAgainstBaseURL: false)!
        comps.queryItems = [URLQueryItem(name: "token", value: token)]
        var req = URLRequest(url: comps.url!)
        req.httpMethod = "DELETE"
        let (_, resp) = try await URLSession.shared.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
    }

    private func get<T: Decodable>(_ path: String) async throws -> T {
        var comps = URLComponents(
            url: base.appendingPathComponent(path),
            resolvingAgainstBaseURL: false
        )!
        comps.queryItems = [URLQueryItem(name: "token", value: token)]
        let (data, resp) = try await URLSession.shared.data(from: comps.url!)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
        return try JSONDecoder().decode(T.self, from: data)
    }
}
