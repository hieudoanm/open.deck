import SwiftUI

struct ContentView: View {
    @EnvironmentObject private var manager: ServerManager
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        VStack(spacing: 0) {
            header
            Divider()
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    statusSection
                    permissionsSection
                    pairingSection
                    devicesSection
                    actionsSection
                    applicationsSection
                    settingsSection
                    logSection
                }
                .padding(20)
            }
            Divider()
            controlsBar
        }
        .frame(minWidth: 520, minHeight: 640)
    }

    // MARK: - Header

    private var header: some View {
        HStack {
            Image(systemName: "gamecontroller.fill")
                .font(.title2)
                .foregroundStyle(.tint)
            VStack(alignment: .leading, spacing: 2) {
                Text("OpenDeck")
                    .font(.title2.bold())
                Text("Turn this Mac into a Steam Deck companion for your phone")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            stateBadge
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 14)
    }

    private var stateBadge: some View {
        HStack(spacing: 6) {
            Circle()
                .fill(manager.isRunning ? Color.green : Color.secondary.opacity(0.4))
                .frame(width: 8, height: 8)
            Text(manager.isRunning ? "Running" : "Stopped")
                .font(.callout.weight(.medium))
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
        .background(.quaternary, in: Capsule())
    }

    // MARK: - Status

    private var statusSection: some View {
        GroupBox("Status") {
            Grid(alignment: .leading, horizontalSpacing: 24, verticalSpacing: 8) {
                GridRow {
                    Text("Server binary").foregroundStyle(.secondary)
                    Text(manager.serverPath ?? "not found")
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .textSelection(.enabled)
                    if manager.serverPath == nil {
                        Button("Rescan") { manager.rediscoverServer() }
                    }
                }
                GridRow {
                    Text("Connected devices").foregroundStyle(.secondary)
                    Text("\(manager.clients)")
                }
                if let stats = manager.hostStats {
                    GridRow {
                        Text("Host").foregroundStyle(.secondary)
                        HStack(spacing: 18) {
                            hostMeter("CPU", pct: stats.cpu_percent)
                            if let memTotal = stats.mem_total, memTotal > 0 {
                                hostMeter(
                                    "Memory",
                                    pct: Double(stats.mem_used ?? 0) / Double(memTotal) * 100,
                                    detail: "\(Self.gb(stats.mem_used ?? 0)) / \(Self.gb(memTotal)) GB"
                                )
                            }
                            if let diskTotal = stats.disk_total, diskTotal > 0 {
                                hostMeter(
                                    "Disk",
                                    pct: Double(stats.disk_used ?? 0) / Double(diskTotal) * 100,
                                    detail: Self.gb(stats.disk_used ?? 0) + " GB"
                                )
                            }
                        }
                    }
                }
                if let monitor = manager.monitorInfo {
                    GridRow {
                        Text("Monitor").foregroundStyle(.secondary)
                        Text(monitor)
                    }
                }
            }
            .font(.callout)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    // MARK: - Permissions

    /// Compact always-visible host meter: label + thin bar + optional detail.
    private func hostMeter(_ label: String, pct: Double?, detail: String? = nil) -> some View {
        let ratio = min(1, max(0, (pct ?? 0) / 100))
        return VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 4) {
                Text(label).font(.caption2).foregroundStyle(.secondary)
                Text(detail ?? (pct.map { "\(Int($0.rounded()))%" } ?? "–"))
                    .font(.caption2.monospacedDigit())
            }
            ProgressView(value: ratio)
                .tint(ratio > 0.9 ? .red : ratio > 0.7 ? .orange : .accentColor)
                .frame(width: 72)
        }
    }

    private static func gb(_ bytes: UInt64) -> String {
        String(format: "%.1f", Double(bytes) / 1_073_741_824)
    }

    private var permissionsSection: some View {
        GroupBox("Permissions") {
            VStack(alignment: .leading, spacing: 8) {
                permissionRow(
                    granted: manager.screenRecordingGranted,
                    title: "Screen Recording",
                    hint: "Required to capture your display."
                )
                permissionRow(
                    granted: manager.accessibilityGranted,
                    title: "Accessibility",
                    hint: "Required to inject mouse and keyboard input."
                )
            }
            .font(.callout)
            .frame(maxWidth: .infinity, alignment: .leading)
            .onAppear { manager.refreshPermissions() }
        }
    }

    private func permissionRow(granted: Bool, title: String, hint: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: granted ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                .foregroundStyle(granted ? .green : .orange)
            VStack(alignment: .leading, spacing: 1) {
                Text(title).fontWeight(.medium)
                Text(hint).font(.caption).foregroundStyle(.secondary)
            }
            Spacer()
            if !granted {
                Button("Open Settings") {
                    PermissionHelper.openSystemSettings()
                }
                .controlSize(.small)
            }
        }
    }

    // MARK: - Devices

    private var devicesSection: some View {
        GroupBox("Devices") {
            if manager.devices.isEmpty {
                Text(manager.isRunning ? "No devices connected." : "Start the server to see devices.")
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                VStack(spacing: 6) {
                    ForEach(manager.devices) { device in
                        HStack {
                            VStack(alignment: .leading, spacing: 1) {
                                Text(device.name).fontWeight(.medium)
                                Text(device.addr)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer()
                            Button("Disconnect") { manager.disconnectDevice(id: device.id) }
                                .controlSize(.small)
                        }
                    }
                }
                .font(.callout)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    // MARK: - Actions

    private var actionsSection: some View {
        GroupBox("Actions") {
            if manager.actions.isEmpty {
                Text(manager.isRunning ? "No actions available." : "Start the server to see actions.")
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 140))], spacing: 8) {
                    ForEach(manager.actions) { action in
                        Button(action.name) { manager.runAction(name: action.name) }
                            .controlSize(.small)
                            .help(action.detail ?? action.kind)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    // MARK: - Applications

    private var applicationsSection: some View {
        GroupBox("Applications") {
            HStack {
                Text("Browse installed apps and manage Homebrew packages.")
                    .foregroundStyle(.secondary)
                Spacer()
                Button("Open Applications Manager") {
                    openWindow(id: "apps")
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    // MARK: - Pairing

    @ViewBuilder
    private var pairingSection: some View {
        GroupBox("Pairing") {
            if let token = manager.token, let payload = manager.connectURLString {
                HStack(alignment: .top, spacing: 20) {
                    QRCodeView(payload: payload)
                        .padding(8)
                        .background(.white, in: RoundedRectangle(cornerRadius: 8))

                    VStack(alignment: .leading, spacing: 10) {
                        LabeledContent("Token") {
                            Text(token)
                                .font(.system(.title3, design: .monospaced).bold())
                                .textSelection(.enabled)
                        }
                        LabeledContent("Address") {
                            Text(manager.wsURLString ?? "")
                                .font(.callout.monospaced())
                                .foregroundStyle(.secondary)
                                .textSelection(.enabled)
                        }
                        Text("On your phone, enter this Mac's LAN IP (\(manager.lanIP ?? "—")), port \(manager.port), and the token — or scan the QR code.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
            } else {
                Text("Start the server to generate a pairing token.")
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    // MARK: - Settings

    private var settingsSection: some View {
        GroupBox("Server settings") {
            Form {
                LabeledContent("Port") {
                    TextField("", value: $manager.port, format: .number)
                        .frame(width: 80)
                        .multilineTextAlignment(.trailing)
                        .disabled(manager.isRunning)
                }
                LabeledContent("Frame rate") {
                    Stepper("\(manager.fps) fps", value: $manager.fps, in: 1...60)
                        .disabled(manager.isRunning)
                }
                LabeledContent("JPEG quality") {
                    Slider(value: Binding(
                        get: { Double(manager.quality) },
                        set: { manager.quality = Int($0) }
                    ), in: 1...100, step: 1) {
                        Text("\(manager.quality)%")
                    }
                    .disabled(manager.isRunning)
                }
                LabeledContent("Max width") {
                    TextField("", value: $manager.maxWidth, format: .number)
                        .frame(width: 80)
                        .multilineTextAlignment(.trailing)
                        .disabled(manager.isRunning)
                }
                LabeledContent("Token (optional)") {
                    TextField("auto-generate", text: $manager.customToken)
                        .frame(width: 160)
                        .disabled(manager.isRunning)
                }
            }
            .formStyle(.grouped)
        }
    }

    // MARK: - Log

    private var logSection: some View {
        GroupBox("Log") {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 2) {
                    ForEach(Array(manager.logLines.enumerated()), id: \.offset) { _, line in
                        Text(line)
                            .font(.system(.caption, design: .monospaced))
                            .foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .padding(8)
            }
            .frame(height: 120)
        }
    }

    // MARK: - Controls

    private var controlsBar: some View {
        HStack {
            if case .failed(let message) = manager.state {
                Text(message)
                    .font(.callout)
                    .foregroundStyle(.red)
                    .lineLimit(1)
                    .truncationMode(.middle)
            } else {
                Text("Changes to settings apply after restarting the server.")
                    .font(.caption)
                    .foregroundStyle(.tertiary)
            }
            Spacer()
            Button(manager.isRunning ? "Stop" : "Start") {
                manager.isRunning ? manager.stop() : manager.start()
            }
            .buttonStyle(.borderedProminent)
            .tint(manager.isRunning ? .red : .accentColor)
            .disabled(manager.serverPath == nil && !manager.isRunning)
            .keyboardShortcut(.return, modifiers: .command)
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 12)
    }
}
