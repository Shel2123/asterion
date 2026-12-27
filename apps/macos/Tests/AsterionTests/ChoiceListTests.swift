import AppKit
import SwiftUI
import Testing

@testable import Asterion

@MainActor
struct ChoiceListTests {
    final class Log { var rows: [Int] = [] }

    /// Clicks down the right edge of a form, far from the text.
    @Test func wholeRowTakesClicks() async throws {
        let log = Log()
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 500, height: 220),
            styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(
            rootView: Form {
                ChoiceList(items: [0, 1, 2, 3]) { log.rows.append($0) } label: { _ in Text("Я") }
            }
            .formStyle(.grouped))
        window.orderFrontRegardless()
        defer { window.close() }
        try await Task.sleep(for: .milliseconds(300))

        var hits: [Int?] = []
        for y in stride(from: 218.0, to: 0, by: -3) {
            log.rows = []
            for type in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
                let event = try #require(NSEvent.mouseEvent(
                    with: type, location: NSPoint(x: 440, y: y), modifierFlags: [],
                    timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                    context: nil, eventNumber: 0, clickCount: 1, pressure: 1))
                window.sendEvent(event)
                try await Task.sleep(for: .milliseconds(15))
            }
            #expect(log.rows.count <= 1)
            hits.append(log.rows.first)
        }
        let first = try #require(hits.firstIndex { $0 != nil })
        let last = try #require(hits.lastIndex { $0 != nil })
        let inside = hits[first...last]
        #expect(Set(inside.compactMap { $0 }) == [0, 1, 2, 3])
        #expect(inside.filter { $0 == nil }.count <= 3, "gaps: \(hits)")
        #expect(inside.compactMap { $0 } == inside.compactMap { $0 }.sorted())
        #expect(inside.count > 40, "rows are too thin: \(hits)")
    }
}
