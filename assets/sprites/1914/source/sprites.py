"""Top-down WW1 rifleman sprites: French (kepi + Lebel 1886) and German
(cloth-covered Pickelhaube + Gewehr 98). 64x64 frames, transparent."""
import math
from PIL import Image, ImageDraw, ImageFont

FW = FH = 64
CX, CY = 32, 40            # body pivot (centre of shoulders)
LIGHT = (-0.7071, -0.7071)  # light from top-left

def C(h):
    h = h.lstrip('#'); return tuple(int(h[i:i+2], 16) for i in (0, 2, 4)) + (255,)

PAL_COMMON = dict(
    skin=(C('f0c8a0'), C('d9a77c'), C('a8735a')),
    metal=(C('8a919c'), C('5b616b'), C('3a3e46')),
    steel=(C('f2f5f8'), C('c3cad4'), C('8d96a3')),
    brass=(C('ffe08a'), C('d8a93c'), C('9c7222')),
    flash=(C('ffffff'), C('fff3a0'), C('ffb030')),
    outline=C('16141a'),
)
FRENCH = dict(PAL_COMMON,
    coat=(C('7d8bbd'), C('56628f'), C('39405f')),     # gris-de-fer bleute greatcoat
    pack=(C('5a4a3a'), C('3f3328'), C('2a221b')),     # black/brown leather sac
    roll=(C('9a907a'), C('78705e'), C('565044')),     # blanket roll
    tin=(C('b9bec4'), C('8b9097'), C('5e636a')),      # gamelle
    wood=(C('b07a4a'), C('85552e'), C('5c3a1f')),
    hat_top=(C('e0574a'), C('b8322b'), C('7f1e1b')),  # garance crown
    hat_band=(C('4d5a91'), C('323c6b'), C('222949')), # blue band
    visor=(C('4a4a52'), C('25252b'), C('141418')),
    pouch=(C('4a3b2e'), C('33281f'), C('221a14')),
)
GERMAN = dict(PAL_COMMON,
    coat=(C('a3a789'), C('7d8166'), C('585b47')),     # feldgrau
    pack=(C('a7774c'), C('7c5332'), C('553620')),     # calfhide tornister
    fur=(C('e8e0cf'), C('c9bea8'), C('8f8470')),
    roll=(C('8a8d74'), C('696c56'), C('4a4c3c')),     # rolled greatcoat
    tin=(C('d0d4d8'), C('a5aab0'), C('6f747a')),      # aluminium kochgeschirr
    wood=(C('c18a52'), C('955f30'), C('663e1c')),
    hat=(C('d2c79a'), C('ada276'), C('7c7452')),      # cloth Uberzug
    visor=(C('4a4a52'), C('25252b'), C('141418')),
    numeral=(C('e05040'), C('c03028'), C('8a2018')),  # red regimental number (1914)
    pouch=(C('5d4a35'), C('423424'), C('2c2218')),
)

# ---------------------------------------------------------------- primitives
class Sprite:
    def __init__(self):
        self.im = Image.new('RGBA', (FW, FH), (0, 0, 0, 0))
        self.px = self.im.load()
    def put(self, x, y, c):
        if 0 <= x < FW and 0 <= y < FH and c is not None:
            self.px[x, y] = c

def shade(pal, nx, ny, flat=0.35):
    """Pick light/base/dark from a surface normal (world space)."""
    d = nx * LIGHT[0] + ny * LIGHT[1]
    if d > flat: return pal[0]
    if d < -flat: return pal[2]
    return pal[1]

def seg(sp, p0, p1, hw, pal, flat=0.35, s_range=(0, 1), only=None):
    """Paint a straight bar of half-width hw from p0 to p1, shaded across its width."""
    (x0, y0), (x1, y1) = p0, p1
    dx, dy = x1 - x0, y1 - y0
    L = math.hypot(dx, dy) or 1e-6
    ux, uy = dx / L, dy / L
    rx, ry = -uy, ux
    minx, maxx = int(min(x0, x1) - hw - 2), int(max(x0, x1) + hw + 2)
    miny, maxy = int(min(y0, y1) - hw - 2), int(max(y0, y1) + hw + 2)
    for y in range(miny, maxy + 1):
        for x in range(minx, maxx + 1):
            px, py = x + 0.5 - x0, y + 0.5 - y0
            s = px * ux + py * uy
            o = px * rx + py * ry
            if -0.01 <= s <= L + 0.01 and abs(o) <= hw:
                if hw < 0.75:
                    c = pal[1]
                else:
                    k = o / hw
                    c = shade(pal, rx * k, ry * k, flat)
                sp.put(x, y, c)

