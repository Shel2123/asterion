import EngineBindings
import SwiftUI

/// The charts of the tab in the order of their rings. A click shows the tables of a chart.
struct SetBar: View {
    let model: AppModel
    let tab: OpenChart

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 6) {
                ForEach(tab.members.enumerated().map { ($0.offset, $0.element) }, id: \.1.id) { ring, member in
                    chip(member, ring)
                }
                Button("Добавить карту", systemImage: "plus") { model.sheet = .addition(tab) }
                    .buttonStyle(.borderless)
                    .padding(.leading, 4)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
        }
        .scrollIndicators(.never)
        .background(Palette.ring)
    }

    private func chip(_ member: SetMember, _ ring: Int) -> some View {
        let isSelected = member.id == tab.selectedID
        return HStack(spacing: 0) {
            Button {
                model.select(member.id, in: tab)
            } label: {
                HStack(spacing: 6) {
                    Circle().fill(Palette.chart(ring)).frame(width: 9, height: 9)
                    VStack(alignment: .leading, spacing: 0) {
                        Text(member.kind.shortTitle).font(.system(size: 10)).foregroundStyle(.secondary)
                        Text(member.titleBesideKind).font(.system(size: 12, weight: .medium)).lineLimit(1)
                            .frame(maxWidth: 170, alignment: .leading)
                            .fixedSize(horizontal: true, vertical: false)
                    }
                    if member.calculated?.isInStyle == false {
                        Text("Нет в этом стиле").font(.system(size: 10)).foregroundStyle(.secondary)
                            .help("В выбранном стиле нет карт такого типа. Орбисы у карты прежние")
                    }
                    if member.chart == nil {
                        Image(systemName: "exclamationmark.triangle").foregroundStyle(Palette.hard)
                            .accessibilityLabel("Не рассчитана")
                    }
                }
                .padding(.leading, 9)
                .padding(.vertical, 4)
            }
            .buttonStyle(PressButtonStyle())
            Menu("Действия с картой", systemImage: "ellipsis") {
                Button("Изменить…") {
                    model.select(member.id, in: tab)
                    model.sheet = .edit(tab)
                }
                Button("На кольцо внутрь") { model.moveRing(member.id, by: -1, in: tab) }.disabled(ring == 0)
                Button("На кольцо наружу") { model.moveRing(member.id, by: 1, in: tab) }
                    .disabled(ring == tab.members.count - 1)
                Divider()
                Button("Убрать") { model.remove(member.id, from: tab) }
            }
            .labelStyle(.iconOnly)
            .menuStyle(.borderlessButton)
            .menuIndicator(.hidden)
            .frame(width: 26)
        }
        .background(isSelected ? Color.accentColor.opacity(0.2) : Palette.paper, in: .rect(cornerRadius: 7))
        .overlay { RoundedRectangle(cornerRadius: 7).strokeBorder(Palette.line.opacity(0.6)) }
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}
