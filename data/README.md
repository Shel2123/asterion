# Bundled data

- `ephe/`: Swiss Ephemeris files for 1200–2399, from github.com/aloistr/swisseph, commit 7311318f62f59e7b91d2021415d80cbcd86579e0 (library 2.10.04). `SHA256SUMS` is checked by `task verify-data`.
- `cities.sqlite`: cities and names from GeoNames (CC BY 4.0), built by `scripts/make-cities.py`.
- `world.json`: country borders from Natural Earth 5.1.2 (public domain), rings of longitude and latitude in hundredths of a degree.
