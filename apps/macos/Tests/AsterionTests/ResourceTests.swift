import Foundation
import Testing

@testable import Asterion

@Suite struct ResourceTests {
    /// The result must not depend on how the system joins a relative URL with its base.
    @Test func theDataFolderHasAnAbsoluteAddress() throws {
        let app = URL(filePath: "/Applications/Asterion.app/", directoryHint: .isDirectory)
        let resources = try #require(URL(string: "Contents/Resources/", relativeTo: app))
        let data = AppResources.dataDirectory(in: resources)
        #expect(data.baseURL == nil)
        #expect(data.relativePath == "/Applications/Asterion.app/Contents/Resources/data")
    }
}
