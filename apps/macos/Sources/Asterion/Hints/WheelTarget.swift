import EngineBindings
import SwiftUI

/// A thing on the wheel that the mouse can point at.
struct WheelTarget {
    enum Thing {
        /// The position and the ring it is on.
        case body(Position, ring: UInt32)
        case cusp(UInt8, longitude: Double)
        case aspect(Aspect)
        case sign(Int)
    }

    enum Area {
        case spot(CGPoint, reach: Double)
        case line(CGPoint, CGPoint)
        /// Between two distances from the centre, on degrees of the wheel.
        case sector(center: CGPoint, radii: ClosedRange<Double>, turn: Double, width: Double)
    }

    let thing: Thing
    let area: Area

    /// How near a line the mouse must be, in points.
    private static let lineReach = 4.0

    func contains(_ point: CGPoint) -> Bool {
        switch area {
        case .spot(let center, let reach): return hypot(point.x - center.x, point.y - center.y) <= reach
        case .line(let a, let b):
            let (dx, dy) = (b.x - a.x, b.y - a.y)
            let length = dx * dx + dy * dy
            guard length > 0 else { return false }
            let part = min(max(((point.x - a.x) * dx + (point.y - a.y) * dy) / length, 0), 1)
            return hypot(point.x - a.x - part * dx, point.y - a.y - part * dy) <= Self.lineReach
        case .sector(let center, let radii, let turn, let width):
            guard radii.contains(hypot(point.x - center.x, point.y - center.y)) else { return false }
            // The wheel starts on the left and goes counterclockwise, while y grows downwards.
            let angle = atan2(center.y - point.y, point.x - center.x) * 180 / .pi - 180 - turn
            let passed = angle.truncatingRemainder(dividingBy: 360)
            return (passed < 0 ? passed + 360 : passed) < width
        }
    }
}

extension [WheelTarget] {
    /// Planets lie over lines, so the first match in the order of the list is the upper one.
    func at(_ point: CGPoint) -> WheelTarget? { first { $0.contains(point) } }
}
