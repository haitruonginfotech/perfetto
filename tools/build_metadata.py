#!/usr/bin/env python3
"""Sinh app/assets/metadata.sqlite: tên game, thể loại, số người chơi, năm, hãng — để lọc trong RetroKit.

Nguồn:
  - Máy console: libretro-database (metadat/genre, maxusers, releaseyear, developer + dat tên), khoá theo CRC32 của file ROM.
  - Arcade: mã nguồn FBNeo (src/burn/drv), khoá theo tên bộ ROM (dino, kof98...): tên, bộ gốc, BIOS, năm, hãng,
    số người chơi, thể loại (cờ GBF_*).

Chạy: python3 tools/build_metadata.py      (cần git + mạng; ~1-2 phút)
"""
import os, re, sqlite3, subprocess, sys, tempfile, urllib.parse, urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, 'app', 'assets', 'metadata.sqlite')
RAW = 'https://raw.githubusercontent.com/libretro/libretro-database/master/'

CONSOLES = {
    'nes': 'Nintendo - Nintendo Entertainment System',
    'snes': 'Nintendo - Super Nintendo Entertainment System',
    'gb': 'Nintendo - Game Boy',
    'gbc': 'Nintendo - Game Boy Color',
    'gba': 'Nintendo - Game Boy Advance',
    'md': 'Sega - Mega Drive - Genesis',
    'sms': 'Sega - Master System - Mark III',
    'gg': 'Sega - Game Gear',
}

# Gom thể loại về một bộ khoá cố định để lọc; giao diện dịch khoá sang tiếng Việt.
GENRE_RULES = [
    ('fighting', r"fight(?!er)|versus|vs\.? ?fight|1 on 1|tournament fighting"),
    ('beatemup', r"beat.{0,3}em|brawler|scrolling fight"),
    ('shooter', r"shoot|shmup|gun|run.?gun|light gun"),
    ('platform', r"platform"),
    ('racing', r"racing|driving|race"),
    ('sports', r"sport|soccer|football|baseball|basketball|golf|tennis|hockey|wrestling|boxing|bowling|volleyball|ski|olympic"),
    ('puzzle', r"puzzle|tetris|match|logic|breakout|block|ball.?paddle"),
    ('rpg', r"rpg|role.?playing"),
    ('adventure', r"adventure|metroidvania"),
    ('strategy', r"strategy|tactic|war|simulation|sim\b|management"),
    ('action', r"action|maze|arcade"),
    ('board', r"board|card|casino|mahjong|quiz|trivia|party|minigame|educational|pinball"),
]

def genre_key(raw):
    if not raw:
        return None
    s = raw.lower()
    for key, pat in GENRE_RULES:
        if re.search(pat, s):
            return key
    return 'other'

def fetch(url):
    with urllib.request.urlopen(url, timeout=60) as r:
        return r.read().decode('utf-8', 'replace')

def norm_key(name):
    """Khoá so khớp gần đúng: bỏ thẻ (USA) [!], đuôi, dấu; "Zelda, The" -> "the zelda"."""
    t = re.sub(r'\.[A-Za-z0-9]{1,4}$', '', name or '')
    t = re.sub(r'[\(\[][^\)\]]*[\)\]]', ' ', t)
    m = re.match(r'^(.*?), The\b(.*)$', t.strip())
    if m:
        t = 'The ' + m.group(1) + m.group(2)
    return re.sub(r'[^a-z0-9]', '', t.lower())

def blocks(text):
    for block in re.findall(r'game \((.*?)\n\)', text, re.S):
        nm = re.search(r'\b(?:comment|name) "([^"]*)"', block)
        crcs = [c.upper() for c in re.findall(r'crc ([0-9A-Fa-f]{8})', block)]
        yield (nm.group(1) if nm else None), crcs, block

def field_of(block, field):
    m = re.search(r'\b%s\s+(?:"([^"]*)"|(\S+))' % field, block)
    if not m:
        return None
    return m.group(1) if m.group(1) is not None else m.group(2)

