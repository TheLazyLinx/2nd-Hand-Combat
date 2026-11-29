"""Top-down WW1 officers: French (gold-braided kepi + Modele 1892 revolver)
and German (covered Pickelhaube + Mauser C96). Same 64x64 grid, pivot (32,40)."""
import math
from PIL import Image, ImageDraw, ImageFont
from sprites import (C, FW, FH, CX, CY, FRENCH, GERMAN, Sprite, seg, ellipse, rect,
                     outline, layer, along, hand, arm, draw_head, norm, UP)

INK = C('1e1b22')
GOLD = (C('fff0a0'), C('e0b840'), C('a07a20'))
SILVER = (C('ffffff'), C('d4d8de'), C('9aa0aa'))

FR_OFF = dict(FRENCH,
    coat=(C('4f5980'), C('2f3656'), C('1d2238')),        # dark blue officer's tunic
    leather=(C('a8703e'), C('7d4f28'), C('55341a')),
    case=(C('9a6a3a'), C('6e4824'), C('4a2f16')),
    binoc=(C('5a5a62'), C('2c2c32'), C('17171b')),
    gold=GOLD, guard=SILVER, knot=GOLD,
    gun=(C('b4bcc8'), C('7c8592'), C('4c535e')),
)
DE_OFF = dict(GERMAN,
    coat=(C('a9b08e'), C('83896a'), C('5c6049')),
    leather=(C('a8703e'), C('7d4f28'), C('55341a')),
    case=(C('9a6a3a'), C('6e4824'), C('4a2f16')),
    binoc=(C('5a5a62'), C('2c2c32'), C('17171b')),
    stock=(C('c79a62'), C('9a6c3c'), C('6b4722')),       # C96 wooden holster-stock
    silver=SILVER, guard=SILVER, knot=SILVER,
    gun=(C('b4bcc8'), C('7c8592'), C('4c535e')),
)

# ------------------------------------------------------------- equipment
def draw_body(sp, P, nation, sabre_sheathed, gun_holstered):
    def back(t):
        # scabbard hanging from the left hip, trailing behind
        seg(t, (24.5, 43.0), (21.5, 51.0), 0.6, P['guard'] if nation == 'de' else P['metal'])
        # map case on the left hip, binocular case behind the right hip
        rect(t, 24, 43, 26, 45, P['case'])
        if nation == 'fr':
            rect(t, 38, 42, 40, 45, P['leather'])            # 1892 holster
        else:
            seg(t, (38.5, 41.5), (40.5, 49.0), 1.2, P['stock'])  # C96 holster-stock
            seg(t, (38.5, 41.5), (39.2, 43.8), 1.2, P['leather'])
        rect(t, 30, 43, 32, 45, P['binoc'])
    layer(sp, back, INK)
    if sabre_sheathed:  # hilt at the hip, pointing forward
        def hilt(t):
            seg(t, (24.5, 43.0), (25.6, 40.5), 0.6, P['guard'])
            t.put(26, 40, P['knot'][0]); t.put(25, 41, P['knot'][1])
        layer(sp, hilt, INK)
    ellipse(sp, CX, CY, 8.4, 4.6, P['coat'])
    # cross-strap over the right shoulder, belt pouch front-left
    seg(sp, (36.6, 35.8), (37.6, 44.0), 0.6, P['leather'])
    seg(sp, (27, 36), (29.5, 35.6), 0.8, P['pouch'])

def shoulder_boards(sp, P, nation):
    if nation != 'de': return
    def b(t):  # silver braided shoulder boards, on top of the arms
        for x0 in (25.0, 36.6):
            seg(t, (x0, 39.0), (x0 + 2.4, 39.0), 0.85, P['silver'], flat=0.1)
    layer(sp, b, P['coat'][2])

