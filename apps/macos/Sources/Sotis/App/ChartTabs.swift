import SwiftUI

struct ChartTabs: View {
    @Bindable var model: AppModel
    @State private var closing: OpenChart?

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 4) {
                ForEach(model.tabs) { tab in item(tab) }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
        }
        .scrollIndicators(.never)
        .confirmationDialog(
            "Закрыть «\(closing?.title ?? "")»?", isPresented: $closing.isPresent, presenting: closing
        ) { tab in
            Button("Записать в базу и закрыть") {
                model.writeToDatabase(tab)
                if !tab.isUnsaved { model.close(tab) }
            }
            Button("Закрыть без записи", role: .destructive) { model.close(tab) }
        } message: { _ in
            Text("Изменения не записаны в базу данных.")
        }
    }

    private func item(_ tab: OpenChart) -> some View {
        let isActive = tab.id == model.activeID
        return HStack(spacing: 0) {
            Button {
                model.activeID = tab.id
            } label: {
                HStack(spacing: 5) {
                    if tab.isUnsaved {
                        Circle().fill(.secondary).frame(width: 6, height: 6)
                            .help("Не записано в базу").accessibilityLabel("Не записано в базу")
                    }
                    Text(tab.title).lineLimit(1).frame(maxWidth: 180)
                        .fixedSize(horizontal: true, vertical: false)
                }
                .padding(.leading, 10)
                .padding(.trailing, 6)
                .padding(.vertical, 5)
            }
            .buttonStyle(PressButtonStyle())
            Button("Закрыть \(tab.title)", systemImage: "xmark") {
                if tab.isUnsaved { closing = tab } else { model.close(tab) }
            }
            .labelStyle(.iconOnly)
            .font(.caption2)
            .foregroundStyle(.secondary)
            .buttonStyle(.plain)
            .padding(.trailing, 10)
        }
        .background(isActive ? Color.accentColor.opacity(0.2) : Palette.ring, in: .rect(cornerRadius: 7))
        .accessibilityAddTraits(isActive ? .isSelected : [])
    }
}
