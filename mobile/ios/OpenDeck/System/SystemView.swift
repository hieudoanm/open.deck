import SwiftUI

/// System page — battery, memory, CPU, disk and network stats.
/// Shows phone-local stats, or desktop stats pushed by the server
/// (`{"type":"stats"}`) when a session is connected. Cards stay minimal;
/// tapping one opens a sheet with that spec's full details.
struct SystemView: View {
    @ObservedObject var model: DeckModel
    @StateObject private var vm = SystemViewModel()
    @State private var showDesktop = false
    @State private var detail: SysDetail?

    private var useDesktop: Bool {
        showDesktop && model.connected && model.desktopStats != nil
    }

    private enum SysDetail: String, Identifiable {
        case battery, memory, cpu, storage, network, system
        var id: String { rawValue }
    }

    var body: some View {
        ScrollView {
            VStack(spacing: DeckTheme.Spacing.lg) {
                if model.connected {
                    Picker("Stats source", selection: $showDesktop) {
                        Text("Phone").tag(false)
                        Text("Desktop").tag(true)
                    }
                    .pickerStyle(.segmented)
                    .onChange(of: model.connected) { connected in
                        if !connected { showDesktop = false }
                    }
                }

                if useDesktop, let s = model.desktopStats {
                    desktopCards(s)
                } else {
                    phoneCards
                }
            }
            .padding(DeckTheme.Spacing.xl)
        }
        .task { vm.start() }
        .onDisappear { vm.stop() }
        .sheet(item: $detail) { kind in
            detailSheet(kind)
        }
    }

    // MARK: - Phone stats

    @ViewBuilder
    private var phoneCards: some View {
        cardButton(.battery) { batteryCard }
        cardButton(.memory) { memoryCard }
        cardButton(.cpu) { cpuCard }
        cardButton(.storage) { diskCard }
        cardButton(.network) { networkCard }
    }

    private func cardButton<Content: View>(
        _ kind: SysDetail,
        @ViewBuilder _ content: () -> Content
    ) -> some View {
        Button { detail = kind } label: { content() }
            .buttonStyle(.plain)
    }

    private var batteryCard: some View {
        DeckCard(title: "Battery") {
            HStack(spacing: DeckTheme.Spacing.lg) {
                Image(systemName: batteryIcon)
                    .font(.system(size: 34))
                    .foregroundStyle(vm.battery.isCharging ? DeckTheme.accent : .primary)
                VStack(alignment: .leading, spacing: 2) {
                    Text(vm.battery.level >= 0 ? "\(Int((vm.battery.level * 100).rounded()))%" : "--")
                        .font(.system(.title2, design: .monospaced))
                        .monospacedDigit()
                    Text(vm.battery.statusText)
                        .font(.caption)
                        .foregroundStyle(DeckTheme.muted)
                }
                Spacer()
                if vm.battery.level >= 0 {
                    ProgressView(value: max(0, vm.battery.level))
                        .tint(batteryTint)
                }
            }
        }
    }

    private var batteryIcon: String {
        let level = vm.battery.level
        let bucket: String
        if level < 0 { bucket = "" }
        else if level < 0.25 { bucket = "0" }
        else if level < 0.5 { bucket = "25" }
        else if level < 0.75 { bucket = "50" }
        else { bucket = "100" }
        return vm.battery.isCharging ? "battery.\(bucket).bolt" : "battery.\(bucket)"
    }

    private var batteryTint: Color {
        let l = vm.battery.level
        if l < 0 { return DeckTheme.muted }
        if l < 0.2 { return .red }
        if l < 0.5 { return .orange }
        return DeckTheme.accent
    }

    @ViewBuilder
    private var memoryCard: some View {
        DeckCard(title: "Memory") {
            if let m = vm.memory, m.total > 0 {
                meter(used: m.used, total: m.total)
                Text(ByteFormatter.usedOverTotal(used: m.used, total: m.total))
                    .font(.caption.monospaced())
                    .foregroundStyle(DeckTheme.muted)
            } else {
                Text("Unavailable").foregroundStyle(DeckTheme.muted)
            }
        }
    }