def ellipse(sp, cx, cy, rx, ry, pal, flat=0.45):
    for y in range(int(cy - ry - 1), int(cy + ry + 2)):
        for x in range(int(cx - rx - 1), int(cx + rx + 2)):
            nx, ny = (x + 0.5 - cx) / rx, (y + 0.5 - cy) / ry
            if nx * nx + ny * ny <= 1.0:
                sp.put(x, y, shade(pal, nx, ny, flat))

def rect(sp, x0, y0, x1, y1, pal):
    for y in range(y0, y1 + 1):
        for x in range(x0, x1 + 1):
            if x == x0 or y == y0: c = pal[0]
            elif x == x1 or y == y1: c = pal[2]
            else: c = pal[1]
            sp.put(x, y, c)

def outline(sp, col):
    src = sp.im.copy().load()
    for y in range(FH):
        for x in range(FW):
            if src[x, y][3] == 0:
                for ax, ay in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    nx, ny = x + ax, y + ay
                    if 0 <= nx < FW and 0 <= ny < FH and src[nx, ny][3] > 0:
                        sp.px[x, y] = col; break

def layer(sp, fn, col):
    """Draw fn onto its own layer, outline it with col, composite onto sp."""
    tmp = Sprite(); fn(tmp); outline(tmp, col)
    sp.im.alpha_composite(tmp.im)

# ---------------------------------------------------------------- rifles
# (start, end, half-width, material) measured in px from the butt plate
RIFLES = {
    'lebel': dict(parts=[(0, 8.5, 1.15, 'wood'), (8.5, 9.5, 0.75, 'wood'),
                         (9.5, 13.5, 1.0, 'metal'), (13.5, 21, 1.0, 'wood'),
                         (21, 27.5, 0.55, 'metal')],
                  muzzle=27.5, bolt=11.5, bayo=('lebel', 12)),
    'g98':   dict(parts=[(0, 9, 1.2, 'wood'), (9, 10, 0.8, 'wood'),
                         (10, 13.5, 1.0, 'metal'), (13.5, 23.5, 1.0, 'wood'),
                         (23.5, 25.5, 0.55, 'metal')],
                  muzzle=25.5, bolt=12, bayo=('s98', 9)),
}

def along(butt, d, s, o=0.0):
    r = (-d[1], d[0])
    return (butt[0] + d[0] * s + r[0] * o, butt[1] + d[1] * s + r[1] * o)

def draw_rifle(sp, P, kind, butt, d, bayonet, bolt='closed'):
    R = RIFLES[kind]
    for s0, s1, hw, mat in R['parts']:
        seg(sp, along(butt, d, s0), along(butt, d, s1), hw, P[mat])
    m = R['muzzle']
    if bayonet:
        style, n = R['bayo']
        if style == 'lebel':     # long thin needle "Rosalie", hooked quillon
            seg(sp, along(butt, d, m - 1.5, 0.9), along(butt, d, m + n), 0.5, P['steel'])
            q = along(butt, d, m - 0.8, -1.5); sp.put(int(q[0]), int(q[1]), P['steel'][2])
        else:                    # broader S98 blade
            seg(sp, along(butt, d, m - 1.5, 0.9), along(butt, d, m + n - 2, 0.5), 0.8, P['steel'], flat=0.1)
            seg(sp, along(butt, d, m + n - 2, 0.5), along(butt, d, m + n, 0.3), 0.5, P['steel'])
            q = along(butt, d, m - 1.3, -1.0); sp.put(int(q[0]), int(q[1]), P['metal'][2])
    b = R['bolt']
    if bolt == 'closed':         # handle lies flat, pointing to the right
        seg(sp, along(butt, d, b, 0.5), along(butt, d, b, 3.2), 0.5, P['metal'])
        k = along(butt, d, b, 3.4); sp.put(int(k[0]), int(k[1]), P['metal'][0])
    elif bolt == 'up':           # rotated up toward the camera: just the knob
        k = along(butt, d, b, 1.6); sp.put(int(k[0]), int(k[1]), P['metal'][0])
        k = along(butt, d, b, 2.4); sp.put(int(k[0]), int(k[1]), P['metal'][1])
    elif bolt == 'back':         # drawn back, action open
        seg(sp, along(butt, d, b - 4.5), along(butt, d, b - 0.5), 0.75, P['steel'])
        seg(sp, along(butt, d, b + 0.5), along(butt, d, b + 1.8), 0.6, P['brass'])  # chamber/round glint
        k = along(butt, d, b - 4, 1.6); sp.put(int(k[0]), int(k[1]), P['metal'][0])
        k = along(butt, d, b - 4, 2.4); sp.put(int(k[0]), int(k[1]), P['metal'][1])

