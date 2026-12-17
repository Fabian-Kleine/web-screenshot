import SwiftUI

struct ContentView: View {
    @Environment(AppModel.self) private var model
    @State private var showInspector = true
    @FocusState private var urlFocused: Bool

    var body: some View {
        @Bindable var model = model

        NavigationSplitView {
            HistoryList()
                .navigationSplitViewColumnWidth(min: 180, ideal: 220, max: 320)
        } detail: {
            PreviewPane()
                .safeAreaInset(edge: .bottom, spacing: 0) { StatusBar() }
                .inspector(isPresented: $showInspector) {
                    SettingsForm()
                        .inspectorColumnWidth(min: 280, ideal: 310, max: 380)
                }
        }
        .navigationTitle("")
        .toolbar {
            ToolbarItem(placement: .principal) {
                TextField("example.com or localhost:3000", text: $model.settings.url)
                    .textFieldStyle(.roundedBorder)
                    .autocorrectionDisabled()
                    .focused($urlFocused)
                    .onSubmit { Task { await model.capture() } }
                    .frame(minWidth: 260, idealWidth: 460, maxWidth: 560)
                    .help("The page to capture. Press Return to capture.")
            }
            ToolbarItem(placement: .principal) {
                Button {
                    Task { await model.capture() }
                } label: {
                    if model.isCapturing {
                        ProgressView().controlSize(.small)
                    } else {
                        Label("Capture", systemImage: "camera.viewfinder")
                    }
                }
                .buttonStyle(.glassProminent)
                .disabled(!model.canCapture)
                .help("Capture the page (⌘R)")
            }

            ToolbarItemGroup(placement: .primaryAction) {
                ImageActions()
            }

            ToolbarSpacer(.fixed, placement: .primaryAction)

            ToolbarItem(placement: .primaryAction) {
                Button("Options", systemImage: "sidebar.right") { showInspector.toggle() }
                    .help(showInspector ? "Hide capture options" : "Show capture options")
            }
        }
        .task {
            urlFocused = true
            await model.start()
        }
        .frame(minWidth: 900, minHeight: 560)
    }
}

/// Zoom, copy, share and save for the shown capture.
struct ImageActions: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model

        Group {
            Picker("Zoom", selection: $model.actualSize) {
                Label("Zoom to Fit", systemImage: "arrow.down.right.and.arrow.up.left").tag(false)
                Label("Actual Size", systemImage: "1.magnifyingglass").tag(true)
            }
            .pickerStyle(.segmented)
            .help("Fit the window or show at actual size (⌘0)")

            Button("Copy", systemImage: "doc.on.doc") { model.copy() }
                .help("Copy the image (⇧⌘C)")

            if let current = model.current {
                ShareLink(item: current.fileURL)
            } else {
                Button("Share", systemImage: "square.and.arrow.up") {}
            }

            Button("Save…", systemImage: "square.and.arrow.down") { model.save() }
                .help("Save the image (⌘S)")
        }
        .disabled(model.current == nil)
    }
}

// MARK: - Sidebar

struct HistoryList: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model

        List(selection: $model.selection) {
            Section("This Session") {
                ForEach(model.history) { item in
                    HistoryRow(item: item)
                        .tag(item.id)
                        .contextMenu {
                            Button("Save…") { model.save(item) }
                            Button("Copy Image") { model.copy(item) }
                            ShareLink(item: item.fileURL)
                            Divider()
                            Button("Remove", role: .destructive) { model.remove(item) }
                        }
                }
            }
        }
        .onChange(of: model.selection) { _, id in
            if let item = model.history.first(where: { $0.id == id }) {
                model.show(item)
            }
        }
        .overlay {
            if model.history.isEmpty {
                ContentUnavailableView(
                    "No Captures",
                    systemImage: "photo.on.rectangle.angled",
                    description: Text("Captures from this session appear here.")
                )
                .controlSize(.small)
            }
        }
    }
}