def consoles(db):
    """Gộp theo TÊN game (No-Intro): các file dat của libretro dùng CRC không thống nhất
    (có / không header), nên CRC chỉ dùng để tìm ra tên; thông tin gắn với tên."""
    for sid, dbname in CONSOLES.items():
        q = urllib.parse.quote(dbname)
        info = {}     # tên -> dict
        crc2name = {}
        def add(name, crcs):
            if not name:
                return None
            for c in crcs:
                crc2name.setdefault(c, name)
            return info.setdefault(name, {})
        for sub in ['metadat/no-intro', 'dat']:
            try:
                for name, crcs, _ in blocks(fetch(RAW + sub + '/' + q + '.dat')):
                    add(name, crcs)
            except Exception as e:
                print('  bỏ qua', sub, e)
        for sub, field, key in [('metadat/genre', 'genre', 'genre'), ('metadat/maxusers', 'users', 'players'),
                                ('metadat/releaseyear', 'releaseyear', 'year'), ('metadat/developer', 'developer', 'developer')]:
            try:
                for name, crcs, block in blocks(fetch(RAW + sub + '/' + q + '.dat')):
                    if not name:
                        name = next((crc2name[c] for c in crcs if c in crc2name), None)
                    d = add(name, crcs)
                    v = field_of(block, field)
                    if d is not None and v:
                        d.setdefault(key, v)
            except Exception as e:
                print('  bỏ qua', sub, e)
        rows = []
        for name, d in info.items():
            try:
                players = int(d['players']) if d.get('players') else None
            except ValueError:
                players = None
            rows.append((sid, name, norm_key(name), d.get('genre'), genre_key(d.get('genre')), players, d.get('year'), d.get('developer')))
        db.executemany('INSERT OR REPLACE INTO console VALUES (?,?,?,?,?,?,?,?)', rows)
        db.executemany('INSERT OR REPLACE INTO console_crc VALUES (?,?,?)', [(sid, c, n) for c, n in crc2name.items()])
        print('  %-5s %6d game, %6d CRC (có thể loại: %d, có số người: %d)' % (
            sid, len(rows), len(crc2name), sum(1 for r in rows if r[3]), sum(1 for r in rows if r[5])))

GBF = {
    0: 'Horizontal Shooter', 1: 'Vertical Shooter', 2: "Scrolling Beat'em Up", 3: 'Versus Fighting', 4: 'BIOS', 5: 'Breakout',
    6: 'Casino', 7: 'Ball & Paddle', 8: 'Maze', 9: 'Mini-Games', 10: 'Pinball', 11: 'Platform', 12: 'Puzzle', 13: 'Quiz',
    14: 'Sports', 15: 'Sports (Football)', 16: 'Misc', 17: 'Mahjong', 18: 'Racing', 19: 'Shooter', 20: 'Multi-Shooter',
    21: 'Action', 22: 'Run & Gun', 23: 'Strategy', 24: 'Vector', 25: 'RPG', 26: 'Simulation', 27: 'Adventure', 28: 'Card', 29: 'Board',
}

def c_str(tok):
    tok = tok.strip()
    if tok == 'NULL':
        return None
    m = re.match(r'L?"(.*)"$', tok, re.S)
    if not m:
        return None
    return m.group(1).replace('\\0', '').split('\\0')[0]

