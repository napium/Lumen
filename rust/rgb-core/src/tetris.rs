//! Tetris-KI-Bot für die 4 RAM-Module (4 Spalten x 10 Zeilen, siehe tetris_ram.py).

use crate::Rgb;
use std::time::Instant;

type Cells = Vec<(i32, i32)>;

const SHAPES: [&[(i32, i32)]; 7] = [
    &[(0, 0), (1, 0), (2, 0), (3, 0)], // I
    &[(0, 0), (1, 0), (0, 1), (1, 1)], // O
    &[(0, 0), (1, 0), (2, 0), (1, 1)], // T
    &[(1, 0), (2, 0), (0, 1), (1, 1)], // S
    &[(0, 0), (1, 0), (1, 1), (2, 1)], // Z
    &[(0, 0), (0, 1), (1, 1), (2, 1)], // J
    &[(2, 0), (0, 1), (1, 1), (2, 1)], // L
];

const COLORS: [Rgb; 7] = [
    (0, 255, 255),   // I - Cyan
    (255, 220, 0),   // O - Gelb
    (180, 0, 255),   // T - Violett
    (0, 255, 0),     // S - Grün
    (255, 0, 0),     // Z - Rot
    (0, 60, 255),    // J - Blau
    (255, 120, 0),   // L - Orange
];

fn normalize(cells: &[(i32, i32)]) -> Cells {
    let mx = cells.iter().map(|c| c.0).min().unwrap_or(0);
    let my = cells.iter().map(|c| c.1).min().unwrap_or(0);
    let mut out: Cells = cells.iter().map(|&(x, y)| (x - mx, y - my)).collect();
    out.sort_unstable();
    out
}

fn rotations(kind: usize, w: i32) -> Vec<Cells> {
    let mut out = Vec::new();
    let mut cur = normalize(SHAPES[kind]);
    for _ in 0..4 {
        let max_x = cur.iter().map(|c| c.0).max().unwrap_or(0);
        if max_x < w && !out.contains(&cur) {
            out.push(cur.clone());
        }
        let rot: Cells = cur.iter().map(|&(x, y)| (-y, x)).collect();
        cur = normalize(&rot);
    }
    out
}

fn fits<const W: usize, const H: usize>(board: &[[Option<u8>; W]; H], cells: &[(i32, i32)], ox: i32, oy: i32) -> bool {
    cells.iter().all(|&(cx, cy)| {
        let x = ox + cx;
        let y = oy + cy;
        x >= 0 && x < W as i32 && y < H as i32 && (y < 0 || board[y as usize][x as usize].is_none())
    })
}

fn drop_y<const W: usize, const H: usize>(board: &[[Option<u8>; W]; H], cells: &[(i32, i32)], ox: i32) -> i32 {
    let mut y = -4;
    while fits(board, cells, ox, y + 1) {
        y += 1;
    }
    y
}

fn place<const W: usize, const H: usize>(board: &[[Option<u8>; W]; H], cells: &[(i32, i32)], ox: i32, oy: i32, kind: u8) -> [[Option<u8>; W]; H] {
    let mut b = *board;
    for &(cx, cy) in cells {
        let x = ox + cx;
        let y = oy + cy;
        if x >= 0 && x < W as i32 && y >= 0 && y < H as i32 {
            b[y as usize][x as usize] = Some(kind);
        }
    }
    b
}

fn clear_lines<const W: usize, const H: usize>(board: &[[Option<u8>; W]; H]) -> ([[Option<u8>; W]; H], usize) {
    let mut next = [[None; W]; H];
    let mut dst = H;
    let mut cleared = 0;
    for y in (0..H).rev() {
        if board[y].iter().all(Option::is_some) {
            cleared += 1;
        } else {
            dst -= 1;
            next[dst] = board[y];
        }
    }
    (next, cleared)
}

