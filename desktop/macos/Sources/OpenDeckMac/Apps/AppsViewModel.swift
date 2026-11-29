import Foundation
import SwiftUI

/// The central state holder for the Applications Manager. All screen data
/// flows through here; views never call `Process` directly.
@MainActor
final class AppsViewModel: ObservableObject {
    enum Section: String, Hashable, CaseIterable, Identifiable {
        case apps
        case discover
        case installed
        case updates
        case services

        var id: String {
            rawValue
        }

        var title: String {
            switch self {
            case .apps: return "Apps"
            case .discover: return "Discover"
            case .installed: return "Installed"
            case .updates: return "Updates"
            case .services: return "Services"
            }
        }

        var systemImage: String {
            switch self {
            case .apps: return "macwindow"
            case .discover: return "magnifyingglass"
            case .installed: return "shippingbox"
            case .updates: return "arrow.triangle.2.circlepath"
            case .services: return "gearshape.2"
            }
        }
    }

    // MARK: - Published state

    @Published private(set) var isAvailable = false
    @Published private(set) var managerMissing = false
    @Published var searchQuery = ""
    @Published private(set) var searchResults: [Package] = []
    @Published private(set) var installedPackages: [Package] = []
    @Published private(set) var installedApps: [InstalledApp] = []
    @Published private(set) var outdatedPackages: [Package] = []
    @Published private(set) var services: [ServiceInfo] = []
    @Published private(set) var isLoading = false
    @Published var errorMessage: String?
    @Published private(set) var managerVersion = ""

    /// Names of packages that have an available upgrade.
    var outdatedNames: Set<String> {
        Set(outdatedPackages.map(\.name))
    }

    // MARK: - Dependencies

    private let service: any PackageService
    private var searchTask: Task<Void, Never>?
    private var hasStarted = false

    init(service: any PackageService = HomebrewService()) {
        self.service = service
    }

    /// The manager view is recreated on every open, so detect once.
    func startIfNeeded() async {
        guard !hasStarted else { return }
        hasStarted = true
        await checkAvailability()
    }

    // MARK: - Availability

    func checkAvailability() async {
        let available = await service.isAvailable()
        isAvailable = available
        managerMissing = !available
        if available {
            await loadVersion()
            await refreshAll()
        }
    }

    func loadVersion() async {
        guard let version = try? await service.version() else { return }
        managerVersion = version
    }

    // MARK: - Discover / search

    func search() {
        searchTask?.cancel()
        let query = searchQuery
        guard !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            searchResults = []
            return
        }
        searchTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .milliseconds(300))
            guard !Task.isCancelled, let self else { return }
            do {
                self.searchResults = try await self.service.search(query: query)
            } catch {
                self.searchResults = []
                self.setError("Search failed", error)
            }
        }
    }

    func refreshDiscover() async {
        await loadInstalled()
    }

    // MARK: - Installed

    func loadInstalled() async {
        do {
            installedPackages = try await service.listInstalled()
        } catch {
            setError("Unable to load installed packages", error)
        }
    }

    // MARK: - Updates

    func loadOutdated() async {
        do {
            outdatedPackages = try await service.outdated()
        } catch {
            setError("Unable to check for updates", error)
        }
    }

    func refreshManager() async {
        isLoading = true
        defer { isLoading = false }
        do {
            _ = try await service.update()
        } catch {
            setError("Unable to update package manager", error)
        }
        await refreshAfterMutation()
    }

    func upgradeAll() async {
        await runMutation("Upgrade all") {
            _ = try await self.service.upgradeAll()
        }
    }

    func upgrade(_ package: Package) async {
        await runMutation("Upgrade \(package.name)") {
            _ = try await self.service.upgrade(name: package.name)
        }
    }

    // MARK: - Services

    func loadServices() async {
        do {
            services = try await service.services()
        } catch {
            setError("Unable to load services", error)
        }
    }

    func startService(_ name: String) async {
        await runMutation("Start \(name)") { try await self.service.startService(name: name) }
    }

    func stopService(_ name: String) async {
        await runMutation("Stop \(name)") { try await self.service.stopService(name: name) }
    }

    func restartService(_ name: String) async {
        await runMutation("Restart \(name)") { try await self.service.restartService(name: name) }
    }

    // MARK: - Package actions

    func install(_ package: Package) async {
        await runMutation("Install \(package.name)") {
            _ = try await self.service.install(name: package.name, type: package.type)
        }
    }

    func uninstall(_ package: Package) async {
        await runMutation("Uninstall \(package.name)") {
            try await self.service.uninstall(name: package.name, type: package.type)
        }
    }

    // MARK: - Apps

    func loadApps() async {
        do {
            let apps = await Task.detached { AppCatalog.enumerateApps() }.value
            let index = try await service.installedCaskIndex()
            installedApps = apps.map { app in
                var marked = app
                marked.managerToken = index.token(for: app)
                return marked
            }
        } catch {
            setError("Unable to load apps", error)
        }
    }

    func trashApp(_ app: InstalledApp) async {
        await runMutation("Move \(app.name) to Trash") {
            try await Task.detached { try AppCatalog.trash(at: app.path) }.value
        }
    }

    func uninstallManagedApp(_ app: InstalledApp) async {
        guard let token = app.managerToken else { return }
        await runMutation("Uninstall \(app.name)") {
            try await self.service.uninstall(name: token, type: .cask)
        }
    }

    // MARK: - Refresh

    func refreshAll() async {
        async let installed: Void = loadInstalled()
        async let outdated: Void = loadOutdated()
        async let services: Void = loadServices()
        async let apps: Void = loadApps()
        _ = await (installed, outdated, services, apps)
    }

    private func refreshAfterMutation() async {
        await refreshAll()
    }

    // MARK: - Helpers

    private func runMutation(_ action: String, _ operation: () async throws -> Void) async {
        isLoading = true
        defer { isLoading = false }
        do {
            try await operation()
            errorMessage = nil
        } catch {
            setError("\(action) failed", error)
        }
        await refreshAfterMutation()
    }

    private func setError(_ title: String, _ error: Error) {
        errorMessage = "\(title). \(error.localizedDescription)"
    }
}
