import EngineBindings
import Foundation

/// Positions on the wheel. The ascendant is on the left, the signs go counterclockwise.
struct WheelLayout {
    let ascendant: Double

    /// Direction in screen coordinates, where y grows downwards.
    func point(_ longitude: Double, radius: Double, center: CGPoint) -> CGPoint {
        let angle = (180 + longitude - ascendant) * .pi / 180
        return CGPoint(x: center.x + radius * cos(angle), y: center.y - radius * sin(angle))
    }

    /// Moves marks apart until neighbours are at least `gap` degrees from each other.
    /// The order around the circle stays, and marks move as little as possible.
    static func spread(_ longitudes: [Double], gap: Double) -> [Double] {
        guard longitudes.count > 1 else { return longitudes }
        let gap = min(gap, 360 / Double(longitudes.count))
        let order = longitudes.indices.sorted { longitudes[$0] < longitudes[$1] }
        var placed = order.map { longitudes[$0] }
        for _ in 0..<500 {
            var moved = 0.0
            for i in placed.indices {
                let next = (i + 1) % placed.count
                let wrap = next == 0 ? 360.0 : 0
                let shortage = gap - (placed[next] + wrap - placed[i])
                if shortage > 1e-6 {
                    placed[i] -= shortage / 2
                    placed[next] += shortage / 2
                    moved = max(moved, shortage)
                }
            }
            if moved < 0.01 { break }
        }
        var result = longitudes
        for (place, index) in order.enumerated() { result[index] = placed[place] }
        return result
    }
}
