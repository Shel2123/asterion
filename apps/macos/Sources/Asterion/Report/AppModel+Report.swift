import AppKit
import EngineBindings
import UniformTypeIdentifiers

/// Printing the active chart and saving it as a file.
extension AppModel {
    private var report: ReportPages? {
        guard let tab = active, case .ready(let chart, let events) = tab.state else { return nil }
        let equal = UserDefaults.standard.object(forKey: WheelView.equalHousesKey) as? Bool ?? true
        return ReportPages(engine: engine, tab: tab, chart: chart, events: events, equalHouses: equal)
    }

    func printChart() {
        guard let report else { return }
        perform { try ReportRenderer.print(report) }
    }

    func savePDF() { save(as: .pdf, ReportRenderer.pdf) }
    func savePicture() { save(as: .png, ReportRenderer.picture) }

    func copyPicture() {
        guard let report else { return }
        perform {
            let png = try ReportRenderer.picture(report)
            pasteboard.clearContents()
            pasteboard.setData(png, forType: .png)
        }
    }

    private func save(as type: UTType, _ draw: (ReportPages) throws -> Data) {
        guard let report, let file = FilePanel.save(report.tab.tabTitle, as: type) else { return }
        perform { try draw(report).write(to: file, options: .atomic) }
    }
}
