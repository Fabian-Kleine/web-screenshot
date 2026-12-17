import SwiftUI

/// The capture options, in the inspector.
struct SettingsForm: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model

        Form {
            Section("Viewport") {
                Picker("Device", selection: Binding(get: { model.settings.device }, set: { model.chooseDevice($0) })) {
                    ForEach(model.devices) { device in
                        Text(device.label).tag(device.id)
                    }
                    Divider()
                    Text("Custom").tag("custom")
                }

                NumberRow(
                    "Width", unit: "pt",
                    value: Binding(get: { model.settings.width }, set: { model.setSize(width: $0) }),
                    range: CaptureSettings.viewport, step: 10
                )
                NumberRow(
                    "Height", unit: "pt",
                    value: Binding(get: { model.settings.height }, set: { model.setSize(height: $0) }),
                    range: CaptureSettings.viewport, step: 10
                )

                Picker("Pixel Ratio", selection: $model.settings.scale) {
                    ForEach(1...4, id: \.self) { Text("\($0)×").tag($0) }
                }
                .pickerStyle(.segmented)
            }

            Section {
                Picker("Format", selection: $model.settings.format) {
                    ForEach(ImageFormat.allCases) { Text($0.label).tag($0) }
                }
                .pickerStyle(.segmented)

                if model.settings.format != .png {
                    LabeledContent("Quality") {
                        HStack {
                            Slider(value: $model.settings.quality, in: 1...100, step: 1)
                            Text(Int(model.settings.quality), format: .number)
                                .monospacedDigit()
                                .foregroundStyle(.secondary)
                                .frame(width: 28, alignment: .trailing)
                        }
                    }
                }

                Toggle(isOn: $model.settings.fullPage) {
                    Text("Full Page")
                    Text("Pages taller than 16,384 px are stitched from tiles.")
                }
                Toggle("Dark Mode", isOn: $model.settings.dark)
            } header: {
                Text("Output")
            } footer: {
                Text(model.estimate)
                    .foregroundStyle(.secondary)
                    .monospacedDigit()
            }

            Section("Timing") {
                NumberRow("Extra Delay", unit: "ms", value: $model.settings.delayMs, range: CaptureSettings.delay, step: 250)
                NumberRow("Load Timeout", unit: "s", value: $model.settings.timeoutS, range: CaptureSettings.timeout, step: 5)
            }
        }
        .formStyle(.grouped)
        .toggleStyle(.switch)
    }
}

/// A number field with a stepper and a unit, clamped to its range.
private struct NumberRow: View {
    let title: String
    let unit: String
    @Binding var value: Int
    let range: ClosedRange<Int>
    let step: Int

    init(_ title: String, unit: String, value: Binding<Int>, range: ClosedRange<Int>, step: Int) {
        self.title = title
        self.unit = unit
        self._value = value
        self.range = range
        self.step = step
    }

    var body: some View {
        LabeledContent(title) {
            HStack(spacing: 6) {
                TextField(title, value: Binding(get: { value }, set: { value = $0.clamped(to: range) }), format: .number.grouping(.never))
                    .labelsHidden()
                    .multilineTextAlignment(.trailing)
                    .monospacedDigit()
                    .frame(width: 64)
                Text(unit)
                    .foregroundStyle(.secondary)
                    .frame(width: 20, alignment: .leading)
                Stepper(title, value: $value, in: range, step: step)
                    .labelsHidden()
            }
        }
    }
}
