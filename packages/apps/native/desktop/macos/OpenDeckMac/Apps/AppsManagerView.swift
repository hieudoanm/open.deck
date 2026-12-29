import SwiftUI

/// The Applications Manager window: installed GUI apps plus Homebrew
/// discover/install/updates/services, behind a section picker.
struct AppsManagerView: View {
    @StateObject private var viewModel = AppsViewModel()
    @State private var section: AppsViewModel.Section = .apps

    var body: some View {
        VStack(spacing: 0) {
            Picker("Section", selection: $section) {
                ForEach(AppsViewModel.Section.allCases) { section in
                    Label(section.title, systemImage: section.systemImage)
                        .tag(section)
                }
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .padding(.horizontal, 16)
            .padding(.vertical, 10)

            Divider()

            content
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
        .frame(minWidth: 640, minHeight: 520)
        .task {
            await viewModel.startIfNeeded()
        }
        .alert("Package Manager", isPresented: errorPresented) {
            Button("OK", role: .cancel) {
                viewModel.errorMessage = nil
            }
        } message: {
            Text(viewModel.errorMessage ?? "")
        }
    }

    @ViewBuilder
    private var content: some View {
        if viewModel.managerMissing {
            ManagerMissingView(onRetry: { Task { await viewModel.checkAvailability() } })
        } else {
            switch section {
            case .apps:
                AppsBrowserView(viewModel: viewModel)
            case .discover:
                DiscoverPackagesView(viewModel: viewModel)
            case .installed:
                InstalledPackagesView(viewModel: viewModel)
            case .updates:
                UpdatesPackagesView(viewModel: viewModel)
            case .services:
                ServicesPackagesView(viewModel: viewModel)
            }
        }
    }

    private var errorPresented: Binding<Bool> {
        Binding(
            get: { viewModel.errorMessage != nil },
            set: {
                if !$0 {
                    viewModel.errorMessage = nil
                }
            }
        )
    }
}

// MARK: - Discover

private struct DiscoverPackagesView: View {
    @ObservedObject var viewModel: AppsViewModel
    @State private var selectedPackage: Package?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(.secondary)
                TextField("Search packages…", text: $viewModel.searchQuery)
                    .textFieldStyle(.plain)
                    .font(.title3)
                    .onSubmit { viewModel.search() }
                if !viewModel.searchQuery.isEmpty {
                    Button {
                        viewModel.searchQuery = ""
                        viewModel.search()
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .foregroundStyle(.secondary)
                    }
                    .buttonStyle(.borderless)
                }
            }
            .padding(12)
            .onChange(of: viewModel.searchQuery) { _, _ in
                viewModel.search()
            }

            Divider()

            if viewModel.isLoading && viewModel.searchResults.isEmpty {
                Spacer()
                ProgressView("Searching…")
                    .frame(maxWidth: .infinity)
                Spacer()
            } else if hasQuery {
                List(viewModel.searchResults) { package in
                    Button {
                        selectedPackage = package
                    } label: {
                        PackageRow(package: package)
                    }
                    .buttonStyle(.plain)
                }
                .sheet(item: $selectedPackage) { package in
                    PackageDetailView(
                        package: package,
                        isLoading: viewModel.isLoading,
                        onInstall: {
                            Task {
                                await viewModel.install(package)
                                await viewModel.refreshDiscover()
                            }
                        },
                        onUpgrade: {},
                        onUninstall: {}
                    )
                    .frame(minWidth: 480, minHeight: 420)
                }
            } else {
                emptyPrompt
            }
        }
    }

    private var hasQuery: Bool {
        !viewModel.searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private var emptyPrompt: some View {
        VStack(spacing: 12) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 40))
                .foregroundStyle(.secondary)
            Text("Search Homebrew packages")
                .font(.headline)
            Text("Find formulae and casks to install, inspect, and manage.")
                .foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

// MARK: - Installed packages

private struct InstalledPackagesView: View {
    @ObservedObject var viewModel: AppsViewModel
    @State private var selectedPackage: Package?
    @State private var searchText = ""

    private var formulae: [Package] {
        filtered.filter { $0.type == .formula }.sorted()
    }

    private var casks: [Package] {
        filtered.filter { $0.type == .cask }.sorted()
    }

    private var filtered: [Package] {
        let query = searchText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !query.isEmpty else { return viewModel.installedPackages }
        return viewModel.installedPackages.filter { $0.name.lowercased().contains(query) }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(.secondary)
                TextField("Search installed", text: $searchText)
                    .textFieldStyle(.plain)
            }
            .padding(12)

            Divider()