def arcade(db):
    tmp = tempfile.mkdtemp()
    src = os.path.join(tmp, 'fbneo')
    subprocess.check_call(['git', 'clone', '-q', '--depth', '1', '--filter=blob:none', '--sparse', 'https://github.com/finalburnneo/FBNeo', src])
    subprocess.check_call(['git', '-C', src, 'sparse-checkout', 'set', '--no-cone', '/src/burn/drv/'])
    rows = []
    pat = re.compile(r'struct BurnDriver\w*\s+\w+\s*=\s*\{(.*?)\};', re.S)
    for dp, _, files in os.walk(os.path.join(src, 'src', 'burn', 'drv')):
        for f in files:
            if not f.endswith('.cpp'):
                continue
            text = open(os.path.join(dp, f), encoding='latin-1').read()
            for body in pat.findall(text):
                # bỏ chú thích, tách theo dấu phẩy ngoài chuỗi
                body = re.sub(r'//[^\n]*', '', body)
                toks = re.findall(r'\s*(L?"(?:[^"\\]|\\.)*"|[^,]+)', body)
                toks = [t.strip() for t in toks if t.strip()]
                try:
                    name, parent, board, _samples, year = [c_str(t) if t.strip().startswith(('"', 'L"', 'NULL')) else None for t in toks[0:5]]
                    full = c_str(toks[5])
                    manu = c_str(toks[7])
                    hw_desc = c_str(toks[8])
                    flags_i = 13
                    flags = toks[flags_i]
                    players = int(toks[flags_i + 1])
                    genre_tok = toks[flags_i + 3]
                except (IndexError, ValueError):
                    continue
                if not name or 'BDF_GAME_WORKING' not in flags:
                    continue
                bits = [int(b) for b in re.findall(r'GBF_(\w+)', genre_tok) and []]
                genres = []
                for g in re.findall(r'GBF_(\w+)', genre_tok):
                    idx = {'HORSHOOT': 0, 'VERSHOOT': 1, 'SCRFIGHT': 2, 'VSFIGHT': 3, 'BIOS': 4, 'BREAKOUT': 5, 'CASINO': 6, 'BALLPADDLE': 7,
                           'MAZE': 8, 'MINIGAMES': 9, 'PINBALL': 10, 'PLATFORM': 11, 'PUZZLE': 12, 'QUIZ': 13, 'SPORTSMISC': 14,
                           'SPORTSFOOTBALL': 15, 'MISC': 16, 'MAHJONG': 17, 'RACING': 18, 'SHOOT': 19, 'MULTISHOOT': 20, 'ACTION': 21,
                           'RUNGUN': 22, 'STRATEGY': 23, 'VECTOR': 24, 'RPG': 25, 'SIM': 26, 'ADV': 27, 'CARD': 28, 'BOARD': 29}.get(g)
                    if idx is not None:
                        genres.append(GBF[idx])
                if 'BIOS' in genres:
                    continue
                g = ', '.join(genres) if genres else None
                clean = re.sub(r'\s*\([^)]*\)', '', full or name).strip().split(' / ')[0].strip()
                rows.append((name.lower(), (parent or '').lower() or None, (board or '').lower() or None, clean, full, g, genre_key(g),
                             players, year, manu, hw_desc))
    db.executemany('INSERT OR REPLACE INTO arcade VALUES (?,?,?,?,?,?,?,?,?,?,?)', rows)
    print('  arcade %d bộ ROM' % len(rows))

def main():
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    if os.path.exists(OUT):
        os.remove(OUT)
    db = sqlite3.connect(OUT)
    db.executescript('''
        CREATE TABLE console (system TEXT, name TEXT, key TEXT, genre TEXT, genre_key TEXT, players INTEGER, year TEXT, developer TEXT,
                              PRIMARY KEY (system, name));
        CREATE INDEX console_key ON console(system, key);
        CREATE TABLE console_crc (system TEXT, crc TEXT, name TEXT, PRIMARY KEY (system, crc));
        CREATE TABLE arcade (name TEXT PRIMARY KEY, parent TEXT, bios TEXT, title TEXT, full_title TEXT, genre TEXT, genre_key TEXT,
                             players INTEGER, year TEXT, developer TEXT, hardware TEXT);
        CREATE TABLE info (k TEXT PRIMARY KEY, v TEXT);
    ''')
    print('Console (libretro-database):')
    consoles(db)
    print('Arcade (FBNeo):')
    arcade(db)
    import datetime
    db.execute("INSERT INTO info VALUES ('built', ?)", (datetime.date.today().isoformat(),))
    db.commit()
    db.execute('VACUUM')
    db.close()
    print('Xong: %s (%.1f MB)' % (OUT, os.path.getsize(OUT) / 1048576))

if __name__ == '__main__':
    main()
