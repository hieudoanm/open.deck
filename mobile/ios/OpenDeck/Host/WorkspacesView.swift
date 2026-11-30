import SwiftUI

/// Saved window layouts on the desktop host — `GET/POST/DELETE /workspaces`
/// plus `POST /workspaces/{id}/restore` (omni Workspaces parity).
struct WorkspacesView: View {
    @ObservedObject var model: DeckModel
    @State private var data: WorkspacesResponse?
    @State private var error: String?
    @State private var notice: String?
    @State private var busyId: String?
    @State private var deleteTarget: Workspace?

    var body: some View {
        VStack(spacing: 0) {
            header
            Divider().overlay(DeckTheme.stroke)
            if let error {
                EmptyState("Workspaces unavailable", error)
            } else if data?.supported == false {
                EmptyState(
                    "Unsupported",
                    "Window management is not available on this host"
                )
            } else if let data, data.workspaces.isEmpty {
                EmptyState("No layouts", "Save the current window arrangement")
            } else {
                List(data?.workspaces ?? []) { ws in
                    WorkspaceRow(workspace: ws) {
                        restore(ws)
                    } onDelete: {
                        deleteTarget = ws
                    }
                    .listRowBackground(DeckTheme.surface)
                }
                .listStyle(.plain)
                .scrollContentBackground(.hidden)
            }
        }
        .task { await load() }
        .confirmationDialog(
            "Delete \"\(deleteTarget?.name ?? "")\"?",
            isPresented: Binding(
                get: { deleteTarget != nil },
                set: { if !$0 { deleteTarget = nil } }
            ),
            titleVisibility: .visible
        ) {
            Button("Delete", role: .destructive) { remove() }
            Button("Cancel", role: .cancel) {}
        }
        .alert("Restore", isPresented: Binding(
            get: { notice != nil },
            set: { if !$0 { notice = nil } }
        )) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(notice ?? "")
        }
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: DeckTheme.Spacing.sm) {
            HStack {
                Text("WORKSPACES")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(DeckTheme.muted)
                    .tracking(1.5)
                Spacer()
                if data?.permission == "needed" {
                    Text("needs Accessibility")
                        .font(.caption2)
                        .foregroundStyle(.orange)
                }
                Text("\(data?.workspaces.count ?? 0) saved")
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(DeckTheme.faint)
            }
            HStack {
                Button {
                    save()
                } label: {
                    Label("Save current", systemImage: "plus")
                        .font(.callout.weight(.medium))
                }
                .buttonStyle(.borderedProminent)
                .disabled(busyId != nil || data?.supported == false)
                Spacer()
                Button {
                    Task { await load() }
                } label: {
                    Image(systemName: "arrow.clockwise")
                }
                .disabled(busyId != nil)
            }
        }
        .padding(DeckTheme.Spacing.lg)
    }

    private func api() -> HostAPI? {
        HostAPI(host: model.host, port: model.port, token: model.token, secure: model.secure)
    }

    private func load() async {
        guard model.connected, let api = api() else { return }
        do {
            data = try await api.workspaces()
            error = nil
        } catch {
            self.error = "Unable to load workspaces"
        }
    }

    private func save() {
        let suggestion = "Workspace \((data?.workspaces.count ?? 0) + 1)"
        let alert = UIAlertController(
            title: "Save workspace",
            message: "Captures the current window arrangement on the desktop.",
            preferredStyle: .alert
        )
        alert.addTextField { $0.text = suggestion }
        alert.addAction(UIAlertAction(title: "Cancel", style: .cancel))
        alert.addAction(UIAlertAction(title: "Save", style: .default) { _ in
            let name = alert.textFields?.first?.text?.trimmingCharacters(in: .whitespaces) ?? ""
            Task { await capture(name: name.isEmpty ? suggestion : name) }
        })
        let scene = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .first
        var top = scene?.windows.first(where: \.isKeyWindow)?.rootViewController
        while let presented = top?.presentedViewController {
            top = presented
        }
        top?.present(alert, animated: true)
    }

    private func capture(name: String) async {
        guard let api = api() else { return }
        busyId = "save"
        defer { busyId = nil }
        do {
            _ = try await api.captureWorkspace(name: name)
            await load()
        } catch {
            self.error = error.localizedDescription
        }
    }

    private func restore(_ ws: Workspace) {
        guard let api = api() else { return }
        busyId = ws.id
        notice = nil
        Task {
            defer { busyId = nil }
            do {
                let r = try await api.restoreWorkspace(id: ws.id)
                var msg = "Placed \(r.placed)/\(r.placed + r.failed) windows"
                if !r.launched.isEmpty {
                    msg += " · launched \(r.launched.count)"
                }
                if !r.failedLaunch.isEmpty {
                    msg += " · failed: \(r.failedLaunch.joined(separator: ", "))"
                }
                notice = msg
            } catch {
                self.error = error.localizedDescription
            }
        }
    }

    private func remove() {
        guard let target = deleteTarget, let api = api() else { return }
        deleteTarget = nil
        busyId = target.id
        Task {
            defer { busyId = nil }
            do {
                try await api.deleteWorkspace(id: target.id)
                await load()
            } catch {
                self.error = error.localizedDescription
            }
        }
    }
}

private struct EmptyState: View {
    let title: String
    let subtitle: String

    init(_ title: String, _ subtitle: String) {
        self.title = title
        self.subtitle = subtitle
    }

    var body: some View {
        VStack(spacing: DeckTheme.Spacing.sm) {
            Text(title).foregroundStyle(DeckTheme.muted)
            Text(subtitle).font(.caption).foregroundStyle(DeckTheme.faint)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 48)
    }
}

private struct WorkspaceRow: View {
    let workspace: Workspace
    var onRestore: () -> Void
    var onDelete: () -> Void

    var body: some View {
        HStack(spacing: DeckTheme.Spacing.md) {
            Image(systemName: "square.grid.2x2")
                .foregroundStyle(DeckTheme.accent)
                .frame(width: 28)
            VStack(alignment: .leading, spacing: 2) {
                Text(workspace.name)
                    .font(.callout.weight(.medium))
                    .lineLimit(1)
                Text("\(workspace.windows.count) windows")
                    .font(.caption.monospaced())
                    .foregroundStyle(DeckTheme.muted)
            }
            Spacer()
            Button(action: onRestore) {
                Image(systemName: "arrow.counterclockwise")
                    .foregroundStyle(DeckTheme.accent)
            }
            .accessibilityLabel("Restore \(workspace.name)")
        }
        .padding(.vertical, DeckTheme.Spacing.xs)
        .swipeActions(edge: .trailing) {
            Button("Delete", role: .destructive) { onDelete() }
        }
    }
}
