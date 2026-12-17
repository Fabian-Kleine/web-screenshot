// swift-tools-version: 6.2
import PackageDescription

// The native macOS front end. It runs the Rust binary (`web-screenshot --serve`) as its
// capture backend. Build the .app with ./build-app.sh, or `swift run` during development.
let package = Package(
    name: "WebScreenshot",
    platforms: [.macOS(.v26)],
    targets: [
        .executableTarget(name: "WebScreenshot", path: "Sources/WebScreenshot"),
    ]
)
