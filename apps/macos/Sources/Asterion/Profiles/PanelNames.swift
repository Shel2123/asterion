import EngineBindings

extension PanelContent {
    /// Panels of Sotis that are not here yet, by the names of its files.
    static func title(ofSotis name: String) -> String {
        [
            "ACG": "АстроКартоГрафия", "JYOTISH": "Джйотиш", "STAT_TABL": "Статусная таблица",
            "SPBAA": "Карта СПбАА", "TRADCHART": "Традиционная карта", "AUR_PRACRIT": "Аюрведа",
            "MATRIX": "Матрица", "BIORITM": "Биоритмы", "CHIN_STIH": "Фэншуй: стихии",
            "CHIN_SUDBA": "Фэншуй: судьба", "CHIN_GUA": "Фэншуй: гуа", "CHIN_UDACH": "Фэншуй: удача",
        ][name] ?? name
    }
}
