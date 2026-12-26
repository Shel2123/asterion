import SwiftUI

/// Country borders of Natural Earth in degrees, north up. Loaded once, from the program itself.
enum WorldOutline {
    static let path: Path = {
        guard let data = try? Data(contentsOf: AppResources.dataDirectory.appending(path: "world.json")),
            let rings = try? JSONDecoder().decode([[Int]].self, from: data)
        else { return Path() }
        return Path { path in
            for ring in rings {
                path.addLines(
                    stride(from: 0, to: ring.count - 1, by: 2).map {
                        CGPoint(x: Double(ring[$0]) / 100, y: -Double(ring[$0 + 1]) / 100)
                    })
                path.closeSubpath()
            }
        }
    }()
}
