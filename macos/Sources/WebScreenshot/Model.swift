import AppKit
import ImageIO
import Observation
import UniformTypeIdentifiers

enum ImageFormat: String, Codable, CaseIterable, Identifiable {
    case png, jpeg, webp
    var id: Self { self }
    var label: String {
        switch self {
        case .png: "PNG"
        case .jpeg: "JPEG"
        case .webp: "WebP"
        }
    }
    var maxHeight: Int { self == .webp ? 16_383 : 65_535 }
    var type: UTType {
        switch self {
        case .png: .png
        case .jpeg: .jpeg
        case .webp: .webP
        }
    }
}

/// The form, saved to UserDefaults on every change.
struct CaptureSettings: Codable, Equatable {
    var url = ""
    var device = "desktop"
    /// The preset a custom size started from; its mobile and touch emulation are kept.
    var baseDevice = "desktop"
    var width = 1440
    var height = 900
    var scale = 2
    var format = ImageFormat.png
    var quality = 90.0
    var fullPage = false
    var dark = false
    var delayMs = 0
    var timeoutS = 90

    static let viewport = 200...3840
    static let delay = 0...60_000
    static let timeout = 5...600
}

struct Capture: Identifiable {
    let id = UUID()
    let url: String
    let data: Data
    let image: NSImage
    let thumbnail: NSImage?
    let pixelWidth: Int
    let pixelHeight: Int
    let milliseconds: Int
    let fileName: String
    let format: ImageFormat
    let warning: String?
    /// A copy in the temporary folder, for sharing and dragging out.
    let fileURL: URL
    let date = Date()

    var host: String { URL(string: url)?.host() ?? fileName.components(separatedBy: "-").first ?? url }
    var summary: String {
        let size = ByteCountFormatter.string(fromByteCount: Int64(data.count), countStyle: .file)
        return "\(pixelWidth.formatted()) × \(pixelHeight.formatted()) px · \(size) · \((Double(milliseconds) / 1000).formatted(.number.precision(.fractionLength(1)))) s"
    }
}

enum Status: Equatable {
    case idle
    case starting
    case capturing(url: String, since: Date)
    case info(String, reveal: URL? = nil)
    case warning(String)
    case error(String)
}

@MainActor
@Observable
final class AppModel {
    private static let settingsKey = "captureSettings"

    var settings: CaptureSettings {
        didSet {
            guard settings != oldValue else { return }
            if let data = try? JSONEncoder().encode(settings) {
                UserDefaults.standard.set(data, forKey: Self.settingsKey)
            }
        }
    }
    var devices: [Device] = []
    var history: [Capture] = []
    var selection: Capture.ID?
    var actualSize = false
    var status: Status = .starting
    var backendError: String?

    @ObservationIgnored private let backend = Backend()

    init() {
        if let data = UserDefaults.standard.data(forKey: Self.settingsKey),
           let saved = try? JSONDecoder().decode(CaptureSettings.self, from: data) {
            settings = saved
        } else {
            settings = CaptureSettings()
        }
    }

    var current: Capture? { history.first { $0.id == selection } }
    var isCapturing: Bool { if case .capturing = status { true } else { false } }
    var canCapture: Bool {
        !isCapturing && backendError == nil && !settings.url.trimmingCharacters(in: .whitespaces).isEmpty
    }

    var estimate: String {
        let w = settings.width * settings.scale
        if settings.fullPage {
            return "Output: \(w.formatted()) × page height px, up to \(settings.format.maxHeight.formatted()) px tall for \(settings.format.label)."
        }
        return "Output: \(w.formatted()) × \((settings.height * settings.scale).formatted()) px."
    }

    // MARK: Lifecycle

    func start() async {
        do {
            devices = try await backend.devices()
            backendError = nil
            if status == .starting { status = .idle }
        } catch {
            backendError = error.localizedDescription
            status = .error(error.localizedDescription)
        }
    }

    func shutdown() {
        backend.stop()
        try? FileManager.default.removeItem(at: Self.tempFolder)
    }

    // MARK: Form

    func chooseDevice(_ id: String) {
        guard let preset = devices.first(where: { $0.id == id }) else {
            settings.device = id
            return
        }
        settings.device = id
        settings.baseDevice = id
        settings.width = preset.width
        settings.height = preset.height
        settings.scale = Int(preset.scale)
    }

    /// Typing a size that differs from the preset switches the device to Custom.
    func setSize(width: Int? = nil, height: Int? = nil) {
        if let width { settings.width = width.clamped(to: CaptureSettings.viewport) }
        if let height { settings.height = height.clamped(to: CaptureSettings.viewport) }
        if let preset = devices.first(where: { $0.id == settings.device }),
           preset.width != settings.width || preset.height != settings.height {
            settings.device = "custom"
        }
    }

