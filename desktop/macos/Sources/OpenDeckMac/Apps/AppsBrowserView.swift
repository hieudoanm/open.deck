import AppKit
import SwiftUI

/// Lists every GUI app installed on the machine, grouped by functional
/// category, with per-app uninstall (Homebrew casks via brew, the rest via
/// Move to Trash).
struct AppsBrowserView: View {
    @ObservedObject var viewModel: AppsViewModel

    @State private var searchText = ""
    @State private var candidate: InstalledApp?
    @State private var showingConfirmation = false
    @State private var layout: Layout = .grid

    enum Layout: String, CaseIterable, Identifiable {
        case list
        case grid

        var id: String {
            rawValue
        }

        var title: String {
            switch self {
            case .list: return "List"
            case .grid: return "Grid"
            }
        }

        var systemImage: String {
            switch self {
            case .list: return "list.bullet"
            case .grid: return "square.grid.2x2"
            }
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(.secondary)
                TextField("Search apps", text: $searchText)
                    .textFieldStyle(.plain)
                Spacer()
                Picker("Layout", selection: $layout) {
                    ForEach(Layout.allCases) { layout in
                        Label(layout.title, systemImage: layout.systemImage)
                            .tag(layout)
                    }
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .frame(width: 140)
                .accessibilityLabel("Change layout")
            }
            .padding(12)

            Divider()

            if viewModel.installedApps.isEmpty {
                emptyView
            } else {
                switch layout {
                case .list: contentList
                case .grid: contentGrid
                }
            }
        }
        .confirmationDialog(
            candidate?.managerToken != nil
                ? "Uninstall \(candidate?.name ?? "")?"
                : "Move \(candidate?.name ?? "") to Trash?",
            isPresented: $showingConfirmation,
            presenting: candidate
        ) { app in
            Button(candidate?.managerToken != nil ? "Uninstall" : "Move to Trash", role: .destructive) {
                runUninstall(app)
            }
            Button("Cancel", role: .cancel) {}
        } message: { app in
            Text(message(app))
        }
    }

    private var contentList: some View {
        List {
            ForEach(groupedApps, id: \.category) { group in
                Section(group.category.rawValue) {
                    ForEach(group.apps) { app in
                        row(app)
                    }
                }
            }
        }
    }

    private var contentGrid: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                ForEach(groupedApps, id: \.category) { group in
                    VStack(alignment: .leading, spacing: 8) {
                        Text(group.category.rawValue)
                            .font(.headline)
                            .padding(.horizontal, 16)

                        LazyVGrid(
                            columns: [GridItem(.adaptive(minimum: 100), spacing: 12)],
                            spacing: 12
                        ) {
                            ForEach(group.apps) { app in
                                tile(app)
                            }
                        }
                        .padding(.horizontal, 16)
                    }
                }
            }
            .padding(.vertical, 12)
        }
    }

    private func tile(_ app: InstalledApp) -> some View {
        Button {
            candidate = app
            showingConfirmation = true
        } label: {
            VStack(spacing: 8) {
                Image(nsImage: NSWorkspace.shared.icon(forFile: app.path))
                    .resizable()
                    .frame(width: 56, height: 56)
                    .accessibilityHidden(true)

                VStack(spacing: 2) {
                    Text(app.name)
                        .font(.caption.weight(.semibold))
                        .lineLimit(1)
                        .truncationMode(.tail)
                        .multilineTextAlignment(.center)

                    if let token = app.managerToken {
                        Text(verbatim: token)
                            .font(.caption2)
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                    }
                }
            }
            .frame(maxWidth: .infinity)
            .padding(12)
            .background(
                RoundedRectangle(cornerRadius: 10)
                    .fill(Color(nsColor: .controlBackgroundColor))
            )
            .contentShape(RoundedRectangle(cornerRadius: 10))
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(app.name). Select to uninstall.")
        .contextMenu {
            Button(candidateActionTitle(app), role: .destructive) {
                candidate = app
                showingConfirmation = true
            }
        }
    }

    private var groupedApps: [(category: InstalledApp.Category, apps: [InstalledApp])] {
        InstalledApp.Category.allCases.compactMap { category in
            let apps = filteredApps
                .filter { $0.category == category }
                .sorted { $0.name.localizedCompare($1.name) == .orderedAscending }
            return apps.isEmpty ? nil : (category, apps)
        }
    }

    private var filteredApps: [InstalledApp] {
        let query = searchText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !query.isEmpty else { return viewModel.installedApps }
        return viewModel.installedApps.filter { app in
            app.name.lowercased().contains(query)
                || app.bundleIdentifier?.lowercased().contains(query) == true
        }
    }

    private func row(_ app: InstalledApp) -> some View {
        Button {
            candidate = app
            showingConfirmation = true
        } label: {
            HStack(spacing: 12) {
                Image(nsImage: NSWorkspace.shared.icon(forFile: app.path))
                    .resizable()
                    .frame(width: 28, height: 28)
                    .accessibilityHidden(true)

                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 6) {
                        Text(app.name)
                            .font(.headline)
                        if let token = app.managerToken {
                            Text(verbatim: "Homebrew cask · \(token)")
                                .font(.caption2)
                                .foregroundStyle(.secondary)
                        }
                    }
                    Text(subtitle(app))
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }

                Spacer()

                if let version = app.version {
                    Text(version)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }
            .padding(.vertical, 2)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(app.name). Select to uninstall.")
        .contextMenu {
            Button(candidateActionTitle(app), role: .destructive) {
                candidate = app
                showingConfirmation = true
            }
        }
    }

    private var emptyView: some View {
        VStack(spacing: 12) {
            Image(systemName: "macwindow")
                .font(.system(size: 40))
                .foregroundStyle(.secondary)
            Text("No apps found")
                .font(.headline)
            Text("Installed apps under /Applications and ~/Applications will appear here.")
                .foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func subtitle(_ app: InstalledApp) -> String {
        let path = URL(fileURLWithPath: app.path)
            .deletingLastPathComponent()
            .path
        if let identifier = app.bundleIdentifier {
            return "\(path) · \(identifier)"
        }
        return path
    }

    private func candidateActionTitle(_ app: InstalledApp) -> String {
        app.managerToken != nil ? "Uninstall \(app.name)…" : "Move \(app.name) to Trash…"
    }

    private func message(_ app: InstalledApp) -> String {
        if let token = app.managerToken {
            return "This will remove the Homebrew cask \"\(token)\"."
        }
        return "The app at \(app.path) will be moved to the Trash."
    }

    private func runUninstall(_ app: InstalledApp) {
        Task {
            if app.managerToken != nil {
                await viewModel.uninstallManagedApp(app)
            } else {
                await viewModel.trashApp(app)
            }
        }
    }
}