fn score_board<const W: usize, const H: usize>(board: &[[Option<u8>; W]; H], cleared: usize) -> f32 {
    let mut heights = [0i32; W];
    let mut holes = 0i32;
    for x in 0..W {
        let top = (0..H).find(|&y| board[y][x].is_some()).unwrap_or(H);
        heights[x] = (H - top) as i32;
        for y in top..H {
            if board[y][x].is_none() {
                holes += 1;
            }
        }
    }
    let bump: i32 = (0..W - 1).map(|i| (heights[i] - heights[i + 1]).abs()).sum();
    let sum_h: i32 = heights.iter().sum();
    let max_h = *heights.iter().max().unwrap_or(&0);
    cleared as f32 * 8.0 - holes as f32 * 6.0 - sum_h as f32 * 0.6 - bump as f32 * 0.8 - max_h as f32 * 0.5
}

fn best_move<const W: usize, const H: usize>(board: &[[Option<u8>; W]; H], kind: usize) -> Option<(usize, i32, i32)> {
    let mut best: Option<(f32, usize, i32, i32)> = None;
    for (ri, cells) in rotations(kind, W as i32).iter().enumerate() {
        let max_x = cells.iter().map(|c| c.0).max().unwrap_or(0);
        for ox in 0..=(W as i32 - 1 - max_x) {
            let oy = drop_y(board, cells, ox);
            if oy < 0 && cells.iter().any(|&(_, cy)| oy + cy < 0) {
                continue;
            }
            let (nb, n) = clear_lines(&place(board, cells, ox, oy, kind as u8));
            let s = score_board(&nb, n);
            if best.map_or(true, |b| s > b.0) {
                best = Some((s, ri, ox, oy));
            }
        }
    }
    best.map(|(_, ri, ox, oy)| (ri, ox, oy))
}

enum Phase {
    Slide,
    Drop,
    Flash { rows: Vec<usize>, ticks: u8 },
    GameOver { ticks: u8 },
}

pub struct TetrisBoard<const W: usize, const H: usize> {
    board: [[Option<u8>; W]; H],
    bag: Vec<u8>,
    rng: u64,
    kind: u8,
    cells: Cells,
    px: i32,
    py: i32,
    tx: i32,
    ty: i32,
    phase: Phase,
    last_step: Instant,
    grid: [[Rgb; W]; H],
}

pub type TetrisGame = TetrisBoard<4, 10>;
pub type FanTetrisGame = TetrisBoard<3, 9>;

