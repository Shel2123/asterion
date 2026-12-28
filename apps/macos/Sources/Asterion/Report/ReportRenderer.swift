import AppKit
import PDFKit
import SwiftUI

@MainActor
enum ReportRenderer {
    enum Failure: LocalizedError {
        case notDrawn
        var errorDescription: String? { "Не удалось нарисовать карту." }
    }

    /// Text and lines stay vector.
    static func pdf(_ report: ReportPages) throws -> Data {
        let data = NSMutableData()
        var box = CGRect(x: 0, y: 0, width: PaperSize.width, height: PaperSize.height)
        guard let consumer = CGDataConsumer(data: data),
            let context = CGContext(consumer: consumer, mediaBox: &box, nil)
        else { throw Failure.notDrawn }
        // Paper is always light, whatever the screen is.
        var isDrawn = true
        inLightAppearance {
            for page in report.pages {
                let renderer = ImageRenderer(content: page)
                renderer.proposedSize = ProposedViewSize(box.size)
                var drew = false
                renderer.render { _, draw in
                    context.beginPDFPage(nil)
                    draw(context)
                    context.endPDFPage()
                    drew = true
                }
                isDrawn = isDrawn && drew
            }
        }
        context.closePDF()
        guard isDrawn else { throw Failure.notDrawn }
        return data as Data
    }

    /// The first page as a picture, three times finer than the screen.
    static func picture(_ report: ReportPages) throws -> Data {
        var image: CGImage?
        inLightAppearance {
            guard let page = report.pages.first else { return }
            let renderer = ImageRenderer(content: page)
            renderer.scale = 3
            image = renderer.cgImage
        }
        guard let image, let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
        else { throw Failure.notDrawn }
        return png
    }

    static func print(_ report: ReportPages) throws {
        guard let document = PDFDocument(data: try pdf(report)) else { throw Failure.notDrawn }
        let info = NSPrintInfo.shared.copy() as? NSPrintInfo ?? NSPrintInfo()
        info.orientation = .portrait
        guard let operation = document.printOperation(for: info, scalingMode: .pageScaleDownToFit, autoRotate: false)
        else { throw Failure.notDrawn }
        operation.jobTitle = report.tab.tabTitle
        operation.run()
    }

    private static func inLightAppearance(_ draw: () -> Void) {
        (NSAppearance(named: .aqua) ?? .currentDrawing()).performAsCurrentDrawingAppearance(draw)
    }
}