def hand(sp, P, p):
    x, y = int(p[0]), int(p[1])
    for ox, oy, i in ((0, 0, 0), (1, 0, 1), (0, 1, 1), (1, 1, 2)):
        sp.put(x + ox, y + oy, P['skin'][i])

def arm(sp, P, shoulder, elbow, hnd):
    seg(sp, shoulder, elbow, 1.45, P['coat'])
    seg(sp, elbow, (hnd[0] + 0.8, hnd[1] + 0.8), 1.3, P['coat'])
    ellipse(sp, elbow[0], elbow[1], 1.5, 1.5, P['coat'])

# ---------------------------------------------------------------- bodies
def draw_back_and_torso(sp, P, nation):
    layer(sp, lambda t: draw_pack(t, P, nation), C('1e1b22'))
    ellipse(sp, CX, CY, 8.4, 4.6, P['coat'])
    seg(sp, (27, 36), (29.5, 35.6), 0.8, P['pouch'])
    seg(sp, (34.5, 35.6), (37, 36), 0.8, P['pouch'])

def draw_pack(sp, P, nation):
    if nation == 'fr':
        rect(sp, 27, 42, 37, 49, P['pack'])
        seg(sp, (26.5, 43.5), (26.5, 49), 1.0, P['roll'])        # blanket roll, U-shape
        seg(sp, (37.5, 43.5), (37.5, 49), 1.0, P['roll'])
        seg(sp, (26.5, 49.5), (38.0, 49.5), 1.0, P['roll'])
        rect(sp, 29, 45, 35, 48, P['tin'])                        # gamelle on top
    else:
        rect(sp, 27, 42, 37, 49, P['pack'])
        for (x, y) in ((29, 44), (30, 44), (33, 46), (34, 46), (35, 46), (30, 47), (31, 47), (35, 44)):
            sp.put(x, y, P['fur'][1])                               # hide patches
        sp.put(28, 43, P['fur'][0]); sp.put(34, 45, P['fur'][0])
        seg(sp, (27.0, 41.5), (37.5, 41.5), 1.1, P['roll'])        # greatcoat roll over the top
        seg(sp, (26.3, 41.5), (26.3, 48), 1.0, P['roll'])
        seg(sp, (38.2, 41.5), (38.2, 48), 1.0, P['roll'])
        ellipse(sp, 32, 49.5, 3.2, 1.6, P['tin'])                   # kochgeschirr

def draw_head(sp, P, nation, hx, hy):
    if nation == 'fr':
        # kepi: blue band ring, smaller red crown (tapered), black visor in front
        seg(sp, (hx - 3.2, hy - 4.2), (hx + 3.2, hy - 4.2), 0.9, P['visor'])
        ellipse(sp, hx, hy, 4.3, 4.3, P['hat_band'])
        ellipse(sp, hx - 0.2, hy - 0.2, 3.1, 3.1, P['hat_top'], flat=0.3)
        sp.put(int(hx), int(hy), P['hat_top'][2])                   # crown button/stitch
    else:
        # covered Pickelhaube: oval shell, front visor, rear neck guard, spike
        seg(sp, (hx - 2.6, hy - 5.0), (hx + 2.6, hy - 5.0), 0.8, P['visor'])
        seg(sp, (hx - 3.4, hy + 4.4), (hx + 3.4, hy + 4.4), 1.0, P['hat'])
        ellipse(sp, hx, hy, 4.1, 4.9, P['hat'])
        sp.put(int(hx) - 1, int(hy) - 4, P['numeral'][1])           # red regt. number
        sp.put(int(hx), int(hy) - 4, P['numeral'][1])
        sp.put(int(hx) + 1, int(hy) - 4, P['numeral'][2])
        sp.put(int(hx), int(hy) - 1, P['hat'][2])                   # cover seam
        sp.put(int(hx), int(hy) + 2, P['hat'][2])
        sp.put(int(hx), int(hy), P['brass'][0])                     # spike from above
        sp.put(int(hx) + 1, int(hy), P['brass'][1])
        sp.put(int(hx), int(hy) + 1, P['brass'][1])
        sp.put(int(hx) + 1, int(hy) + 1, P['brass'][2])

