"""Makes src/map/world.bin, the light map of the program: countries, regions of the world, districts of Uzbekistan, cities.
Run by hand when the sources change: python3 make.py <folder with the sources> <world.bin>
Only names of cities, from the full list of places and cities.txt; areas and points stay as they are: python3 make.py cities <folder with the sources> <world.bin>
The present file was made in two steps: areas and points by the first way (SWAPPED was put right in it afterwards), Russian and Uzbek names of cities by the second one.
Sources (names of files as they come):
  ne_50m_admin_0_countries.geojson, ne_10m_admin_1_states_provinces.geojson, ne_10m_populated_places_simple.geojson,
  ne_10m_populated_places.geojson (the same cities with names in many languages, those come from Wikidata)
      Natural Earth, public domain, github.com/nvkelso/natural-earth-vector
  territories.json  names of countries in Uzbek: Unicode CLDR, Unicode-3.0
  districts.js      dist/index.js of npm react-uzbekistan-map 0.1.0 (MIT); boundaries: geoBoundaries UZB ADM2, UN OCHA ROCCA, CC BY 3.0 IGO
  districts.txt     names of districts, ours
  cities.txt        Uzbek names of cities and corrections of Russian ones, ours
The file: "RMAP1", then zlib of records. Numbers are LEB128, coordinates zigzag differences of thousandths of a degree.
  kind (1 country, 2 region, 3 district, 4 city), code, parent, name en, ru, uz (each ends with 0), then for areas the number of polygons,
  for each the number of rings, for each the number of points and the points; for a city one point and its rank (0 is the greatest)."""
import json, math, re, sys, zlib
from pathlib import Path

