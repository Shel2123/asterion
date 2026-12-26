import EngineBindings

/// What the name entered in `NameSheet` is for.
enum NamePrompt: Identifiable {
    case newFolder
    case newCollection
    case renameCollection(String)
    case rename(Client)

    var id: String { title + initial }

    var title: String {
        switch self {
        case .newFolder: "Новая папка"
        case .newCollection: "Новая база"
        case .renameCollection: "Переименовать базу"
        case .rename: "Переименовать"
        }
    }

    var initial: String {
        switch self {
        case .newFolder, .newCollection: ""
        case .renameCollection(let name): name
        case .rename(let client): client.name
        }
    }
}
