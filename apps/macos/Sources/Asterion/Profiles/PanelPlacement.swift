import CoreGraphics
import EngineBindings

/// Where the panels of a profile stand when its screen is stretched to the window.
struct PanelPlacement {
    let size: CGSize
    private let across: Double
    private let down: Double

    init(screen: ProfileScreen, size: CGSize) {
        self.size = size
        let extent = Self.extent(of: screen)
        across = size.width / extent.width
        down = size.height / extent.height
    }

    /// Some profiles were made on a bigger screen than they say; nothing may stay outside.
    static func extent(of screen: ProfileScreen) -> CGSize {
        let free = screen.panels.map(\.frame).filter { $0.side == .free }
        return CGSize(
            width: max(screen.width, free.map { $0.x + $0.width }.max() ?? 0),
            height: max(screen.height, free.map { $0.y + $0.height }.max() ?? 0))
    }

    /// The frame of a free panel that stands in this place of the window.
    func frame(at place: CGRect) -> PanelFrame {
        PanelFrame(
            side: .free, x: place.minX / across, y: place.minY / down, width: place.width / across,
            height: place.height / down)
    }

    func frame(_ panel: ProfilePanel) -> CGRect {
        let f = panel.frame
        let (width, height) = (f.width * across, f.height * down)
        return switch f.side {
        case .free: CGRect(x: f.x * across, y: f.y * down, width: width, height: height)
        case .left: CGRect(x: 0, y: 0, width: width, height: size.height)
        case .right: CGRect(x: size.width - width, y: 0, width: width, height: size.height)
        case .top: CGRect(x: 0, y: 0, width: size.width, height: height)
        case .bottom: CGRect(x: 0, y: size.height - height, width: size.width, height: height)
        case .whole: CGRect(origin: .zero, size: size)
        }
    }
}
