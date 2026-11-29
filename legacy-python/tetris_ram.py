"""Tetris-Bot auf den 4 RAM-Riegeln: 4 Spalten (Module) x 10 Zeilen (LEDs). Beenden mit Strg+C.

  python tetris_ram.py [--fps 6] [--brightness 120] [--no-flip] [--reverse-modules]
LED 0 sitzt unten (verifiziert), daher wird standardmäßig geflippt. --no-flip deaktiviert das.
"""
import argparse
import random
import time

from corsair_vengeance import ADDRESSES, Bus, set_direct

W, H = 4, 10

SHAPES = {
    "I": [(0, 0), (1, 0), (2, 0), (3, 0)],
    "O": [(0, 0), (1, 0), (0, 1), (1, 1)],
    "T": [(0, 0), (1, 0), (2, 0), (1, 1)],
    "S": [(1, 0), (2, 0), (0, 1), (1, 1)],
    "Z": [(0, 0), (1, 0), (1, 1), (2, 1)],
    "J": [(0, 0), (0, 1), (1, 1), (2, 1)],
    "L": [(2, 0), (0, 1), (1, 1), (2, 1)],
}
COLORS = {
    "I": (0, 255, 255), "O": (255, 220, 0), "T": (180, 0, 255), "S": (0, 255, 0),
    "Z": (255, 0, 0), "J": (0, 60, 255), "L": (255, 120, 0),
}


def normalize(cells):
    mx = min(x for x, _ in cells)
    my = min(y for _, y in cells)
    return tuple(sorted((x - mx, y - my) for x, y in cells))


def rotations(cells):
    out, cur = [], normalize(cells)
    for _ in range(4):
        if cur not in out:
            out.append(cur)
        cur = normalize([(-y, x) for x, y in cur])
    return out


ROTS = {k: [r for r in rotations(v) if max(x for x, _ in r) < W] for k, v in SHAPES.items()}


def fits(board, cells, ox, oy):
    return all(0 <= ox + x < W and oy + y < H and (oy + y < 0 or board[oy + y][ox + x] is None) for x, y in cells)


def drop_y(board, cells, ox):
    y = -4
    while fits(board, cells, ox, y + 1):
        y += 1
    return y


def place(board, cells, ox, oy, kind):
    b = [row[:] for row in board]
    for x, y in cells:
        b[oy + y][ox + x] = kind
    return b


def clear_lines(board):
    keep = [row for row in board if any(c is None for c in row)]
    n = H - len(keep)
    return [[None] * W for _ in range(n)] + keep, n


def score(board, cleared):
    heights = []
    holes = 0
    for x in range(W):
        top = next((y for y in range(H) if board[y][x] is not None), H)
        heights.append(H - top)
        holes += sum(1 for y in range(top, H) if board[y][x] is None)
    bump = sum(abs(heights[i] - heights[i + 1]) for i in range(W - 1))
    return cleared * 8 - holes * 6 - sum(heights) * 0.6 - bump * 0.8 - max(heights) * 0.5


def best_move(board, kind):
    best = None
    for ri, cells in enumerate(ROTS[kind]):
        for ox in range(W - max(x for x, _ in cells)):
            oy = drop_y(board, cells, ox)
            if oy < 0 and any(oy + y < 0 for _, y in cells):
                continue
            nb, n = clear_lines(place(board, cells, ox, oy, kind))
            s = score(nb, n)
            if best is None or s > best[0]:
                best = (s, ri, ox, oy)
    return best


class Display:
    def __init__(self, bus, brightness, flip, reverse):
        self.bus, self.br, self.flip = bus, brightness, flip
        self.addrs = list(reversed(ADDRESSES)) if reverse else list(ADDRESSES)

    def show(self, grid):
        for x, addr in enumerate(self.addrs):
            col = [grid[y][x] or (0, 0, 0) for y in range(H)]
            if self.flip:
                col.reverse()
            col = [tuple(c * self.br // 255 for c in px) for px in col]
            set_direct(self.bus, addr, col)


def render(board, piece=None, flash=None):
    grid = [[COLORS[c] if c else None for c in row] for row in board]
    if flash is not None:
        for y in flash:
            grid[y] = [(255, 255, 255)] * W
    if piece:
        kind, cells, ox, oy = piece
        for x, y in cells:
            if oy + y >= 0:
                grid[oy + y][ox + x] = COLORS[kind]
    return grid


def play(disp, delay):
    board = [[None] * W for _ in range(H)]
    bag = []
    lines = 0
    while True:
        if not bag:
            bag = list(SHAPES)
            random.shuffle(bag)
        kind = bag.pop()
        move = best_move(board, kind)
        spawn = ROTS[kind][0]
        if move is None or not fits(board, spawn, (W - max(x for x, _ in spawn)) // 2 - 0, -2):
            return lines
        _, ri, tx, ty = move
        cells = ROTS[kind][ri]
        # Spawn oben, horizontal zum Ziel schieben, dann fallen lassen
        sx = (W - max(cx for cx, _ in cells) - 1) // 2
        while sx != tx:
            sx += 1 if tx > sx else -1
            disp.show(render(board, (kind, cells, sx, -3)))
            time.sleep(delay)
        for y in range(-3, ty + 1):
            disp.show(render(board, (kind, cells, tx, y)))
            time.sleep(delay)
        board = place(board, cells, tx, ty, kind)
        full = [i for i, row in enumerate(board) if all(c is not None for c in row)]
        if full:
            for _ in range(3):
                disp.show(render(board, flash=full))
                time.sleep(delay * 1.5)
                disp.show(render(board))
                time.sleep(delay * 1.5)
            board, n = clear_lines(board)
            lines += n
            disp.show(render(board))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--fps", type=float, default=6)
    ap.add_argument("--brightness", type=int, default=120)
    ap.add_argument("--no-flip", dest="flip", action="store_false", help="LED 0 ist oben")
    ap.add_argument("--reverse-modules", action="store_true")
    ap.set_defaults(flip=True)
    a = ap.parse_args()
    delay = 1 / a.fps
    bus = Bus()
    disp = Display(bus, max(0, min(255, a.brightness)), a.flip, a.reverse_modules)
    try:
        while True:
            lines = play(disp, delay)
            print(f"Game over - {lines} Linien")
            for _ in range(3):
                disp.show([[(255, 0, 0)] * W for _ in range(H)])
                time.sleep(0.3)
                disp.show([[None] * W for _ in range(H)])
                time.sleep(0.3)
    except KeyboardInterrupt:
        pass
    finally:
        disp.show([[None] * W for _ in range(H)])
        bus.close()


if __name__ == "__main__":
    main()
