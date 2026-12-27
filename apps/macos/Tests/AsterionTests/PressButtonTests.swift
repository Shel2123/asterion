import AppKit
import SwiftUI
import Testing

@testable import Asterion

@MainActor
struct PressButtonTests {
    final class Counter { var count = 0 }

    @Test func actsOnceBeforeTheMouseButtonIsReleased() async throws {
        let counter = Counter()
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 100),
            styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(
            rootView: ScrollView(.horizontal) {
                Button { counter.count += 1 } label: { Color.gray.frame(width: 200, height: 100) }
                    .buttonStyle(PressButtonStyle())
            })
        window.orderFrontRegardless()
        defer { window.close() }
        try await Task.sleep(for: .milliseconds(200))

        func send(_ type: NSEvent.EventType, x: Double) async throws {
            let event = try #require(NSEvent.mouseEvent(
                with: type, location: NSPoint(x: x, y: 50), modifierFlags: [],
                timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                context: nil, eventNumber: 0, clickCount: 1, pressure: 1))
            window.sendEvent(event)
            try await Task.sleep(for: .milliseconds(200))
        }

        try await send(.leftMouseDown, x: 100)
        #expect(counter.count == 1)
        try await send(.leftMouseDragged, x: 104)
        try await send(.leftMouseUp, x: 104)
        #expect(counter.count == 1)
        try await send(.leftMouseDown, x: 100)
        #expect(counter.count == 2)
        try await send(.leftMouseUp, x: 100)
    }
}