    private var cpuCard: some View {
        DeckCard(title: "CPU") {
            meter(used: UInt64(vm.cpuUsage), total: 100)
            Text("\(Int(vm.cpuUsage.rounded()))%")
                .font(.caption.monospaced())
                .foregroundStyle(DeckTheme.muted)
        }
    }

    @ViewBuilder
    private var diskCard: some View {
        DeckCard(title: "Storage") {
            if let d = vm.disk, d.total > 0 {
                meter(used: d.used, total: d.total)
                Text(ByteFormatter.usedOverTotal(used: d.used, total: d.total))
                    .font(.caption.monospaced())
                    .foregroundStyle(DeckTheme.muted)
            } else {
                Text("Unavailable").foregroundStyle(DeckTheme.muted)
            }
        }
    }

    private var networkCard: some View {
        DeckCard(title: "Network") {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Down").font(.caption2).foregroundStyle(DeckTheme.muted)
                    Text(ByteFormatter.rate(vm.rxRate)).font(.callout.monospaced())
                }
                Spacer()
                VStack(alignment: .trailing, spacing: 2) {
                    Text("Up").font(.caption2).foregroundStyle(DeckTheme.muted)
                    Text(ByteFormatter.rate(vm.txRate)).font(.callout.monospaced())
                }
            }
        }
    }

    // MARK: - Desktop stats (from server)

    @ViewBuilder
    private func desktopCards(_ s: DesktopStats) -> some View {
        cardButton(.cpu) {
            DeckCard(title: "CPU") {
                meter(used: UInt64(s.cpuPercent), total: 100)
                Text("\(Int(s.cpuPercent.rounded()))%")
                    .font(.caption.monospaced())
                    .foregroundStyle(DeckTheme.muted)
            }
        }

        if let battery = s.batteryPercent {
            cardButton(.battery) {
                DeckCard(title: "Battery") {
                    HStack(spacing: DeckTheme.Spacing.lg) {
                        Image(systemName: desktopBatteryIcon(s))
                            .font(.system(size: 30))
                            .foregroundStyle(DeckTheme.accent)
                        VStack(alignment: .leading, spacing: 2) {
                            Text("\(Int(battery.rounded()))%")
                                .font(.system(.title3, design: .monospaced))
                                .monospacedDigit()
                            Text(s.batteryState ?? "unknown")
                                .font(.caption)
                                .foregroundStyle(DeckTheme.muted)
                        }
                        Spacer()
                        ProgressView(value: max(0, min(1, battery / 100)))
                            .tint(DeckTheme.accent)
                    }
                }
            }
        }

        cardButton(.memory) {
            DeckCard(title: "Memory") {
                if s.memTotal > 0 {
                    meter(used: s.memUsed, total: s.memTotal)
                    Text(ByteFormatter.usedOverTotal(used: s.memUsed, total: s.memTotal))
                        .font(.caption.monospaced())
                        .foregroundStyle(DeckTheme.muted)
                } else {
                    Text("Unavailable").foregroundStyle(DeckTheme.muted)
                }
            }
        }

        if s.swapTotal > 0 {
            cardButton(.memory) {
                DeckCard(title: "Swap") {
                    meter(used: s.swapUsed, total: s.swapTotal)
                    Text(ByteFormatter.usedOverTotal(used: s.swapUsed, total: s.swapTotal))
                        .font(.caption.monospaced())
                        .foregroundStyle(DeckTheme.muted)
                }
            }
        }

        cardButton(.storage) {
            DeckCard(title: "Storage") {
                if s.diskTotal > 0 {
                    meter(used: s.diskUsed, total: s.diskTotal)
                    Text(ByteFormatter.usedOverTotal(used: s.diskUsed, total: s.diskTotal))
                        .font(.caption.monospaced())
                        .foregroundStyle(DeckTheme.muted)
                } else {
                    Text("Unavailable").foregroundStyle(DeckTheme.muted)
                }
            }
        }

        cardButton(.network) {
            DeckCard(title: "Network") {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Down").font(.caption2).foregroundStyle(DeckTheme.muted)
                        Text(ByteFormatter.rate(Double(s.netRxRate))).font(.callout.monospaced())
                    }
                    Spacer()
                    VStack(alignment: .trailing, spacing: 2) {
                        Text("Up").font(.caption2).foregroundStyle(DeckTheme.muted)
                        Text(ByteFormatter.rate(Double(s.netTxRate))).font(.callout.monospaced())
                    }
                }
            }
        }

        cardButton(.system) {
            DeckCard(title: "System") {
                Text("Uptime \(uptimeText(s.uptimeSecs))")
                    .font(.callout.monospaced())
                Text(s.hostModel ?? "host")
                    .font(.caption)
                    .foregroundStyle(DeckTheme.muted)
                    .lineLimit(1)
            }
        }
    }

    // MARK: - Detail sheets

    @ViewBuilder
    private func detailSheet(_ kind: SysDetail) -> some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: DeckTheme.Spacing.md) {
                    if useDesktop, let s = model.desktopStats {
                        desktopDetail(kind, s)
                    } else {
                        phoneDetail(kind)
                    }
                }
                .padding(DeckTheme.Spacing.xl)
            }
            .navigationTitle(detailTitle(kind))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { detail = nil }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }

    private func detailTitle(_ kind: SysDetail) -> String {
        switch kind {
        case .battery: return "Battery"
        case .memory: return "Memory"
        case .cpu: return "CPU"
        case .storage: return "Storage"
        case .network: return "Network"
        case .system: return "System"
        }
    }

    @ViewBuilder
    private func phoneDetail(_ kind: SysDetail) -> some View {
        switch kind {
        case .battery:
            detailRow("Level", vm.battery.level >= 0 ? "\(Int((vm.battery.level * 100).rounded()))%" : "unknown")
            detailRow("Status", vm.battery.statusText)
            detailRow("Charging", vm.battery.isCharging ? "yes" : "no")
        case .memory:
            if let m = vm.memory, m.total > 0 {
                detailRow("Used / total", ByteFormatter.usedOverTotal(used: m.used, total: m.total))
                detailRow("Active", ByteFormatter.humanReadable(m.active))
                detailRow("Wired", ByteFormatter.humanReadable(m.wired))
                detailRow("Compressed", ByteFormatter.humanReadable(m.compressed))
                detailRow("Inactive", ByteFormatter.humanReadable(m.inactive))
                detailRow("Free", ByteFormatter.humanReadable(m.free))
            } else {
                Text("Unavailable").foregroundStyle(DeckTheme.muted)
            }
        case .cpu:
            detailRow("Usage", "\(Int(vm.cpuUsage.rounded()))%")
        case .storage:
            if let d = vm.disk, d.total > 0 {
                detailRow("Used / total", ByteFormatter.usedOverTotal(used: d.used, total: d.total))
                detailRow("Free", ByteFormatter.humanReadable(d.total - d.used))
            } else {
                Text("Unavailable").foregroundStyle(DeckTheme.muted)
            }
        case .network:
            detailRow("Download", ByteFormatter.rate(vm.rxRate))
            detailRow("Upload", ByteFormatter.rate(vm.txRate))
        case .system:
            EmptyView()
        }
    }

    @ViewBuilder
    private func desktopDetail(_ kind: SysDetail, _ s: DesktopStats) -> some View {
        switch kind {
        case .battery:
            if let pct = s.batteryPercent {
                detailRow("Level", "\(Int(pct.rounded()))%")
            }
            detailRow("State", s.batteryState ?? "unknown")
        case .memory:
            detailRow("Used / total", ByteFormatter.usedOverTotal(used: s.memUsed, total: s.memTotal))
            if let pressure = s.memoryPressure {
                detailRow("Pressure", "\(Int(pressure.rounded()))%")
            }
            if let active = s.memActive {
                detailRow("Active", ByteFormatter.humanReadable(active))
                detailRow("Wired", ByteFormatter.humanReadable(s.memWired ?? 0))
                detailRow("Compressed", ByteFormatter.humanReadable(s.memCompressed ?? 0))
                detailRow("Inactive", ByteFormatter.humanReadable(s.memInactive ?? 0))
                detailRow("Cached", ByteFormatter.humanReadable(s.memCached ?? 0))
                detailRow("Free", ByteFormatter.humanReadable(s.memFree ?? 0))
            }
            if s.swapTotal > 0 {
                detailRow("Swap", ByteFormatter.usedOverTotal(used: s.swapUsed, total: s.swapTotal))
            }
        case .cpu:
            detailRow("Usage", "\(Int(s.cpuPercent.rounded()))%")
            if let l1 = s.loadAvg1 {
                detailRow(
                    "Load avg",
                    String(format: "%.2f / %.2f / %.2f", l1, s.loadAvg5 ?? 0, s.loadAvg15 ?? 0)
                )
            }
            if let brand = s.cpuBrand, !brand.isEmpty {
                detailRow("CPU", brand)
            }
            if let cores = s.physicalCores {
                detailRow("Cores", "\(cores) physical · \(s.logicalCores ?? 0) logical")
            }
        case .storage:
            detailRow("Used / total", ByteFormatter.usedOverTotal(used: s.diskUsed, total: s.diskTotal))
            if let free = s.diskFree {
                detailRow("Free", ByteFormatter.humanReadable(free))
            }
            if let purgeable = s.diskPurgeable, purgeable > 0 {
                detailRow("Purgeable", ByteFormatter.humanReadable(purgeable))
            }
        case .network:
            detailRow("Download", ByteFormatter.rate(Double(s.netRxRate)))
            detailRow("Upload", ByteFormatter.rate(Double(s.netTxRate)))
            let active = s.netInterfaces.filter {
                $0.rxRate > 0 || $0.txRate > 0 || $0.name != "lo0"
            }
            ForEach(active, id: \.name) { iface in
                detailRow(
                    iface.name,
                    "↓\(ByteFormatter.rate(Double(iface.rxRate))) ↑\(ByteFormatter.rate(Double(iface.txRate)))"
                )
            }
        case .system:
            detailRow("Uptime", uptimeText(s.uptimeSecs))
            if let model = s.hostModel, !model.isEmpty {
                detailRow("Model", model)
            }
            if let brand = s.cpuBrand, !brand.isEmpty {
                detailRow("CPU", brand)
            }
            if let cores = s.physicalCores {
                detailRow("Cores", "\(cores) physical · \(s.logicalCores ?? 0) logical")
            }
            if let pct = s.batteryPercent {
                detailRow("Battery", "\(Int(pct.rounded()))%")
            }
        }
    }

    private func detailRow(_ label: String, _ value: String) -> some View {
        HStack {
            Text(label).foregroundStyle(DeckTheme.muted)
            Spacer()
            Text(value).monospacedDigit()
        }
        .font(.callout)
    }

    private func desktopBatteryIcon(_ s: DesktopStats) -> String {
        guard let pct = s.batteryPercent else { return "battery.0" }
        let bucket: String
        switch pct {
        case ..<25: bucket = "0"
        case ..<50: bucket = "25"
        case ..<75: bucket = "50"
        default: bucket = "100"
        }
        return s.batteryState == "charging" ? "battery.\(bucket).bolt" : "battery.\(bucket)"
    }

    private func uptimeText(_ secs: UInt64) -> String {
        let d = secs / 86400
        let h = (secs % 86400) / 3600
        let m = (secs % 3600) / 60
        if d > 0 { return "\(d)d \(h)h" }
        if h > 0 { return "\(h)h \(m)m" }
        return "\(m)m"
    }

    private func meter(used: UInt64, total: UInt64) -> some View {
        let ratio = total > 0 ? Double(used) / Double(total) : 0
        return ProgressView(value: ratio)
            .tint(ratio > 0.9 ? Color.red : ratio > 0.7 ? Color.orange : DeckTheme.accent)
    }
}