struct HistoryRow: View {
    let item: Capture

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Group {
                if let thumbnail = item.thumbnail {
                    Image(nsImage: thumbnail)
                        .resizable()
                        .aspectRatio(contentMode: .fill)
                } else {
                    Rectangle().fill(.quaternary)
                }
            }
            .frame(height: 96)
            .frame(maxWidth: .infinity, alignment: .top)
            .clipShape(.rect(cornerRadius: 6))
            .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(.separator, lineWidth: 0.5))

            Text(item.host)
                .font(.callout)
                .lineLimit(1)
            Text("\(item.pixelWidth) × \(item.pixelHeight) · \(item.format.label)")
                .font(.caption)
                .foregroundStyle(.secondary)
                .monospacedDigit()
        }
        .padding(.vertical, 4)
        .help(item.url)
        .onDrag { NSItemProvider(contentsOf: item.fileURL) ?? NSItemProvider() }
    }
}

// MARK: - Preview

struct PreviewPane: View {
    @Environment(AppModel.self) private var model
    @Environment(\.displayScale) private var displayScale

    var body: some View {
        Group {
            if let item = model.current {
                GeometryReader { geo in
                    let size = displaySize(of: item, in: geo.size)
                    ScrollView(model.actualSize ? [.horizontal, .vertical] : .vertical) {
                        Image(nsImage: item.image)
                            .resizable()
                            .interpolation(.high)
                            .frame(width: size.width, height: size.height)
                            .shadow(color: .black.opacity(0.18), radius: 8, y: 2)
                            .padding(20)
                            .frame(minWidth: geo.size.width, minHeight: geo.size.height, alignment: .top)
                            .onDrag { NSItemProvider(contentsOf: item.fileURL) ?? NSItemProvider() }
                            .accessibilityLabel("Screenshot of \(item.url)")
                    }
                    .id(item.id)
                }
                .navigationSubtitle(item.summary)
            } else if let error = model.backendError {
                ContentUnavailableView {
                    Label("Backend Unavailable", systemImage: "exclamationmark.triangle")
                } description: {
                    Text(error)
                } actions: {
                    Button("Try Again") { Task { await model.start() } }
                }
            } else {
                ContentUnavailableView {
                    Label("No Capture Yet", systemImage: "camera.viewfinder")
                } description: {
                    Text("Enter a URL and press Capture. Full page captures taller than 16,384 px are stitched from tiles.")
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(nsColor: .underPageBackgroundColor))
    }

    /// Actual size shows one image pixel per screen pixel; fit never enlarges.
    private func displaySize(of item: Capture, in container: CGSize) -> CGSize {
        let natural = CGSize(width: CGFloat(item.pixelWidth) / displayScale, height: CGFloat(item.pixelHeight) / displayScale)
        if model.actualSize || natural.width <= 0 { return natural }
        let width = min(natural.width, max(container.width - 40, 1))
        return CGSize(width: width, height: natural.height * width / natural.width)
    }
}

// MARK: - Status

struct StatusBar: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Group {
            switch model.status {
            case .idle:
                EmptyView()
            case .starting:
                row { ProgressView().controlSize(.small); Text("Starting the capture backend…") }
            case .capturing(let url, let since):
                row {
                    ProgressView().controlSize(.small)
                    TimelineView(.periodic(from: since, by: 0.1)) { context in
                        Text("Capturing \(url)… \(context.date.timeIntervalSince(since).formatted(.number.precision(.fractionLength(1)))) s")
                            .monospacedDigit()
                            .lineLimit(1)
                            .truncationMode(.middle)
                    }
                }
            case .info(let text, let reveal):
                row {
                    Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
                    Text(text).lineLimit(1).truncationMode(.middle)
                    if let reveal {
                        Button("Show in Finder") { model.reveal(reveal) }
                            .buttonStyle(.link)
                    }
                }
            case .warning(let text):
                row {
                    Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange)
                    Text(text).lineLimit(2)
                }
            case .error(let text):
                row {
                    Image(systemName: "xmark.octagon.fill").foregroundStyle(.red)
                    Text(text).lineLimit(3).textSelection(.enabled)
                }
            }
        }
        .animation(.snappy, value: model.status)
    }

    private func row(@ViewBuilder _ content: () -> some View) -> some View {
        HStack(spacing: 8) { content() }
            .font(.callout)
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .frame(maxWidth: .infinity, alignment: .leading)
            .glassEffect(.regular, in: .rect(cornerRadius: 14))
            .padding(10)
            .transition(.move(edge: .bottom).combined(with: .opacity))
    }
}
