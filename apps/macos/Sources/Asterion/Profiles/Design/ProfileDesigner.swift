import EngineBindings
import SwiftUI

/// The window where a profile is made: screens above, panels in the middle, properties on the right.
struct ProfileDesigner: View {
    let model: AppModel
    @Bindable var design: ProfileDesign
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            screens
            Divider()
            HStack(spacing: 0) {
                VStack(spacing: 8) {
                    tools
                    DesignCanvas(model: model, design: design)
                }
                .padding(10)
                Divider()
                Form {
                    if let panel = design.panel {
                        PanelInspector(model: model, design: design, panel: panel)
                    } else {
                        about
                        DesignSlots(model: model, design: design)
                    }
                }
                .formStyle(.grouped)
                .frame(width: 330)
            }
        }
        .frame(width: 1120, height: 680)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) { Button("Отмена") { dismiss() } }
            ToolbarItem(placement: .confirmationAction) { Button("Сохранить") { if model.save(design) { dismiss() } } }
        }
        .interactiveDismissDisabled(!design.past.isEmpty)
    }

    private var screens: some View {
        HStack(spacing: 4) {
            ScrollView(.horizontal) {
                HStack(spacing: 4) {
                    ForEach(design.profile.screens.indices, id: \.self) { index in
                        let isShown = index == design.screen
                        Button { design.show(index) } label: {
                            Text(design.profile.screenTitle(index)).lineLimit(1)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 4)
                        }
                        .buttonStyle(PressButtonStyle())
                        .background(isShown ? Color.accentColor.opacity(0.2) : .clear, in: .rect(cornerRadius: 6))
                        .accessibilityAddTraits(isShown ? .isSelected : [])
                    }
                }
            }
            .scrollIndicators(.never)
            Group {
                screenButton("Экран левее", image: "arrow.left") { model.perform { try design.moveScreen(by: -1) } }
                    .disabled(design.screen == 0)
                screenButton("Экран правее", image: "arrow.right") { model.perform { try design.moveScreen(by: 1) } }
                    .disabled(design.screen == design.profile.screens.count - 1)
                screenButton("Убрать экран", image: "minus") { model.perform { try design.removeScreen() } }
                    .disabled(design.profile.screens.count == 1)
                screenButton("Добавить экран", image: "plus") { model.perform { try design.addScreen() } }
            }
            .labelStyle(FixedIconStyle())
        }
        .padding(10)
    }

    /// A button without a visible title: the title is shown under the mouse and read by VoiceOver.
    private func screenButton(_ title: String, image: String, action: @escaping () -> Void) -> some View {
        Button(title, systemImage: image, action: action).help(title).accessibilityLabel(title)
    }

    private var tools: some View {
        HStack {
            Menu("Добавить панель", systemImage: "plus") {
                ForEach(PanelContent.choices.indices, id: \.self) { index in
                    let content = PanelContent.choices[index]
                    Button(content.title, systemImage: content.symbol) { model.perform { try design.add(content) } }
                }
            }
            .fixedSize()
            Button("Растянуть на весь экран") {
                model.perform { try design.apply(.fitScreen(screen: UInt32(design.screen))) }
            }
            .help("Панели вместе займут весь экран")
            Button("Убрать панель", systemImage: "trash") { model.perform { try design.removePanel() } }
                .labelStyle(.iconOnly)
                .keyboardShortcut(.delete, modifiers: .command)
                .help("Убрать выбранную панель, ⌘⌫")
                .disabled(design.panelID == nil)
            Spacer()
            Button("Отменить", systemImage: "arrow.uturn.backward", action: design.undo)
                .keyboardShortcut("z")
                .disabled(design.past.isEmpty)
            Button("Повторить", systemImage: "arrow.uturn.forward", action: design.redo)
                .keyboardShortcut("z", modifiers: [.command, .shift])
                .disabled(design.future.isEmpty)
        }
        .labelStyle(.titleAndIcon)
    }

    @ViewBuilder private var about: some View {
        Section("Профиль") {
            TextField("Название", text: text(\.name))
            TextField("Описание", text: text(\.description), axis: .vertical).lineLimit(2...5)
        }
        Section("Экран") {
            TextField("Название", text: Binding(get: { design.current.title }) { new in
                design.change { $0.screens[design.screen].title = new }
            })
            Text("Нажмите на панель, чтобы изменить её.").font(.caption).foregroundStyle(.secondary)
        }
    }

    private func text(_ field: WritableKeyPath<Profile, String>) -> Binding<String> {
        Binding(get: { design.profile[keyPath: field] }) { new in design.change { $0[keyPath: field] = new } }
    }
}

/// Buttons in a row are of one height whatever their symbols are.
private struct FixedIconStyle: LabelStyle {
    func makeBody(configuration: Configuration) -> some View { configuration.icon.frame(width: 14, height: 14) }
}
