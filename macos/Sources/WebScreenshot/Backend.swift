import Foundation

/// Runs the Rust capture server (`web-screenshot --serve`) as a child process and talks to it
/// over HTTP on 127.0.0.1. The child exits on its own when our end of its stdin closes, which
/// also happens if this app crashes.
@MainActor
final class Backend {
    enum Failure: LocalizedError {
        case notFound
        case didNotStart(String)

        var errorDescription: String? {
            switch self {
            case .notFound:
                "The capture backend is missing. Build it with `cargo build --release`, or set WEB_SCREENSHOT_BACKEND to the web-screenshot binary."
            case .didNotStart(let detail):
                "The capture backend did not start: \(detail)"
            }
        }
    }

    struct ServerError: LocalizedError {
        let message: String
        var errorDescription: String? { message }
    }

    private var process: Process?
    private var lifeline: Pipe?
    private(set) var baseURL: URL?

    /// Looks for the backend binary: inside the app bundle, then the env override, then the
    /// Cargo build folders of this repository (for `swift run`).
    static func executableURL() -> URL? {
        let fm = FileManager.default
        var candidates: [URL] = []
        if let bundled = Bundle.main.url(forAuxiliaryExecutable: "web-screenshot-backend") {
            candidates.append(bundled)
        }
        if let env = ProcessInfo.processInfo.environment["WEB_SCREENSHOT_BACKEND"], !env.isEmpty {
            candidates.append(URL(fileURLWithPath: env))
        }
        // <repo>/macos/Sources/WebScreenshot/Backend.swift -> <repo>
        let repo = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        candidates.append(repo.appending(path: "target/release/web-screenshot"))
        candidates.append(repo.appending(path: "target/debug/web-screenshot"))
        return candidates.first { fm.isExecutableFile(atPath: $0.path) }
    }

    private var starting: Task<URL, Error>?

    /// Starts the backend once; concurrent callers share the same launch.
    func start() async throws -> URL {
        if let starting { return try await starting.value }
        let task = Task { try await launch() }
        starting = task
        do {
            return try await task.value
        } catch {
            starting = nil
            throw error
        }
    }

    private func launch() async throws -> URL {
        guard let executable = Self.executableURL() else { throw Failure.notFound }

        let process = Process()
        process.executableURL = executable
        process.arguments = ["--serve", "--stdin-lifeline"]
        var env = ProcessInfo.processInfo.environment
        env["PORT"] = "0" // any free port; the server prints the one it got
        process.environment = env

        let stdin = Pipe()
        let stdout = Pipe()
        process.standardInput = stdin
        process.standardOutput = stdout

        let (announced, announce) = AsyncStream.makeStream(of: URL?.self)
        process.terminationHandler = { _ in announce.yield(nil) }

        do {
            try process.run()
        } catch {
            throw Failure.didNotStart(error.localizedDescription)
        }
        self.process = process
        self.lifeline = stdin

        // Read the address from the first line, then keep draining stdout (capture logs)
        // so the child never blocks on a full pipe.
        let reader = stdout.fileHandleForReading
        Task.detached {
            var found = false
            do {
                for try await line in reader.bytes.lines {
                    if !found, let url = Self.parseAddress(line) {
                        found = true
                        announce.yield(url)
                    }
                    #if DEBUG
                    print("[backend] \(line)")
                    #endif
                }
            } catch {}
            announce.yield(nil)
        }
        Task {
            try? await Task.sleep(for: .seconds(20))
            announce.yield(nil)
        }

        var iterator = announced.makeAsyncIterator()
        guard let first = await iterator.next(), let url = first else {
            stop()
            throw Failure.didNotStart("no server address within 20 seconds")
        }
        baseURL = url
        return url
    }

    nonisolated static func parseAddress(_ line: String) -> URL? {
        guard let range = line.range(of: #"http://127\.0\.0\.1:\d+"#, options: .regularExpression) else { return nil }
        return URL(string: String(line[range]))
    }

    /// Closing stdin tells the backend to shut its headless browser down and exit.
    func stop() {
        try? lifeline?.fileHandleForWriting.close()
        lifeline = nil
        process = nil
        baseURL = nil
        starting = nil
    }

    // MARK: API

    func devices() async throws -> [Device] {
        let base = try await start()
        let (data, _) = try await URLSession.shared.data(from: base.appending(path: "api/devices"))
        return try JSONDecoder().decode([Device].self, from: data)
    }

    struct Response {
        let data: Data
        let width: Int
        let height: Int
        let milliseconds: Int
        let fileName: String
        let mimeType: String
        let warning: String?
    }

    func screenshot(_ body: [String: Any], timeout: TimeInterval) async throws -> Response {
        let base = try await start()
        var request = URLRequest(url: base.appending(path: "api/screenshot"))
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONSerialization.data(withJSONObject: body)
        // The server applies its own load timeout; leave room for stitching and encoding.
        request.timeoutInterval = timeout + 180

        let (data, response) = try await URLSession.shared.data(for: request)
        guard let http = response as? HTTPURLResponse else { throw ServerError(message: "No response from the backend") }
        guard http.statusCode == 200 else {
            let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
            throw ServerError(message: json?["error"] as? String ?? "Request failed (\(http.statusCode))")
        }
        let header = { (name: String) in http.value(forHTTPHeaderField: name) }
        return Response(
            data: data,
            width: Int(header("x-image-width") ?? "") ?? 0,
            height: Int(header("x-image-height") ?? "") ?? 0,
            milliseconds: Int(header("x-capture-ms") ?? "") ?? 0,
            fileName: header("x-file-name") ?? "screenshot",
            mimeType: header("content-type") ?? "image/png",
            warning: header("x-warning")
        )
    }
}

struct Device: Decodable, Identifiable, Hashable {
    let id: String
    let label: String
    let width: Int
    let height: Int
    let scale: Double
    let mobile: Bool
    let touch: Bool
}
