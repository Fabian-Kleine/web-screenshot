import AppKit
import SwiftUI

@main
struct WebScreenshotApp: App {
    @NSApplicationDelegateAdaptor private var delegate: AppDelegate
    @State private var model = AppModel()

    var body: some Scene {
        Window("Web Screenshot", id: "main") {
            ContentView()
                .environment(model)
                .onAppear { delegate.model = model }
        }
        .defaultSize(width: 1280, height: 820)
        .windowToolbarStyle(.unified)
        .commands {
            CommandGroup(replacing: .newItem) {}
            CommandGroup(replacing: .saveItem) {
                Button("Save…") { model.save() }
                    .keyboardShortcut("s")
                    .disabled(model.current == nil)
            }
            CommandMenu("Capture") {
                Button("Capture") { Task { await model.capture() } }
                    .keyboardShortcut("r")
                    .disabled(!model.canCapture)
                Divider()
                Button("Copy Image") { model.copy() }
                    .keyboardShortcut("c", modifiers: [.command, .shift])
                    .disabled(model.current == nil)
                Button(model.actualSize ? "Zoom to Fit" : "Actual Size") { model.actualSize.toggle() }
                    .keyboardShortcut("0")
                    .disabled(model.current == nil)
            }
        }
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    @MainActor var model: AppModel?

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func applicationDidFinishLaunching(_ notification: Notification) {
        // `swift run` starts a bare executable: make it a regular app with a Dock icon.
        NSApp.setActivationPolicy(.regular)
        NSApp.activate()
    }

    @MainActor
    func applicationWillTerminate(_ notification: Notification) {
        model?.shutdown()
    }
}