    // MARK: Capture

    func capture() async {
        guard canCapture else { return }
        let s = settings
        status = .capturing(url: s.url, since: .now)

        var body: [String: Any] = [
            "url": s.url, "device": s.device, "width": s.width, "height": s.height,
            "scale": s.scale, "format": s.format.rawValue, "quality": Int(s.quality),
            "fullPage": s.fullPage, "colorScheme": s.dark ? "dark" : "light",
            "delay": s.delayMs, "timeout": s.timeoutS,
        ]
        if s.device == "custom", let base = devices.first(where: { $0.id == s.baseDevice }) {
            body["mobile"] = base.mobile
            body["touch"] = base.touch
        }

        do {
            let res = try await backend.screenshot(body, timeout: TimeInterval(s.timeoutS + s.delayMs / 1000))
            guard let image = NSImage(data: res.data) else {
                throw Backend.ServerError(message: "The backend returned an image that could not be read.")
            }
            let fileURL = try Self.writeTemporary(res.data, name: res.fileName)
            let item = Capture(
                url: s.url, data: res.data, image: image,
                thumbnail: await Self.thumbnail(res.data),
                pixelWidth: res.width, pixelHeight: res.height, milliseconds: res.milliseconds,
                fileName: res.fileName, format: s.format, warning: res.warning, fileURL: fileURL
            )
            history.insert(item, at: 0)
            show(item)
        } catch {
            status = .error(error.localizedDescription)
        }
    }

    func show(_ item: Capture) {
        selection = item.id
        actualSize = false
        status = item.warning.map { .warning($0) } ?? .idle
    }

    func remove(_ item: Capture) {
        history.removeAll { $0.id == item.id }
        try? FileManager.default.removeItem(at: item.fileURL.deletingLastPathComponent())
        if selection == item.id {
            selection = history.first?.id
            status = .idle
        }
    }

    // MARK: Output

    func save(_ item: Capture? = nil) {
        guard let item = item ?? current else { return }
        let panel = NSSavePanel()
        panel.title = "Save Screenshot"
        panel.nameFieldStringValue = item.fileName
        panel.allowedContentTypes = [item.format.type]
        panel.canCreateDirectories = true
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do {
            try item.data.write(to: url, options: .atomic)
            status = .info("Saved to \(url.path(percentEncoded: false)).", reveal: url)
        } catch {
            status = .error("Saving failed: \(error.localizedDescription)")
        }
    }

    func copy(_ item: Capture? = nil) {
        guard let item = item ?? current else { return }
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        let pbItem = NSPasteboardItem()
        // The original bytes, plus TIFF so every app can paste it.
        pbItem.setData(item.data, forType: NSPasteboard.PasteboardType(item.format.type.identifier))
        if let tiff = item.image.tiffRepresentation { pbItem.setData(tiff, forType: .tiff) }
        pasteboard.writeObjects([pbItem])
        status = .info("Copied to the clipboard.")
    }

    func reveal(_ url: URL) {
        NSWorkspace.shared.activateFileViewerSelecting([url])
    }

    // MARK: Files

    private static let tempFolder = FileManager.default.temporaryDirectory.appending(path: "web-screenshot", directoryHint: .isDirectory)

    private static func writeTemporary(_ data: Data, name: String) throws -> URL {
        let folder = tempFolder.appending(path: UUID().uuidString, directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let url = folder.appending(path: name)
        try data.write(to: url)
        return url
    }

    /// A small version of the top of the page for the sidebar, made off the main actor.
    private static func thumbnail(_ data: Data) async -> NSImage? {
        let cg = await Task.detached(priority: .userInitiated) { () -> CGImage? in
            guard let source = CGImageSourceCreateWithData(data as CFData, nil),
                  let full = CGImageSourceCreateImageAtIndex(source, 0, nil) else { return nil }
            // Full page captures are very tall: keep a 4:3 slice from the top.
            let top = CGRect(x: 0, y: 0, width: full.width, height: min(full.height, full.width * 3 / 4))
            guard let slice = full.cropping(to: top) else { return nil }
            let width = min(480, slice.width)
            let height = max(1, slice.height * width / slice.width)
            guard let context = CGContext(
                data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            ) else { return nil }
            context.interpolationQuality = .high
            context.draw(slice, in: CGRect(x: 0, y: 0, width: width, height: height))
            return context.makeImage()
        }.value
        return cg.map { NSImage(cgImage: $0, size: .zero) }
    }
}

extension Comparable {
    func clamped(to range: ClosedRange<Self>) -> Self { min(max(self, range.lowerBound), range.upperBound) }
}
