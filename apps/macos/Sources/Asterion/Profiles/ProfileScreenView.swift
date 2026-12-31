import EngineBindings
import SwiftUI

/// The charts of a tab as its profile lays them out.
struct ProfileScreenView: View {
    let model: AppModel
    let tab: OpenChart

    var body: some View {
        let open = tab.profile
        VStack(spacing: 0) {
            if open.profile.screens.count > 1 {
                ScreenTabs(model: model, tab: tab)
                Divider()
            }
            GeometryReader { area in
                let placement = PanelPlacement(screen: open.current, size: area.size)
                ZStack(alignment: .topLeading) {
                    ForEach(open.current.panels, id: \.id) { panel in
                        let frame = placement.frame(panel)
                        PanelView(model: model, tab: tab, panel: panel)
                            .padding(3)
                            .frame(width: frame.width, height: frame.height)
                            .offset(x: frame.minX, y: frame.minY)
                    }
                }
                // Panels of another screen or profile start afresh.
                .id("\(open.origin) \(open.profile.name) \(open.screen)")
            }
            .padding(6)
        }
        .environment(\.fillsPanel, true)
        .background(Palette.ring)
    }
}

/// The screens of a profile.
struct ScreenTabs: View {
    let model: AppModel
    let tab: OpenChart

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 4) {
                ForEach(tab.profile.profile.screens.indices, id: \.self) { index in
                    let isShown = index == tab.profile.screen
                    Button { model.showScreen(index, in: tab) } label: {
                        Text(tab.profile.profile.screenTitle(index)).lineLimit(1)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 4)
                    }
                    .buttonStyle(PressButtonStyle())
                    .background(isShown ? Color.accentColor.opacity(0.2) : .clear, in: .rect(cornerRadius: 6))
                    .accessibilityAddTraits(isShown ? .isSelected : [])
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 4)
        }
        .scrollIndicators(.never)
    }
}

extension Profile {
    func screenTitle(_ index: Int) -> String {
        let title = screens[index].title.trimmingCharacters(in: .whitespaces)
        return title.isEmpty ? "Экран \(index + 1)" : title
    }
}