def draw_officer_head(sp, P, nation, hx, hy):
    if nation == 'de':
        draw_head(sp, P, nation, hx, hy); return
    seg(sp, (hx - 3.2, hy - 4.2), (hx + 3.2, hy - 4.2), 0.9, P['visor'])
    seg(sp, (hx - 2.4, hy - 4.9), (hx + 2.4, hy - 4.9), 0.5, P['gold'])   # gold chin cord on visor
    ellipse(sp, hx, hy, 4.3, 4.3, P['hat_band'])
    for a in (200, 240, 300, 340, 20, 160):   # gold rank braid glints on the band
        x = hx + math.cos(math.radians(a)) * 3.8; y = hy + math.sin(math.radians(a)) * 3.8
        sp.put(int(x), int(y), P['gold'][1])
    ellipse(sp, hx - 0.2, hy - 0.2, 2.9, 2.9, P['hat_top'], flat=0.3)
    cx, cy = int(hx), int(hy)     # nœud hongrois: gold quatrefoil on the crown
    for ox, oy, i in ((0, 0, 0), (0, -1, 1), (-1, 0, 1), (1, 0, 2), (0, 1, 2)):
        sp.put(cx + ox, cy + oy, P['gold'][i])

# ------------------------------------------------------------- pistols
def draw_pistol(sp, P, kind, rear, d, state):
    if kind == 'm1892':
        seg(sp, along(rear, d, 0), along(rear, d, 1.2), 0.5, P['gun'])      # hammer
        seg(sp, along(rear, d, 1.0), along(rear, d, 2.0), 0.9, P['gun'])    # frame
        if state in ('open', 'eject', 'loading'):
            seg(sp, along(rear, d, 2.0), along(rear, d, 4.2), 0.4, P['gun'])  # top strap only
            seg(sp, along(rear, d, 2.0, 2.4), along(rear, d, 4.2, 2.4), 1.1, P['gun'])  # cylinder swung right
            for s in (2.5, 3.7):
                q = along(rear, d, s, 2.4); sp.put(int(q[0]), int(q[1]),
                    P['brass'][1] if state == 'loading' else P['gun'][2])
            if state == 'eject':
                seg(sp, along(rear, d, 4.2, 2.4), along(rear, d, 6.5, 2.4), 0.45, P['steel'])
        else:
            seg(sp, along(rear, d, 2.0), along(rear, d, 4.2), 1.15, P['gun'])  # cylinder
        seg(sp, along(rear, d, 4.2), along(rear, d, 7.5), 0.5, P['gun'])    # barrel
        q = along(rear, d, 7.2); sp.put(int(q[0]), int(q[1]), P['gun'][0])
        return 7.5
    # Mauser C96
    seg(sp, along(rear, d, -0.6), along(rear, d, 0.6), 0.7, P['gun'])       # ring hammer
    q = along(rear, d, -0.3); sp.put(int(q[0]), int(q[1]), (0, 0, 0, 0))
    seg(sp, along(rear, d, 0.6), along(rear, d, 6.0), 0.85, P['gun'])       # receiver / magazine box
    seg(sp, along(rear, d, 6.0), along(rear, d, 10.0), 0.45, P['gun'])       # long barrel
    q = along(rear, d, 5.5); sp.put(int(q[0]), int(q[1]), P['gun'][0])      # tangent sight
    q = along(rear, d, 9.6); sp.put(int(q[0]), int(q[1]), P['gun'][0])
    if state in ('back', 'clip', 'empty'):
        seg(sp, along(rear, d, 1.0), along(rear, d, 4.0), 0.45, P['steel'])   # bolt open, window
        seg(sp, along(rear, d, -1.8), along(rear, d, 0.6), 0.5, P['steel'])   # bolt back past hammer
    if state == 'clip':    # 10-round charger standing in the guides
        seg(sp, along(rear, d, 1.6, -0.1), along(rear, d, 5.8, -0.1), 0.75, P['brass'], flat=0.1)
        q = along(rear, d, 1.4, -1.1); sp.put(int(q[0]), int(q[1]), P['gun'][1])
        q = along(rear, d, 5.9, -1.1); sp.put(int(q[0]), int(q[1]), P['gun'][1])
    return 10.0