            if viewModel.installedPackages.isEmpty {
                emptyView
            } else {
                List {
                    if !formulae.isEmpty {
                        Section("Formulae") {
                            ForEach(formulae) { package in
                                row(package)
                            }
                        }
                    }
                    if !casks.isEmpty {
                        Section("Casks") {
                            ForEach(casks) { package in
                                row(package)
                            }
                        }
                    }
                }
                .sheet(item: $selectedPackage) { package in
                    PackageDetailView(
                        package: package,
                        isLoading: viewModel.isLoading,
                        onInstall: {
                            Task { await viewModel.install(package) }
                        },
                        onUpgrade: {
                            Task { await viewModel.upgrade(package) }
                        },
                        onUninstall: {
                            Task { await viewModel.uninstall(package) }
                        }
                    )
                    .frame(minWidth: 480, minHeight: 420)
                }
            }
        }
    }

    private func row(_ package: Package) -> some View {
        let outdated = viewModel.outdatedNames.contains(package.name)
        return Button {
            selectedPackage = package
        } label: {
            VStack(alignment: .leading, spacing: 2) {
                PackageRow(package: package)
                if outdated {
                    Text("Update available")
                        .font(.caption)
                        .foregroundStyle(.orange)
                }
            }
        }
        .buttonStyle(.plain)
    }

    private var emptyView: some View {
        VStack(spacing: 12) {
            Image(systemName: "shippingbox")
                .font(.system(size: 40))
                .foregroundStyle(.secondary)
            Text("Nothing installed")
                .font(.headline)
            Text("Installed formulae and casks will appear here.")
                .foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

// MARK: - Updates

private struct UpdatesPackagesView: View {
    @ObservedObject var viewModel: AppsViewModel

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Updates")
                        .font(.title.bold())
                    Text(summaryText)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Button {
                    Task { await viewModel.refreshManager() }
                } label: {
                    Label("Check for Updates", systemImage: "arrow.clockwise.circle")
                }
                .disabled(viewModel.isLoading)
                if !viewModel.outdatedPackages.isEmpty {
                    Button {
                        Task { await viewModel.upgradeAll() }
                    } label: {
                        Label("Upgrade All", systemImage: "arrow.up.circle")
                    }
                    .disabled(viewModel.isLoading)
                }
            }
            .padding(16)

            Divider()

            if viewModel.outdatedPackages.isEmpty {
                VStack(spacing: 12) {
                    Image(systemName: "checkmark.seal")
                        .font(.system(size: 40))
                        .foregroundStyle(.green)
                    Text("All packages are up to date")
                        .font(.headline)
                    Text("Use Check for Updates to refresh Homebrew metadata.")
                        .foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                List(viewModel.outdatedPackages) { package in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(package.name)
                                .font(.headline)
                            HStack(spacing: 4) {
                                Text(package.installedVersion ?? "unknown")
                                    .strikethrough()
                                    .foregroundStyle(.secondary)
                                Image(systemName: "arrow.right")
                                    .foregroundStyle(.secondary)
                                    .font(.caption)
                                Text(package.currentVersion)
                            }
                            .font(.subheadline)
                        }
                        Spacer()
                        Button {
                            Task { await viewModel.upgrade(package) }
                        } label: {
                            Image(systemName: "arrow.up")
                        }
                        .disabled(viewModel.isLoading)
                        .accessibilityLabel("Upgrade \(package.name)")
                    }
                    .padding(.vertical, 2)
                }
            }
        }
    }

    private var summaryText: String {
        let count = viewModel.outdatedPackages.count
        return count == 1 ? "1 package can be upgraded" : "\(count) packages can be upgraded"
    }
}

// MARK: - Services

private struct ServicesPackagesView: View {
    @ObservedObject var viewModel: AppsViewModel

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Services")
                        .font(.title.bold())
                    Text("Manage Homebrew services")
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Button {
                    Task { await viewModel.loadServices() }
                } label: {
                    Label("Refresh", systemImage: "arrow.clockwise")
                }
                .disabled(viewModel.isLoading)
            }
            .padding(16)

            Divider()

            if viewModel.services.isEmpty {
                VStack(spacing: 12) {
                    Image(systemName: "gearshape.2")
                        .font(.system(size: 40))
                        .foregroundStyle(.secondary)
                    Text("No services")
                        .font(.headline)
                    Text("Homebrew services registered on this machine will appear here.")
                        .foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                List(viewModel.services) { service in
                    HStack(spacing: 12) {
                        Circle()
                            .fill(statusColor(service.status))
                            .frame(width: 10, height: 10)
                            .accessibilityHidden(true)

                        Text(service.name)
                            .font(.headline)

                        Text(statusLabel(service.status))
                            .font(.subheadline)
                            .foregroundStyle(.secondary)

                        Spacer()

                        switch service.status {
                        case .started:
                            Button("Stop") { Task { await viewModel.stopService(service.name) } }
                            Button("Restart") { Task { await viewModel.restartService(service.name) } }
                        case .stopped, .unknown:
                            Button("Start") { Task { await viewModel.startService(service.name) } }
                        case .error:
                            Button("Restart") { Task { await viewModel.restartService(service.name) } }
                        }
                    }
                    .padding(.vertical, 2)
                }
            }
        }
    }

    private func statusColor(_ status: ServiceInfo.ServiceStatus) -> Color {
        switch status {
        case .started: return .green
        case .stopped: return .gray
        case .error: return .red
        case .unknown: return .orange
        }
    }

    private func statusLabel(_ status: ServiceInfo.ServiceStatus) -> String {
        switch status {
        case .started: return "Running"
        case .stopped: return "Stopped"
        case .error: return "Error"
        case .unknown: return "Unknown"
        }
    }
}

// MARK: - Missing manager

private struct ManagerMissingView: View {
    let onRetry: () -> Void

    var body: some View {
        VStack(spacing: 16) {
            Image(systemName: "exclamationmark.triangle")
                .font(.system(size: 44))
                .foregroundStyle(.orange)
            Text("Homebrew not found")
                .font(.title.bold())
            Text("OpenDeck requires Homebrew to manage packages.")
                .foregroundStyle(.secondary)
            HStack(spacing: 16) {
                Button("Retry", action: onRetry)
                Link("Learn More", destination: URL(string: "https://brew.sh")!)
            }
            .padding(.top, 8)
        }
        .padding(32)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
