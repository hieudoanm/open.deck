import Foundation

/// A package-manager package. `formula`/`cask` are Homebrew terms; other
/// platforms map their native kinds onto the same two slots (CLI vs app).
enum PackageType: String, Codable, Sendable {
    case formula
    case cask
}

/// The installation state of a package, derived from the package manager.
enum PackageStatus: String, Codable, Sendable {
    case installed
    case notInstalled
    case outdated

    var installed: Bool {
        self != .notInstalled
    }
}

/// A package-manager package (formula/cask or platform equivalent).
struct Package: Identifiable, Hashable, Comparable, Sendable {
    static func < (lhs: Package, rhs: Package) -> Bool {
        lhs.name.localizedCompare(rhs.name) == .orderedAscending
    }

    let id: String
    let name: String
    let type: PackageType
    let packageDescription: String
    let homepage: String?
    let dependencies: [String]
    let currentVersion: String
    let installedVersion: String?
    let status: PackageStatus

    init(
        name: String,
        type: PackageType,
        description: String = "",
        homepage: String? = nil,
        dependencies: [String] = [],
        currentVersion: String = "",
        installedVersion: String? = nil,
        status: PackageStatus = .notInstalled
    ) {
        id = name
        self.name = name
        self.type = type
        packageDescription = description
        self.homepage = homepage
        self.dependencies = dependencies
        self.currentVersion = currentVersion
        self.installedVersion = installedVersion
        self.status = status
    }

    var installedVersionString: String {
        installedVersion ?? "Not installed"
    }
}

/// A package-manager service and its reported status.
struct ServiceInfo: Identifiable, Hashable, Sendable {
    enum ServiceStatus: String, Sendable {
        case started
        case stopped
        case error
        case unknown

        var running: Bool {
            self == .started
        }
    }

    let name: String
    let status: ServiceStatus

    var id: String {
        name
    }
}

/// Errors surfaced when communicating with the package manager.
enum PackageManagerError: Error, LocalizedError, Sendable {
    case managerUnavailable
    case commandFailed(exitCode: Int32, stderr: String)
    case parsingFailed(String)
    case invalidPackageName(String)

    var errorDescription: String? {
        switch self {
        case .managerUnavailable:
            return "The package manager could not be found on this system."
        case let .commandFailed(exitCode, stderr):
            return "Package manager command failed (exit code \(exitCode)).\n\(stderr)"
        case let .parsingFailed(detail):
            return "Unable to parse package manager output. \(detail)"
        case let .invalidPackageName(name):
            return "\"\(name)\" is not a valid package name."
        }
    }
}

/// A GUI application installed on the machine, independent of the package
/// manager. `managerToken` links it back to the package that manages it.
struct InstalledApp: Identifiable, Hashable, Sendable {
    enum Category: String, CaseIterable, Identifiable, Sendable {
        case business = "Business"
        case developerTools = "Developer Tools"
        case education = "Education"
        case entertainment = "Entertainment"
        case finance = "Finance"
        case games = "Games"
        case graphicsDesign = "Graphics & Design"
        case healthcareFitness = "Health & Fitness"
        case lifestyle = "Lifestyle"
        case medical = "Medical"
        case music = "Music"
        case news = "News"
        case photography = "Photography"
        case productivity = "Productivity"
        case reference = "Reference"
        case socialNetworking = "Social Networking"
        case sports = "Sports"
        case travel = "Travel"
        case utilities = "Utilities"
        case video = "Video"
        case weather = "Weather"
        case uncategorized = "Uncategorized"

        var id: String {
            rawValue
        }

        /// Maps an app's `LSApplicationCategoryType` value to a category.
        /// Unknown or unset values resolve to `nil` (callers use `.uncategorized`).
        init?(lsCategory: String?) {
            guard let value = lsCategory else { return nil }
            switch value {
            case "public.app-category.business": self = .business
            case "public.app-category.developer-tools": self = .developerTools
            case "public.app-category.education": self = .education
            case "public.app-category.entertainment": self = .entertainment
            case "public.app-category.finance": self = .finance
            case "public.app-category.games": self = .games
            case "public.app-category.graphics-design": self = .graphicsDesign
            case "public.app-category.healthcare-fitness": self = .healthcareFitness
            case "public.app-category.lifestyle": self = .lifestyle
            case "public.app-category.medical": self = .medical
            case "public.app-category.music": self = .music
            case "public.app-category.news": self = .news
            case "public.app-category.photography": self = .photography
            case "public.app-category.productivity": self = .productivity
            case "public.app-category.reference": self = .reference
            case "public.app-category.social-networking": self = .socialNetworking
            case "public.app-category.sports": self = .sports
            case "public.app-category.travel": self = .travel
            case "public.app-category.utilities": self = .utilities
            case "public.app-category.video": self = .video
            case "public.app-category.weather": self = .weather
            default: return nil
            }
        }
    }

    let id: String
    let name: String
    let path: String
    let bundleIdentifier: String?
    let version: String?
    let category: Category

    /// The package-manager token that manages this app, if any.
    var managerToken: String?

    init(
        name: String,
        path: String,
        bundleIdentifier: String? = nil,
        version: String? = nil,
        category: Category = .uncategorized,
        managerToken: String? = nil
    ) {
        id = path
        self.name = name
        self.path = path
        self.bundleIdentifier = bundleIdentifier
        self.version = version
        self.category = category
        self.managerToken = managerToken
    }
}
