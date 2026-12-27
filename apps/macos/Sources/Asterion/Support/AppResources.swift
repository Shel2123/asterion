import Foundation

enum AppResources {
    static var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "для проверки"
    }

    /// Inside the installed app the data is in Resources; `swift test` points at the repository.
    static var dataDirectory: URL {
        if let path = ProcessInfo.processInfo.environment["ASTERION_DATA_DIR"] {
            return URL(filePath: path)
        }
        return Bundle.main.resourceURL?.appending(path: "data") ?? URL(filePath: "data")
    }

    /// The user's own data. `ASTERION_HOME` lets a trial run stay away from it.
    static func userDirectory() throws -> URL {
        let directory =
            if let path = ProcessInfo.processInfo.environment["ASTERION_HOME"] {
                URL(filePath: path)
            } else {
                URL.applicationSupportDirectory.appending(path: "Asterion")
            }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return directory
    }
}