def draw_flash(sp, P, f):
    x, y = int(f[0]), int(f[1])
    for (ox, oy), i in [((0, 0), 0), ((0, -1), 0), ((-1, 0), 1), ((1, 0), 1), ((0, -2), 1),
                        ((-1, -1), 2), ((1, -1), 2), ((0, -3), 2), ((-2, 0), 2), ((2, 0), 2)]:
        sp.put(x + ox, y + oy, P['flash'][i])

def draw_sabre(sp, P, hilt, tip, nation):
    seg(sp, hilt, tip, 0.5, P['steel'])
    d = norm((tip[0] - hilt[0], tip[1] - hilt[1]))
    seg(sp, along(hilt, d, 0, -1.3), along(hilt, d, 0, 1.3), 0.55, P['guard'])  # guard
    k = along(hilt, d, -1.2); sp.put(int(k[0]), int(k[1]), P['knot'][0])       # portepee / knot
    k = along(hilt, d, -1.2, 0.9); sp.put(int(k[0]), int(k[1]), P['knot'][1])

# ------------------------------------------------------------- poses
LS, RS = (25.0, 39.0), (39.0, 39.0)
LEFT_HIP = dict(le=(21.6, 41.5), lh=(22.5, 43.5))
RIGHT_HIP = dict(re=(42.5, 41.5), rh=(40.0, 43.5))

def pistol_pose(name, nation):
    kind = 'm1892' if nation == 'fr' else 'c96'
    p = dict(head=(32.2, 39.0), kind=kind, state='closed', **LEFT_HIP)
    aim = dict(gun='r', rear=(35.5, 26.0), d=UP, re=(37.5, 32.5), rh=(35.0, 26.0))
    ready = dict(gun='r', rear=(36.0, 32.5), d=UP, re=(42.0, 36.0), rh=(35.5, 32.5))
    if name in ('ready',):   p.update(ready)
    if name in ('aim', 'fire', 'cycle'): p.update(aim)
    if name == 'fire':
        p['flash'] = along(aim['rear'], UP, 8.0 if kind == 'm1892' else 10.5)
    if nation == 'fr':
        # 1892 cylinder swings out to the RIGHT: gun goes to the left hand, right hand loads
        lhold = dict(gun='l', rear=(30.5, 31.0), d=UP, le=(24.5, 35.5), lh=(30.0, 31.0))
        if name == 'open':   p.update(lhold, state='open', re=(41.0, 35.0), rh=(33.5, 29.5))
        if name == 'eject':  p.update(lhold, state='eject', re=(40.0, 33.0), rh=(32.8, 24.0),
                                      cases=[(35, 32), (36, 34), (34, 35)])
        if name == 'pouch':  p.update(lhold, state='open', re=(42.0, 38.0), rh=(37.0, 35.0), brass=(37, 34))
        if name == 'load':   p.update(lhold, state='loading', re=(41.0, 34.5), rh=(33.8, 28.5), brass=(33, 28))
        if name == 'close':  p.update(lhold, state='closed', re=(41.0, 35.0), rh=(33.0, 29.5))
    else:
        # C96 stays in the right hand; left hand feeds the 10-round charger from above
        rhold = dict(gun='r', rear=(33.5, 31.5), d=UP, re=(41.5, 36.0), rh=(33.0, 31.5))
        if name == 'cycle':  p.update(state='back', case=(39, 24))
        if name == 'empty':  p.update(rhold, state='back')
        if name == 'pouch':  p.update(rhold, state='back', le=(23.0, 36.5), lh=(27.0, 34.5), clip=(27, 33))
        if name == 'clip':   p.update(rhold, state='clip', le=(25.0, 33.5), lh=(31.0, 26.5))
        if name == 'release':p.update(rhold, state='closed', le=(25.0, 33.5), lh=(30.0, 28.0), strip=(29, 27))
    return p

