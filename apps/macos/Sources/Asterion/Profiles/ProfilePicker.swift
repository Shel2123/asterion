import EngineBindings
import SwiftUI

/// The list of profiles with a search, for the active tab.
struct ProfilePicker: View {
    let model: AppModel
    let tab: OpenChart
    @State private var text = ""
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 8) {
            TextField("Найти профиль", text: $text).textFieldStyle(.roundedBorder)
            List {
                section("Встроенные", .builtIn)
                section("Свои", .own)
                section("Из Sotis", .sotis)
                if !model.damagedProfiles.isEmpty {
                    Section("Не читаются") {
                        ForEach(model.damagedProfiles, id: \.self) { Text($0).foregroundStyle(.secondary) }
                    }
                }
            }
            Button("Взять профили и стили из папки Sotis…") {
                dismiss()
                model.takeProfiles()
            }
        }
        .padding(10)
        .frame(width: 360, height: 480)
    }

    @ViewBuilder private func section(_ title: String, _ origin: OpenProfile.Origin) -> some View {
        let found = model.profiles.filter {
            $0.origin == origin && (text.isEmpty || $0.profile.name.localizedStandardContains(text))
        }
        if !found.isEmpty {
            Section(title) { ForEach(found, id: \.profile.name) { row($0) } }
        }
    }

    private func row(_ item: OpenProfile) -> some View {
        let isShown = item.origin == tab.profile.origin && item.profile.name == tab.profile.profile.name
        return Button {
            dismiss()
            model.choose(item, in: tab)
        } label: {
            HStack {
                VStack(alignment: .leading, spacing: 1) {
                    Text(item.profile.name)
                    if !item.profile.description.isEmpty {
                        Text(item.profile.description).font(.caption).foregroundStyle(.secondary).lineLimit(2)
                    }
                }
                Spacer()
                if isShown { Image(systemName: "checkmark").accessibilityLabel("Выбран") }
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(item.profile.description)
    }
}

/// Opens the list from the toolbar.
struct ProfileButton: View {
    let model: AppModel
    @State private var isOpen = false

    var body: some View {
        Button(model.active?.profile.profile.name ?? "Профиль", systemImage: "rectangle.3.group") { isOpen = true }
            .labelStyle(.titleAndIcon)
            .help("Профиль экрана")
            .disabled(model.active == nil)
            .popover(isPresented: $isOpen) {
                if let tab = model.active { ProfilePicker(model: model, tab: tab) }
            }
    }
}
