"""Build independent expected values with the swetest program, for the charts shipped with Sotis.
Usage: python3 -I make-swetest-fixture.py SWETEST EPHE_DIR OUT.json"""
import json, subprocess, sys
from datetime import datetime, timezone
swetest, ephe, out = sys.argv[1:]
# name, UTC date, UTC time, latitude, longitude (public figures from Example.txt)
charts = [
    ("DeVito", "17.11.1944", "14:20:00", 40 + 13 / 60, -(74 + 2 / 60)),
    ("Helfgott", "18.5.1947", "22:24:00", -(37 + 49 / 60), 144 + 58 / 60),
    ("Roosevelt", "11.10.1884", "16:00:00", 40 + 42 / 60 + 51 / 3600, -(74 + 23 / 3600)),
    ("Thatcher", "13.10.1925", "09:00:00", 52 + 55 / 60, -39 / 60),
    ("Branson", "18.7.1950", "06:00:00", 51 + 28 / 60, 1 / 60),
]
def run(*a):
    r = subprocess.run([swetest, "-edir" + ephe, "-head", "-g,", *a], capture_output=True, text=True, check=True).stdout
    assert "Moshier" not in r and "error" not in r.lower(), r
    return [l.split(",") for l in r.splitlines() if l.strip()]
res = []
for name, date, time, lat, lon in charts:
    base = ["-b" + date, "-ut" + time, "-fPJl", "-eswe"]
    bodies = {}
    moment = datetime.strptime(date + " " + time, "%d.%m.%Y %H:%M:%S").replace(tzinfo=timezone.utc)
    # swetest prints the Julian day rounded to 0.4 s, so compute it here and only compare.
    jd = moment.timestamp() / 86400 + 2440587.5
    for code, key in zip("0123456789tA", "Sun Moon Mercury Venus Mars Jupiter Saturn Uranus Neptune Pluto NorthNode Lilith".split()):
        row = run(*base, "-p" + code, "-true", f"-topo{lon},{lat},0")[0]
        bodies[key] = float(row[2])
        assert abs(float(row[1]) - jd) < 1e-5
    houses = [float(r[2]) for r in run(*base, "-p", f"-house{lon},{lat},P") if r[0].strip().startswith("house")]
    assert len(houses) == 12
    res.append(dict(name=name, date=date, time=time, latitude=lat, longitude=lon, jd_ut=jd, bodies=bodies, cusps=houses))
json.dump(dict(source="swetest 2.10.04", charts=res), open(out, "w"), indent=1)