def command_pose(name, nation):
    p = dict(head=(32.2, 39.0), sheathed=True, holstered=True, **LEFT_HIP, **RIGHT_HIP)
    if name == 'draw':
        p.update(re=(42.5, 42.0), rh=(38.5, 42.0))
    if name == 'binos':
        p.update(le=(26.0, 34.5), lh=(29.5, 33.5), re=(38.5, 34.5), rh=(33.5, 33.5), binos=True)
    if name == 'point':
        p.update(re=(39.5, 30.0), rh=(37.5, 21.5))
    if name == 'whistle':
        p.update(re=(39.0, 34.0), rh=(32.0, 33.5), whistle=(33, 33))
    if name == 'carry':   # sabre at the carry, blade up along the right shoulder
        p.update(sheathed=False, re=(41.5, 35.5), rh=(36.5, 34.0), sabre=((37.0, 34.0), (40.0, 22.0)))
    if name == 'charge':  # arm thrust forward, blade leading
        p.update(sheathed=False, re=(38.0, 31.0), rh=(35.5, 25.0), sabre=((36.0, 25.0), (36.0, 8.0)))
    if name == 'slash':   # cut swept across to the left
        p.update(sheathed=False, re=(42.0, 33.5), rh=(37.5, 28.0), sabre=((37.5, 28.0), (23.5, 17.0)))
    return p

