import SwiftUI

/// Host hardware controls — `GET/POST /controls` (server `controls.rs`).
/// Web `ControlView` parity: toggle/cycle tiles plus level sliders.
struct ControlsView: View {
    @ObservedObject var model: DeckModel
    @State private var data: ControlsResponse?
    @State private var error: String?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: DeckTheme.Spacing.md) {
                HStack {
                    Text("CONTROL")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(DeckTheme.muted)
                        .tracking(1.5)
                    Spacer()
                    Text(data?.platform ?? "…")
                        .font(.caption)
                        .foregroundStyle(DeckTheme.faint)
                }
                if let error {
                    Text(error)
                        .font(.caption)
                        .foregroundStyle(.red)
                }
                if let controls = data?.controls, !controls.isEmpty {
                    LazyVGrid(
                        columns: [GridItem(.flexible()), GridItem(.flexible())],
                        spacing: DeckTheme.Spacing.md
                    ) {
                        ForEach(controls) { control in
                            ControlTile(control: control) { action, value in
                                act(control, action: action, value: value)
                            }
                        }
                    }
                } else if error == nil {
                    Text("Loading…")
                        .font(.caption)
                        .foregroundStyle(DeckTheme.faint)
                }
            }
            .padding(DeckTheme.Spacing.lg)
        }
        .task { await poll() }
    }

    private func poll() async {
        while !Task.isCancelled {
            if model.connected,
               let api = HostAPI(host: model.host, port: model.port, token: model.token, secure: model.secure) {
                do {
                    data = try await api.controls()
                    error = nil
                } catch {
                    self.error = "unreachable"
                }
            }
            try? await Task.sleep(for: .seconds(5))
        }
    }

    private func act(_ control: ControlInfo, action: String, value: Int? = nil) {
        guard let api = HostAPI(host: model.host, port: model.port, token: model.token, secure: model.secure) else { return }
        Task {
            try? await api.controlAct(id: control.id, action: action, value: value)
        }
    }
}

private func stateText(_ c: ControlInfo) -> String {
    if !c.supported { return c.detail ?? "unsupported" }
    switch c.kind {
    case "toggle":
        let base = c.on == true ? "On" : "Off"
        return c.detail.map { "\(base) · \($0)" } ?? base
    case "cycle":
        return c.detail ?? "—"
    default:
        return "\(c.value ?? 0)%"
    }
}

private struct ControlTile: View {
    let control: ControlInfo
    let onAct: (String, Int?) -> Void
    @State private var level: Double?

    private var shown: Double {
        level ?? Double(control.value ?? 0)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: DeckTheme.Spacing.xs) {
            Text(control.label)
                .font(.callout.weight(.semibold))
                .foregroundStyle(.white)
            if control.kind == "level" {
                Slider(
                    value: Binding(
                        get: { level ?? Double(control.value ?? 0) },
                        set: { level = $0 }
                    ),
                    in: 0...100,
                    step: 5,
                    onEditingChanged: { editing in
                        if !editing, let level {
                            onAct("set", Int(level.rounded()))
                            self.level = nil
                        }
                    }
                )
                .disabled(!control.supported)
                Text(control.supported
                     ? "\(Int(shown))%\(control.on == false ? " · muted" : "")"
                     : (control.detail ?? "unsupported"))
                    .font(.caption)
                    .foregroundStyle(control.supported ? DeckTheme.muted : DeckTheme.faint)
            } else {
                Button {
                    onAct(control.kind == "cycle" ? "next" : "toggle", nil)
                } label: {
                    VStack(alignment: .leading, spacing: DeckTheme.Spacing.xs) {
                        Text(stateText(control))
                            .font(.caption)
                            .foregroundStyle(
                                control.supported && control.on != false
                                    ? DeckTheme.accent
                                    : DeckTheme.muted
                            )
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(!control.supported)
            }
        }
        .padding(DeckTheme.Spacing.md)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(DeckTheme.surface, in: RoundedRectangle(cornerRadius: 12))
    }
}
