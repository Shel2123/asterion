import AppKit
import SwiftUI
import UniformTypeIdentifiers

/// The photograph of a client. It is kept next to the database under the number of the record.
struct PhotoPanel: View {
    let model: AppModel
    let member: SetMember
    @State private var photo: NSImage?

    var body: some View {
        Group {
            if let photo {
                Image(nsImage: photo).resizable().scaledToFit()
                    .clipShape(.rect(cornerRadius: 9))
                    .accessibilityLabel("Фотография: \(member.title)")
                    .contextMenu {
                        Button("Заменить…", action: choose)
                        Button("Убрать") { save(nil) }
                    }
            } else if member.client == nil {
                PanelNote(text: "Фотография есть только у записи из базы", symbol: "person.crop.square")
            } else {
                PanelNote(text: member.title, symbol: "person.crop.square", title: "Выбрать фото…", action: choose)
            }
        }
        .onChange(of: member.client?.id, initial: true) { photo = member.client.flatMap { model.photo(of: $0.id) } }
    }

    private func choose() { FilePanel.open([.image]).map(save) }

    private func save(_ file: URL?) {
        guard let id = member.client?.id else { return }
        model.perform { try model.setPhoto(file, of: id) }
        photo = model.photo(of: id)
    }
}

extension AppModel {
    private func photoFile(_ id: Int64) -> URL? { photos?.appending(path: "\(id).jpg") }

    func photo(of id: Int64) -> NSImage? { photoFile(id).flatMap { NSImage(contentsOf: $0) } }

    /// Keeps a copy, so the original may be moved or deleted. Nil removes the copy.
    func setPhoto(_ source: URL?, of id: Int64) throws {
        guard let photos, let file = photoFile(id) else { return }
        guard let source else { return try FileManager.default.removeItem(at: file) }
        guard let picture = NSImage(contentsOf: source)?.tiffRepresentation.flatMap(NSBitmapImageRep.init),
            let data = picture.representation(using: .jpeg, properties: [.compressionFactor: 0.9])
        else { throw CocoaError(.fileReadCorruptFile) }
        try FileManager.default.createDirectory(at: photos, withIntermediateDirectories: true)
        try data.write(to: file, options: .atomic)
    }
}
