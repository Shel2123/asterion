import EngineBindings
import Foundation

/// Positions on the wheel. The ascendant is on the left, the signs go counterclockwise.
struct WheelLayout {
    /// Twelve longitudes. With equal houses every house takes 30° of the wheel and the signs
    /// stretch, as in Sotis. Otherwise the signs are equal.
    let cusps: [Double]
    let equalHouses: Bool
    /// What stands on the left when the signs are equal. Nil for the ascendant.
    var start: Double?

    /// Degrees from the ascendant along the wheel, 0..<360.
    func turn(_ longitude: Double) -> Double {
        let ahead = { (a: Double, b: Double) in
            let d = (a - b).truncatingRemainder(dividingBy: 360)
            return d < 0 ? d + 360 : d
        }
        guard equalHouses else { return ahead(longitude, start ?? cusps[0]) }
        for house in cusps.indices {
            let width = ahead(cusps[(house + 1) % 12], cusps[house])
            let passed = ahead(longitude, cusps[house])
            if passed < width { return (Double(house) + passed / width) * 30 }
        }
        return 0
    }

    /// Direction in screen coordinates, where y grows downwards.
    func point(turn: Double, radius: Double, center: CGPoint) -> CGPoint {
        let angle = (180 + turn) * .pi / 180
        return CGPoint(x: center.x + radius * cos(angle), y: center.y - radius * sin(angle))
    }

    func point(_ longitude: Double, radius: Double, center: CGPoint) -> CGPoint {
        point(turn: turn(longitude), radius: radius, center: center)
    }

    /// The same on a line from 0 to `length`, for the ruler of degrees.
    static func spread(_ places: [Double], gap: Double, length: Double) -> [Double] {
        let order = places.indices.sorted { places[$0] < places[$1] }
        var placed = order.map { places[$0] }
        for i in placed.indices.dropFirst() { placed[i] = max(placed[i], placed[i - 1] + gap) }
        if let last = placed.indices.last {
            placed[last] = min(placed[last], length)
            for i in placed.indices.dropLast().reversed() { placed[i] = min(placed[i], placed[i + 1] - gap) }
        }
        var result = places
        for (place, index) in order.enumerated() { result[index] = placed[place] }
        return result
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