# ---------------------------------------------------------------- poses
def norm(v):
    L = math.hypot(*v); return (v[0] / L, v[1] / L)

UP = (0.0, -1.0)
DIAG = norm((-1, -2))
LOW = norm((-1, -1))

def pose(name, kind):
    """Returns rifle placement + limb positions for each frame."""
    R = RIFLES[kind]
    if name in ('aim', 'fire', 'cycle1', 'cycle2'):
        butt, d = (35.5, 43.0), UP
        p = dict(butt=butt, d=d, head=(32.6, 39.0),
                 lh=along(butt, d, 17.5, -0.6), le=(26.5, 33.0),
                 rh=along(butt, d, 8.0, 0.6), re=(41.0, 36.5), bolt='closed')
        if name == 'cycle1':
            p.update(rh=along(butt, d, R['bolt'], 1.6), re=(41.5, 35.5), bolt='up')
        if name == 'cycle2':
            p.update(rh=along(butt, d, R['bolt'] - 4.5, 1.6), re=(42.0, 38.0), bolt='back',
                     case=(44, 30))
        if name == 'fire':
            p['flash'] = along(butt, d, R['muzzle'] + 1.0)
        return p
    if name == 'ready':
        butt, d = (38.0, 41.0), DIAG
        return dict(butt=butt, d=d, head=(32.0, 39.0),
                    lh=along(butt, d, 18, -0.4), le=(24.5, 33.5),
                    rh=along(butt, d, 8.0, 0.4), re=(41.0, 36.5), bolt='closed')
    # loading: rifle lowered across the body, action open
    butt, d = (42.0, 42.0), LOW
    p = dict(butt=butt, d=d, head=(32.0, 39.5),
             lh=along(butt, d, 17, -0.3), le=(23.5, 35.0), bolt='back')
    if name == 'load1':   # right hand to the belt pouch
        p.update(rh=(35.0, 34.0), re=(41.5, 37.5), item=('pouch', (35.5, 34.0)))
    elif name == 'load2':  # cartridge / charger at the open action
        p.update(rh=along(butt, d, R['bolt'] + 1.5, 2.2), re=(41.0, 35.5), item=('at', None))
    elif name == 'load3':  # thumb pushes round(s) home; G98 clip is empty
        p.update(rh=along(butt, d, R['bolt'] + 1.0, 0.8), re=(40.5, 35.0), item=('push', None))
    return p

def draw_item(sp, P, kind, p):
    tag, pos = p['item']
    butt, d, R = p['butt'], p['d'], RIFLES[kind]
    b = R['bolt']
    if tag == 'pouch':
        if kind == 'g98':  # 5-round charger in fingers
            seg(sp, (pos[0] - 1.0, pos[1] - 1.2), (pos[0] + 2.5, pos[1] - 1.2), 0.55, P['brass'])
        else:
            seg(sp, (pos[0] + 0.5, pos[1] - 1.5), (pos[0] + 2.0, pos[1] - 1.5), 0.55, P['brass'])
    elif tag == 'at':
        if kind == 'g98':  # charger sitting in the guides above the magazine
            seg(sp, along(butt, d, b - 0.6, 0), along(butt, d, b + 3.4, 0), 0.75, P['brass'], flat=0.1)
            q = along(butt, d, b + 1.4, -1.0); sp.put(int(q[0]), int(q[1]), P['metal'][1])
        else:              # single 8mm Lebel round dropped into the open action
            seg(sp, along(butt, d, b + 0.6, 0.0), along(butt, d, b + 3.0, 0.0), 0.6, P['brass'])
    elif tag == 'push':
        if kind == 'g98':  # empty charger strip left in the guides
            seg(sp, along(butt, d, b - 0.6, -0.9), along(butt, d, b + 3.4, -0.9), 0.5, P['metal'])
        else:
            seg(sp, along(butt, d, b + 0.4, 0.0), along(butt, d, b + 1.4, 0.0), 0.6, P['brass'])

def draw_flash(sp, P, f, bayonet):
    x, y = int(f[0]), int(f[1])
    pts = [((0, 0), 0), ((0, -1), 0), ((-1, 0), 1), ((1, 0), 1), ((0, -2), 1), ((-1, -1), 1),
           ((1, -1), 1), ((0, -3), 2), ((-2, -1), 2), ((2, -1), 2), ((-1, -3), 2), ((1, -3), 2),
           ((-2, 1), 2), ((2, 1), 2), ((0, -4), 2)]
    for (ox, oy), i in pts:
        sp.put(x + ox, y + oy, P['flash'][i])