def build_pistol(nation, name):
    P = FR_OFF if nation == 'fr' else DE_OFF
    p = pistol_pose(name, nation)
    sp = Sprite()
    draw_body(sp, P, nation, True, False)
    gun = lambda t: draw_pistol(t, P, p['kind'], p['rear'], p['d'], p['state'])
    first, second = (('l', 'r') if p['gun'] == 'l' else ('r', 'l'))
    limbs = {'l': lambda t: arm(t, P, LS, p['le'], p['lh']),
             'r': lambda t: arm(t, P, RS, p['re'], p['rh'])}
    layer(sp, limbs[first], P['coat'][2])
    layer(sp, gun, INK)
    layer(sp, limbs[second], P['coat'][2])
    shoulder_boards(sp, P, nation)
    layer(sp, lambda t: draw_officer_head(t, P, nation, *p['head']), INK)
    hand(sp, P, p['lh']); hand(sp, P, p['rh'])
    for x, y in p.get('cases', []):
        sp.put(x, y, P['brass'][0]); sp.put(x + 1, y, P['brass'][2])
    if 'brass' in p:
        x, y = p['brass']; sp.put(x, y, P['brass'][0]); sp.put(x + 1, y, P['brass'][1])
    if 'case' in p:
        x, y = p['case']; sp.put(x, y, P['brass'][0]); sp.put(x + 1, y, P['brass'][1])
    if 'clip' in p:
        x, y = p['clip']
        for i in range(4): sp.put(x + i, y, P['brass'][i % 2])
    if 'strip' in p:
        x, y = p['strip']
        for i in range(4): sp.put(x - i, y - i // 2, P['metal'][1])
    if 'flash' in p: draw_flash(sp, P, p['flash'])
    outline(sp, P['outline'])
    return sp.im

def build_command(nation, name):
    P = FR_OFF if nation == 'fr' else DE_OFF
    p = command_pose(name, nation)
    sp = Sprite()
    draw_body(sp, P, nation, p['sheathed'], True)
    layer(sp, lambda t: arm(t, P, LS, p['le'], p['lh']), P['coat'][2])
    if 'sabre' in p:
        layer(sp, lambda t: draw_sabre(t, P, *p['sabre'], nation), INK)
    layer(sp, lambda t: arm(t, P, RS, p['re'], p['rh']), P['coat'][2])
    shoulder_boards(sp, P, nation)
    layer(sp, lambda t: draw_officer_head(t, P, nation, *p['head']), INK)
    if p.get('binos'):
        def b(t):
            for x in (30, 33):
                seg(t, (x + 0.5, 34.5), (x + 0.5, 31.0), 0.9, P['binoc'])
                t.put(x, 30, P['steel'][1])
        layer(sp, b, INK)
    hand(sp, P, p['lh']); hand(sp, P, p['rh'])
    if 'whistle' in p:
        x, y = p['whistle']; sp.put(x, y - 1, P['steel'][0]); sp.put(x + 1, y - 1, P['steel'][1])
    outline(sp, P['outline'])
    return sp.im

PISTOL_FR = ['ready', 'aim', 'fire', 'open', 'eject', 'pouch', 'load', 'close']
PISTOL_FR_L = ['READY', 'AIM', 'FIRE', 'CYL. OPEN', 'EJECT', 'TO POUCH', 'ROUND IN', 'CYL. CLOSE']
PISTOL_DE = ['ready', 'aim', 'fire', 'cycle', 'empty', 'pouch', 'clip', 'release']
PISTOL_DE_L = ['READY', 'AIM', 'FIRE', 'RECOIL/EJECT', 'LOCKED OPEN', 'TO POUCH', 'CHARGER IN', 'STRIP+CLOSE']
COMMAND = ['idle', 'draw', 'binos', 'point', 'whistle', 'carry', 'charge', 'slash']
COMMAND_L = ['IDLE', 'HAND ON HOLSTER', 'BINOCULARS', 'POINT', 'WHISTLE', 'SABRE CARRY', 'SABRE CHARGE', 'SABRE CUT']

ROWS = [
    ('FRANCE 1914 - Officer, Modele 1892 revolver', [build_pistol('fr', n) for n in PISTOL_FR], PISTOL_FR_L),
    ('FRANCE 1914 - Officer, command & sabre M1882', [build_command('fr', n) for n in COMMAND], COMMAND_L),
    ('GERMANY 1914 - Officer, Mauser C96', [build_pistol('de', n) for n in PISTOL_DE], PISTOL_DE_L),
    ('GERMANY 1914 - Officer, command & Degen 1889', [build_command('de', n) for n in COMMAND], COMMAND_L),
]

if __name__ == '__main__':
    sheet = Image.new('RGBA', (FW * 8, FH * len(ROWS)), (0, 0, 0, 0))
    for r, (_, frames, _) in enumerate(ROWS):
        for c, im in enumerate(frames):
            sheet.paste(im, (c * FW, r * FH))
    sheet.save('ww1_officers_sheet_64px.png')

    S, pad, top = 5, 10, 46
    font = ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf', 15)
    tfont = ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf', 22)
    cell = FW * S
    rowh = cell + 48
    Wp = pad * 2 + cell * 8 + pad * 7
    Hp = top + rowh * len(ROWS) + pad
    prev = Image.new('RGBA', (Wp, Hp), C('22251c'))
    dr = ImageDraw.Draw(prev)
    dr.text((pad, 12), 'WW1 OFFICERS  -  TOP-DOWN 64x64  -  8 FRAMES x 4 ROWS', font=tfont, fill=C('e8dcb0'))
    for r, (title, frames, labels) in enumerate(ROWS):
        y0 = top + r * rowh
        dr.text((pad, y0), title, font=font, fill=C('e8dcb0'))
        for c, im in enumerate(frames):
            x0 = pad + c * (cell + pad)
            dr.text((x0 + 4, y0 + 20), labels[c], font=font, fill=C('a89c74'))
            tile = Image.new('RGBA', (FW, FH), C('6b6a48'))
            tp = tile.load()
            for y in range(FH):
                for x in range(FW):
                    n = (x * 7 + y * 13 + (x * y) % 5) % 11
                    if n == 0: tp[x, y] = C('5e5d3f')
                    elif n == 1: tp[x, y] = C('76744f')
            tile.alpha_composite(im)
            prev.paste(tile.resize((cell, cell), Image.NEAREST), (x0, y0 + 40))
    prev.convert('RGB').save('ww1_officers_preview.png')
    print('ok')