def thin(ring, t):
    """Douglas-Peucker: drops points nearer than t degrees to the line."""
    if len(ring) < 5: return ring
    keep = {0, len(ring) // 2, len(ring) - 1}; todo = [(0, len(ring) // 2), (len(ring) // 2, len(ring) - 1)]
    while todo:
        a, b = todo.pop(); (x1, y1), (x2, y2) = ring[a][:2], ring[b][:2]; dx, dy = x2 - x1, y2 - y1; long = math.hypot(dx, dy); far, at = 0, 0
        for i in range(a + 1, b):
            x, y = ring[i][:2]; d = abs(dy * (x - x1) - dx * (y - y1)) / long if long else math.hypot(x - x1, y - y1)
            if d > far: far, at = d, i
        if far > t: keep.add(at); todo += [(a, at), (at, b)]
    return [ring[i] for i in sorted(keep)]

class Out(bytearray):
    def num(self, v):
        while v > 127: self.append(v & 127 | 128); v >>= 7
        self.append(v)
    def text(self, *names):
        for n in names: self.extend((n or '').encode() + b'\0')
    def points(self, ring):
        px = py = 0
        for p in ring:
            x, y = round(p[0] * 1000), round(p[1] * 1000)
            for v in (x - px, y - py): self.num(v << 1 if v >= 0 else (-v << 1) - 1)
            px, py = x, y
    def area(self, polygons, t):
        good = []
        for poly in polygons:
            rings = []
            for r in poly:
                q = []
                for p in thin(r, t):
                    p = (round(p[0], 3), round(p[1], 3))
                    if not q or q[-1] != p: q.append(p)
                if len(q) > 1 and q[0] == q[-1]: q.pop()
                if len(q) > 2: rings.append(q)
                elif not rings: break
            if rings: good.append(rings)
        self.num(len(good))
        for rings in good:
            self.num(len(rings))
            for q in rings: self.num(len(q)); self.points(q)
        return len(good)

def latin(s):
    """The new Uzbek alphabet from the old one."""
    s = re.sub('[‘’ʻʼ`]', "'", s)
    for a, b in (("O'", 'Ö'), ("o'", 'ö'), ("G'", 'Ğ'), ("g'", 'ğ'), ('SH', 'Ş'), ('Sh', 'Ş'), ('sh', 'ş'), ('CH', 'Ç'), ('Ch', 'Ç'), ('ch', 'ç')): s = s.replace(a, b)
    return s.replace("'", 'ʼ')

REGIONS = {'UZ-QR': 'Qoraqalpoğiston', 'UZ-AN': 'Andijon viloyati', 'UZ-BU': 'Buxoro viloyati', 'UZ-FA': 'Farğona viloyati', 'UZ-JI': 'Jizzax viloyati', 'UZ-NG': 'Namangan viloyati', 'UZ-NW': 'Navoiy viloyati', 'UZ-QA': 'Qaşqadaryo viloyati',
    'UZ-SA': 'Samarqand viloyati', 'UZ-SI': 'Sirdaryo viloyati', 'UZ-SU': 'Surxondaryo viloyati', 'UZ-TK': 'Toşkent şahri', 'UZ-TO': 'Toşkent viloyati', 'UZ-XO': 'Xorazm viloyati'}

# Natural Earth calls the city by the code of the region around it and the other way round
SWAPPED = {'RU-MOS': 'RU-MOW', 'RU-MOW': 'RU-MOS'}

def city_names(src):
    """The country, the name, the point and the rank of a city: its Russian and Uzbek names."""
    ours, out = {}, {}
    for l in (Path(__file__).parent / 'cities.txt').read_text().splitlines():
        if l and l[0] != '#': iso, name, uz, *ru = l.split('|'); assert (iso, name) not in ours, l; ours[iso, name] = (uz, ru[0] if ru else '')
    left = set(ours)
    for f in json.loads((Path(src) / 'ne_10m_populated_places.geojson').read_text())['features']:
        p = f['properties']; iso, name, (x, y) = p['ISO_A2'], p['NAME'], f['geometry']['coordinates']
        uz, ru = ours.get((iso, name), ('', '')); left.discard((iso, name))
        out[iso, name, round(x * 1000), round(y * 1000), p['SCALERANK']] = ('' if ru == '-' else ru or p['NAME_RU'] or '', uz)
    assert not left, left
    return out

def put_city(o, names, iso, name, x, y, rank, count):
    ru, uz = names.get((iso, name, x, y, rank), ('', ''))
    o.num(4); o.text('', iso, name, ru, uz); o.points([(x / 1000, y / 1000)]); o.num(rank)
    for k, n in ((4, name), ('ru', ru), ('uz', uz)): count[k] = count.get(k, 0) + bool(n)

def save(o, to, count): z = b'RMAP1' + zlib.compress(bytes(o), 9); Path(to).write_bytes(z); print(count, len(o), len(z))

def cities(src, to):
    """Puts names of cities into a ready file."""
    raw = zlib.decompress(Path(to).read_bytes()[5:]); names = city_names(src); o = Out(); count = {}; at = 0
    def num():
        nonlocal at; v = s = 0
        while True:
            b = raw[at]; at += 1; v |= (b & 127) << s; s += 7
            if b < 128: return v
    def step(): v = num(); return -(v + 1 >> 1) if v & 1 else v >> 1
    def text(): nonlocal at; end = raw.index(0, at); t = raw[at:end].decode(); at = end + 1; return t
    while at < len(raw):
        kind = num(); code, parent, en, ru, uz = [text() for _ in range(5)]
        if kind == 4: x, y = step(), step(); put_city(o, names, parent, en, x, y, num(), count); continue
        begin = at
        for _ in range(num()):
            for _ in range(num()):
                for _ in range(2 * num()): num()
        o.num(kind); o.text(code, parent, en, ru, uz); o += raw[begin:at]; count[kind] = count.get(kind, 0) + 1
    save(o, to, count)

def main(src, to):
    src = Path(src); o = Out(); count = {}
    read = lambda n: json.loads((src / n).read_text())
    polys = lambda g: g['coordinates'] if g['type'] == 'MultiPolygon' else [g['coordinates']]
    uz = read('territories.json')['main']['uz']['localeDisplayNames']['territories']
    known = set()
    for f in read('ne_50m_admin_0_countries.geojson')['features']:
        p = f['properties']; code = p['ISO_A2_EH'] if p['ISO_A2_EH'] != '-99' else p['ADM0_A3']
        o.num(1); o.text(code, '', p['NAME_EN'], p['NAME_RU'], latin(uz.get(code, ''))); o.area(polys(f['geometry']), .01); known.add(code); count[1] = count.get(1, 0) + 1
    for f in read('ne_10m_admin_1_states_provinces.geojson')['features']:
        p = f['properties']; code = p['iso_3166_2'] or p['adm1_code']
        if not f['geometry']: continue
        parent = p['iso_a2'] if p['iso_a2'] in known else p['adm0_a3']
        code = SWAPPED.get(code, code)
        o.num(2); o.text(code, parent, p['name_en'] or p['name'], p['name_ru'], REGIONS.get(code, '')); o.area(polys(f['geometry']), .01); count[2] = count.get(2, 0) + 1
    js = (src / 'districts.js').read_text(); js = js[js.index('districtShapes = {'):]
    names = {}
    for l in (Path(__file__).parent / 'districts.txt').read_text().splitlines():
        head, *rest = l.split('|')
        for x in rest: k, u, r = x.split(' '); names[f'UZ-{head}-{k}'] = (u.replace('_', ' '), r.replace('_', ' '))
    scale, tx, ty = 3343.6624833383376, -3267.8471157240906, 2997.229057903864
    back = lambda x, y: ((x - tx) / scale * 180 / math.pi, (2 * math.atan(math.exp((ty - y) / scale)) - math.pi / 2) * 180 / math.pi)
    for m in re.finditer(r'"id": "(UZ-..)-([^"]*)",\s*"name": "([^"]*)",\s*"d": "([^"]*)"', js):
        code = f'{m[1]}-{m[2]}'; u, r = names.pop(code); en = m[3].encode().decode('unicode_escape').replace('а', 'a')
        rings = [[back(*map(float, q.split(','))) for q in re.split('[ML]', part) if q] for part in m[4].split('Z') if part]
        o.num(3); o.text(code, m[1], en, r, u); o.area([[q] for q in rings], .001); count[3] = count.get(3, 0) + 1
    assert not names, names
    names = city_names(src)
    for f in read('ne_10m_populated_places_simple.geojson')['features']:
        p = f['properties']; x, y = f['geometry']['coordinates']; put_city(o, names, p['iso_a2'], p['name'], round(x * 1000), round(y * 1000), p['scalerank'], count)
    save(o, to, count)

if sys.argv[1] == 'cities': cities(*sys.argv[2:])
else: main(*sys.argv[1:])
