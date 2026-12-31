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
        return Bundle.main.resourceURL.map(dataDirectory(in:)) ?? URL(filePath: "data")
    }

    /// The bundle gives its resources as a path relative to the app. Some versions of macOS
    /// leave the app out of `path()` of such a URL, so it is made absolute first.
    static func dataDirectory(in resources: URL) -> URL {
        resources.absoluteURL.appending(path: "data")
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
