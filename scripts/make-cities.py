"""Build data/cities.sqlite from GeoNames.
Usage: python3 -I make-cities.py GEONAMES_DIR OUT.sqlite
GEONAMES_DIR holds cities500.txt, alternateNamesV2.txt, admin1CodesASCII.txt, countryInfo.txt."""
import os, sqlite3, sys, unicodedata
src, out = sys.argv[1:]
rows = lambda f: (l.rstrip("\n").split("\t") for l in open(os.path.join(src, f), encoding="utf-8") if not l.startswith("#"))

def fold(s):
    """Must equal `fold` in crates/geo-time/src/cities.rs."""
    s = unicodedata.normalize("NFD", s.lower())
    s = "".join(c for c in s if unicodedata.category(c) != "Mn")
    return " ".join("".join(c if c.isalnum() else " " for c in s).split())

cities = {r[0]: r for r in rows("cities500.txt") if r[7] not in ("PPLX", "PPLH", "PPLQ", "PPLW")}
admin = {r[0]: (r[1], r[3]) for r in rows("admin1CodesASCII.txt")}
# Unicode CLDR names, as printed by Locale(identifier: "ru") on macOS.
country = dict(l.rstrip("\n").split("\t") for l in open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "countries-ru.tsv"), encoding="utf-8"))
country_en = {r[0]: r[4] for r in rows("countryInfo.txt")}
wanted = set(cities) | {i for _, i in admin.values()}
ru, search = {}, {}
for r in rows("alternateNamesV2.txt"):
    gid, lang, name = r[1], r[2], r[3]
    if gid not in wanted or lang not in ("ru", "en"): continue
    preferred, colloquial, historic = r[4] == "1", r[6] == "1", r[7] == "1"
    if gid in cities: search.setdefault(gid, set()).add(name)
    flagged = colloquial or historic
    # GeoNames marks the usual name of a few cities (Мурманск) as both preferred and colloquial.
    if lang == "ru" and (preferred or not flagged):
        # Plain preferred names first, then the lowest alternate name id, so the result is stable.
        key = (flagged, not preferred, int(r[0]))
        if gid not in ru or key < ru[gid][0]: ru[gid] = (key, name)
name_of = lambda gid, other: ru[gid][1] if gid in ru else other

if os.path.exists(out): os.remove(out)
db = sqlite3.connect(out)
db.executescript("""
PRAGMA page_size=4096;
CREATE TABLE city(id INTEGER PRIMARY KEY, name TEXT NOT NULL, latin TEXT NOT NULL, region TEXT NOT NULL,
  country TEXT NOT NULL, lat REAL NOT NULL, lon REAL NOT NULL, population INTEGER NOT NULL);
CREATE TABLE city_name(folded TEXT NOT NULL, city_id INTEGER NOT NULL, PRIMARY KEY(folded, city_id)) WITHOUT ROWID;
""")
for gid in sorted(cities, key=int):
    r = cities[gid]
    region = admin.get(f"{r[8]}.{r[10]}")
    db.execute("INSERT INTO city VALUES(?,?,?,?,?,?,?,?)", (int(gid), name_of(gid, r[1]), r[1],
        name_of(region[1], region[0]) if region else "", country.get(r[8]) or country_en.get(r[8], r[8]),
        float(r[4]), float(r[5]), int(r[14] or 0)))
    names = {fold(n) for n in search.get(gid, set()) | {r[1], r[2]}} - {""}
    db.executemany("INSERT INTO city_name VALUES(?,?)", [(n, int(gid)) for n in sorted(names)])
db.commit(); db.execute("VACUUM"); db.close()
print(len(cities), "cities", os.path.getsize(out), "bytes")
