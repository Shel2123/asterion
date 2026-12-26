import Foundation

enum AppResources {
    /// Inside the installed app the data is in Resources; `swift test` points at the repository.
    static var dataDirectory: URL {
        if let path = ProcessInfo.processInfo.environment["SOTIS_DATA_DIR"] {
            return URL(fileURLWithPath: path)
        }
        return Bundle.main.resourceURL!.appendingPathComponent("data")
    }

    static var ephemerisDirectory: URL { dataDirectory.appendingPathComponent("ephe") }
}
