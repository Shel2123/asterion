import EngineBindings
import SwiftUI

@main
struct SotisApp: App {
    var body: some Scene {
        WindowGroup("Sotis") {
            ContentView()
        }
    }
}

struct ContentView: View {
    private var text: String {
        do {
            let engine = try Engine(ephemerisDir: AppResources.ephemerisDirectory.path)
            let sun = try engine.sunLongitude(jdUt: 2_461_399.662_824, latitude: 55.7522, longitude: 37.6156)
            return "Солнце: \(sun)°"
        } catch {
            return "Ошибка: \(error)"
        }
    }

    var body: some View {
        Text(text).padding(40)
    }
}