impl<const W: usize, const H: usize> TetrisBoard<W, H> {
    pub fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x1234_5678_9ABC_DEF0);
        let mut g = Self {
            board: [[None; W]; H],
            bag: Vec::new(),
            rng: seed | 1,
            kind: 0,
            cells: Vec::new(),
            px: 0,
            py: -3,
            tx: 0,
            ty: 0,
            phase: Phase::Slide,
            last_step: Instant::now(),
            grid: [[(0, 0, 0); W]; H],
        };
        g.spawn_next();
        g.render_grid();
        g
    }

    fn next_rand(&mut self) -> usize {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x as usize
    }

    fn draw_kind(&mut self) -> u8 {
        if self.bag.is_empty() {
            self.bag = (0..7).collect();
            for i in (1..self.bag.len()).rev() {
                let j = self.next_rand() % (i + 1);
                self.bag.swap(i, j);
            }
        }
        self.bag.pop().unwrap()
    }

    fn spawn_next(&mut self) {
        let kind = self.draw_kind();
        let rots = rotations(kind as usize, W as i32);
        if let Some((ri, tx, ty)) = best_move(&self.board, kind as usize) {
            let cells = rots[ri].clone();
            let max_cx = cells.iter().map(|c| c.0).max().unwrap_or(0);
            let sx = (W as i32 - max_cx - 1) / 2;
            self.kind = kind;
            self.cells = cells;
            self.px = sx;
            self.py = -3;
            self.tx = tx;
            self.ty = ty;
            self.phase = if sx == tx { Phase::Drop } else { Phase::Slide };
        } else {
            self.phase = Phase::GameOver { ticks: 6 };
        }
    }

    pub fn tick_if_due(&mut self, speed: f32) {
        // speed 0.3 -> ~6 FPS wie in tetris_ram.py
        let fps = (speed * 20.0).clamp(1.5, 24.0);
        let interval = std::time::Duration::from_secs_f32(1.0 / fps);
        if self.last_step.elapsed() < interval {
            return;
        }
        self.last_step = Instant::now();

        match &mut self.phase {
            Phase::Slide => {
                if self.px < self.tx {
                    self.px += 1;
                } else if self.px > self.tx {
                    self.px -= 1;
                }
                if self.px == self.tx {
                    self.phase = Phase::Drop;
                }
            }
            Phase::Drop => {
                if self.py < self.ty {
                    self.py += 1;
                } else {
                    self.board = place(&self.board, &self.cells, self.tx, self.ty, self.kind);
                    let full: Vec<usize> = (0..H).filter(|&y| self.board[y].iter().all(Option::is_some)).collect();
                    if !full.is_empty() {
                        self.phase = Phase::Flash { rows: full, ticks: 6 };
                    } else {
                        self.spawn_next();
                    }
                }
            }
            Phase::Flash { rows, ticks } => {
                if *ticks > 1 {
                    *ticks -= 1;
                } else {
                    let _ = rows;
                    let (nb, _) = clear_lines(&self.board);
                    self.board = nb;
                    self.spawn_next();
                }
            }
            Phase::GameOver { ticks } => {
                if *ticks > 1 {
                    *ticks -= 1;
                } else {
                    self.board = [[None; W]; H];
                    self.spawn_next();
                }
            }
        }
        self.render_grid();
    }

    fn render_grid(&mut self) {
        if let Phase::GameOver { ticks } = self.phase {
            let c = if ticks % 2 == 0 { (255, 0, 0) } else { (0, 0, 0) };
            self.grid = [[c; W]; H];
            return;
        }
        let mut g = [[(0, 0, 0); W]; H];
        for y in 0..H {
            for x in 0..W {
                if let Some(k) = self.board[y][x] {
                    g[y][x] = COLORS[k as usize];
                }
            }
        }
        if let Phase::Flash { rows, ticks } = &self.phase {
            if ticks % 2 == 0 {
                for &r in rows {
                    g[r] = [(255, 255, 255); W];
                }
            }
        } else {
            let c = COLORS[self.kind as usize];
            for &(cx, cy) in &self.cells {
                let x = self.px + cx;
                let y = self.py + cy;
                if x >= 0 && x < W as i32 && y >= 0 && y < H as i32 {
                    g[y as usize][x as usize] = c;
                }
            }
        }
        self.grid = g;
    }

    /// Liefert Pixel (col 0..3, row 0..9 wobei 0 oben ist) sowie aktuelle Steinfarbe.
    pub fn sample(&self, col: usize, row: usize) -> Rgb {
        self.grid[row.min(H - 1)][col.min(W - 1)]
    }

    pub fn active_color(&self) -> Rgb {
        COLORS[self.kind as usize]
    }
}

/// Bildet eine Ring-LED (0..7) der 3 Frontlüfter auf die 3x3-Zelle eines Frontlüfters ab.
pub fn front_fan_ring_sample(game: &FanTetrisGame, fan_from_top: usize, led_idx: usize) -> Rgb {
    // Wie in tetris_fans.py: im Uhrzeigersinn ab 1:30 Uhr
    const RING: [(usize, usize); 8] = [(2, 0), (2, 1), (2, 2), (1, 2), (0, 2), (0, 1), (0, 0), (1, 0)];
    let (x, y) = RING[led_idx % 8];
    game.sample(x, fan_from_top * 3 + y)
}
