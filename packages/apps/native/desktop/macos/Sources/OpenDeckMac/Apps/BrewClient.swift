import Foundation

/// The captured result of running a process.
struct ProcessResult: Sendable {
    let stdout: String
    let stderr: String
    let exitCode: Int32

    var succeeded: Bool {
        exitCode == 0
    }
}

/// Executes package-manager commands. Views and services never invoke `Process`
/// directly; they go through this abstraction, which also enables testing.
protocol PackageClient: Sendable {
    func execute(arguments: [String]) async throws -> ProcessResult
}

/// Detects the Homebrew executable without hard-coding a single architecture.
struct BrewExecutable: Sendable {
    private let candidatePaths: [String]

    init(
        candidatePaths: [String] = [
            "/opt/homebrew/bin/brew",
            "/usr/local/bin/brew",
        ]
    ) {
        self.candidatePaths = candidatePaths
    }

    /// Returns the URL of the Homebrew executable, or `nil` if unavailable.
    ///
    /// Search order:
    /// 1. `which brew` on the current PATH.
    /// 2. Known Homebrew installation locations.
    func locate() -> URL? {
        if let fromPath = locateOnPath() {
            return fromPath
        }
        for path in candidatePaths {
            let url = URL(fileURLWithPath: path)
            if FileManager.default.isExecutableFile(atPath: url.path) {
                return url
            }
        }
        return nil
    }

    var isAvailable: Bool {
        locate() != nil
    }

    private func locateOnPath() -> URL? {
        guard let whichOutput = runWhich() else { return nil }
        let path = whichOutput.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !path.isEmpty else { return nil }
        let url = URL(fileURLWithPath: path)
        return FileManager.default.isExecutableFile(atPath: url.path) ? url : nil
    }

    private func runWhich() -> String? {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/usr/bin/which")
        process.arguments = ["brew"]
        let pipe = Pipe()
        process.standardOutput = pipe
        process.standardError = Pipe()
        do {
            try process.run()
        } catch {
            return nil
        }
        process.waitUntilExit()
        guard process.terminationStatus == 0 else { return nil }
        return String(data: pipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8)
    }
}

/// Executes real Homebrew commands using the located brew executable.
struct SystemBrewClient: PackageClient {
    private let executable: BrewExecutable
    private let runner: ProcessRunner

    init(
        executable: BrewExecutable = BrewExecutable(),
        runner: ProcessRunner = ProcessRunner()
    ) {
        self.executable = executable
        self.runner = runner
    }

    func execute(arguments: [String]) async throws -> ProcessResult {
        guard let brewURL = executable.locate() else {
            throw PackageManagerError.managerUnavailable
        }
        return try await runner.run(executableURL: brewURL, arguments: arguments)
    }
}

/// Runs a process asynchronously, capturing stdout, stderr, and exit code.
///
/// Invokes the executable directly with arguments — never through a shell —
/// and never constructs shell command strings from user input.
struct ProcessRunner: Sendable {
    init() {}

    /// Runs the given executable and captures its output.
    ///
    /// The work runs on a background queue so the UI stays responsive, and
    /// both pipes are drained concurrently while the child runs — reading
    /// only after `waitUntilExit()` deadlocks once a pipe's buffer fills.
    func run(
        executableURL: URL,
        arguments: [String] = []
    ) async throws -> ProcessResult {
        try await withCheckedThrowingContinuation { continuation in
            DispatchQueue.global(qos: .userInitiated).async {
                let process = Process()
                process.executableURL = executableURL
                process.arguments = arguments

                let stdoutPipe = Pipe()
                let stderrPipe = Pipe()
                process.standardOutput = stdoutPipe
                process.standardError = stderrPipe
                process.standardInput = FileHandle.nullDevice

                do {
                    try process.run()
                } catch {
                    continuation.resume(throwing: error)
                    return
                }

                let stdoutBox = PipeDataBox()
                let stderrBox = PipeDataBox()
                let group = DispatchGroup()
                for (pipe, box) in [(stdoutPipe, stdoutBox), (stderrPipe, stderrBox)] {
                    group.enter()
                    DispatchQueue.global(qos: .userInitiated).async {
                        box.data = pipe.fileHandleForReading.readDataToEndOfFile()
                        group.leave()
                    }
                }

                process.waitUntilExit()
                group.wait()

                continuation.resume(returning: ProcessResult(
                    stdout: String(data: stdoutBox.data, encoding: .utf8) ?? "",
                    stderr: String(data: stderrBox.data, encoding: .utf8) ?? "",
                    exitCode: process.terminationStatus
                ))
            }
        }
    }
}

/// Single-writer box for pipe data drained on a background queue.
private final class PipeDataBox: @unchecked Sendable {
    var data = Data()
}
