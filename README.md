# Sotis для macOS

Движок на Rust со Swiss Ephemeris, интерфейс на SwiftUI. Работает без интернета.

    task setup          # проверить инструменты и данные
    task engine:test    # тесты движка
    task mac:test       # тесты связки со Swift
    task mac:run        # собрать и открыть программу
    task mac:demo       # то же с вымышленными записями, отдельно от ваших данных
    task db:generate    # пересоздать код запросов после правки queries.sql (нужен sqlc)

Код под AGPL-3.0: этого требует бесплатная лицензия Swiss Ephemeris.
Базы клиентов и другие личные данные в репозиторий не добавлять.