def build(nation, name, bayonet):
    P = FRENCH if nation == 'fr' else GERMAN
    kind = 'lebel' if nation == 'fr' else 'g98'
    p = pose(name, kind)
    ink = C('1e1b22')
    sp = Sprite()
    draw_back_and_torso(sp, P, nation)
    layer(sp, lambda t: arm(t, P, (25.0, 39.0), p['le'], p['lh']), P['coat'][2])
    def rifle(t):
        draw_rifle(t, P, kind, p['butt'], p['d'], bayonet, p['bolt'])
        if 'item' in p and p['item'][0] != 'pouch':
            draw_item(t, P, kind, p)
    layer(sp, rifle, ink)
    layer(sp, lambda t: arm(t, P, (39.0, 39.0), p['re'], p['rh']), P['coat'][2])
    layer(sp, lambda t: draw_head(t, P, nation, *p['head']), ink)
    def hands(t):
        hand(t, P, p['lh']); hand(t, P, p['rh'])
        if 'item' in p and p['item'][0] == 'pouch':
            draw_item(t, P, kind, p)
    hands(sp)
    if 'case' in p:  # ejected case flying right
        x, y = p['case']; sp.put(x, y, P['brass'][0]); sp.put(x + 1, y, P['brass'][1])
    if 'flash' in p:
        draw_flash(sp, P, p['flash'], bayonet)
    outline(sp, P['outline'])
    return sp.im

FRAMES = ['ready', 'aim', 'fire', 'cycle1', 'cycle2', 'load1', 'load2', 'load3']
LABELS = ['READY', 'AIM', 'FIRE', 'BOLT UP', 'BOLT BACK', 'TO POUCH', 'ROUND IN', 'PUSH HOME']
ROWS = [('fr', False, 'FRANCE 1914 - Kepi / Lebel M1886'),
        ('fr', True,  'FRANCE 1914 - Lebel + Rosalie bayonet'),
        ('de', False, 'GERMANY 1914 - Pickelhaube / Gew 98'),
        ('de', True,  'GERMANY 1914 - Gew 98 + S98 bayonet')]

if __name__ == '__main__':
    sheet = Image.new('RGBA', (FW * len(FRAMES), FH * len(ROWS)), (0, 0, 0, 0))
    frames = {}
    for r, (nat, bay, _) in enumerate(ROWS):
        for c, f in enumerate(FRAMES):
            im = build(nat, f, bay)
            frames[(r, c)] = im
            sheet.paste(im, (c * FW, r * FH))
    sheet.save('ww1_riflemen_sheet_64px.png')

    # presentation sheet
    S = 5
    pad, top, left_lab = 10, 46, 0
    font = ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf', 15)
    tfont = ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf', 22)
    cell = FW * S
    rowh = cell + 30
    Wp = pad * 2 + cell * len(FRAMES) + pad * (len(FRAMES) - 1)
    Hp = top + 30 + rowh * len(ROWS) + pad
    prev = Image.new('RGBA', (Wp, Hp), C('22251c'))
    dr = ImageDraw.Draw(prev)
    dr.text((pad, 12), 'WW1 RIFLEMEN  -  TOP-DOWN 64x64  -  8 FRAMES x 4 VARIANTS', font=tfont, fill=C('e8dcb0'))
    for c, lab in enumerate(LABELS):
        dr.text((pad + c * (cell + pad) + 6, top), lab, font=font, fill=C('c8bc90'))
    for r, (_, _, rl) in enumerate(ROWS):
        y0 = top + 26 + r * rowh
        dr.text((pad, y0), rl, font=font, fill=C('a89c74'))
        for c in range(len(FRAMES)):
            x0 = pad + c * (cell + pad)
            yy = y0 + 22
            # muddy ground tile with faint pixel grid
            tile = Image.new('RGBA', (FW, FH), C('6b6a48'))
            tp = tile.load()
            for y in range(FH):
                for x in range(FW):
                    n = (x * 7 + y * 13 + (x * y) % 5) % 11
                    if n == 0: tp[x, y] = C('5e5d3f')
                    elif n == 1: tp[x, y] = C('76744f')
            tile.alpha_composite(frames[(r, c)])
            prev.paste(tile.resize((cell, cell), Image.NEAREST), (x0, yy))
    prev.convert('RGB').save('ww1_riflemen_preview.png')
    print('ok', sheet.size, prev.size)
