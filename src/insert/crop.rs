//! The per-draw cut of the bar and its three sprites: the windows the game gives them, the cut ones this
//! plugin sets around each draw, and the reports of what was drawn.
use super::*;

pub(super) static DIM: AtomicU32 = AtomicU32::new(0);
/// The shade's clip mask node, 0 when the shade has no clip.
pub(super) static CLIP: AtomicU32 = AtomicU32::new(0);
/// The cut mask's other two children, cut with the bar.
pub(super) static EFFECT: AtomicU32 = AtomicU32::new(0);
pub(super) static EDGE: AtomicU32 = AtomicU32::new(0);

// The cut for this frame, in the bar's own canvas pixels, written at the cut mask's enter, which
// the draw walk runs before its children's draws and the shade's. CUT is the right edge kept on
// the bar, effect and edge (+inf keeps them whole); SHADE is the span kept on the copy (empty
// hides it). f32 bits.
pub(super) static CUT: AtomicU32 = AtomicU32::new(0x7f80_0000);
pub(super) static SHADE: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// Per sprite (bar, effect, edge, copy): the window the game last gave it and the cut window this
/// plugin last set. The cut window is left in place between draws, so the setter (which calls
/// slot 0x28 and marks the quad) runs only when the game's window or the cut changes; a live window
/// that is not the one set here is the game's new one.
pub(super) static GAME_WINDOW: [[AtomicU32; 4]; 4] = [const { [const { AtomicU32::new(0) }; 4] }; 4];
pub(super) static SET_WINDOW: [[AtomicU32; 4]; 4] = [const { [const { AtomicU32::new(0) }; 4] }; 4];
pub(super) static SEEN: [AtomicBool; 4] = [const { AtomicBool::new(false) }; 4];
/// Draws cut per sprite this row, for the one report line.
pub(super) static CROPS: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
pub(super) static BAR_DRAWS: AtomicU32 = AtomicU32::new(0);
pub(super) const NODE_MATRIX: u32 = 0x10; // m[0]; m[1] at +0x14, m[4] at +0x20, m[12] at +0x40
pub(super) const NODE_ANCHORS: u32 = 0xa0;
pub(super) const NODE_FLAGS: u32 = 0x54;
pub(super) const NODE_FLIPPED: u32 = 0x0040_0000;
pub(super) const NODE_QUAD_WIDTH: u32 = 0xd8; // the layout box's width, integer: `node_rect` only

pub(super) fn role(node: u32) -> Option<usize> {
    if node == 0 {
        return None;
    }
    [&BAR, &EFFECT, &EDGE, &DIM].iter().position(|cell| cell.load(Ordering::Relaxed) == node)
}

/// Whether the texture draw hook has to cut this node.
pub fn is_cut(node: u32) -> bool {
    role(node).is_some()
}

/// The matrix words `crop_before` replaced, for `crop_after`.
#[derive(Clone, Copy)]
pub struct Saved {
    x_scale: u32,
    x: u32,
}

pub(super) fn load4(cells: &[AtomicU32; 4]) -> [u32; 4] {
    core::array::from_fn(|i| cells[i].load(Ordering::Relaxed))
}

pub(super) fn store4(cells: &[AtomicU32; 4], words: [u32; 4]) {
    for (cell, word) in cells.iter().zip(words) {
        cell.store(word, Ordering::Relaxed);
    }
}

/// The game's window of sprite `slot`, updated from the live one when the game has changed it.
pub(super) fn game_window(slot: usize, live: [u32; 4]) -> [u32; 4] {
    if !SEEN[slot].load(Ordering::Relaxed) || live != load4(&SET_WINDOW[slot]) {
        store4(&GAME_WINDOW[slot], live);
        store4(&SET_WINDOW[slot], live);
        SEEN[slot].store(true, Ordering::Relaxed);
    }
    load4(&GAME_WINDOW[slot])
}

/// Give sprite `slot` this window through its setter, unless it already has it. It is recorded as
/// set only once the setter has run, so a refused call can never make the next frame take a cut
/// window for the game's and cut it again.
pub(super) fn set_window(node: u32, slot: usize, live: [u32; 4], window: [u32; 4]) {
    if window != live {
        let floats = window.map(f32::from_bits);
        if memory::call2(base() + TEXTURE_RECT_SETTER, node, floats.as_ptr() as u32).is_none() {
            return;
        }
    }
    store4(&SET_WINDOW[slot], window);
}

/// Cut one of the four sprites to this frame's span, just before its draw uploads `+0x10` and
/// rebuilds its UVs from `+0x10c` (main+0xa4fd10 / main+0xa4fe44, both inside the draw). The x scale
/// and translation are put back by `crop_after`; the window stays until the cut or the game changes
/// it. A sprite core cannot model is drawn whole with the game's window, and the copy is not drawn.
pub fn crop_before(node: u32) -> Option<Saved> {
    let slot = role(node)?;
    if slot == 0 {
        BAR_DRAWS.fetch_add(1, Ordering::Relaxed);
    }
    let read = |offset: u32| memory::word(node + offset);
    let (Some(x_scale), Some(x_shear), Some(y_shear), Some(x), Some(anchors), Some(flags), Some(width)) = (
        read(NODE_MATRIX),
        read(NODE_MATRIX + 4),
        read(NODE_MATRIX + 0x10),
        read(NODE_MATRIX + 0x30),
        read(NODE_ANCHORS),
        read(NODE_FLAGS),
        read(TEX_AUTHORED),
    ) else {
        return None;
    };
    let mut live = [0u32; 4];
    for (edge, word) in live.iter_mut().enumerate() {
        *word = read(NODE_TEXTURE_RECT + edge as u32 * 4)?;
    }
    let saved = Saved { x_scale, x };
    let shade = slot == 3;
    // The copy draws the bar's window; the bar is drawn first in the walk, so its game window is
    // this frame's. The copy's own live window is then only the one this plugin set.
    let source = if shade {
        if !SEEN[0].load(Ordering::Relaxed) {
            let _ = memory::write_word(node + NODE_MATRIX, 0);
            return Some(saved);
        }
        load4(&GAME_WINDOW[0])
    } else {
        game_window(slot, live)
    };
    let (x0, x1) = if shade {
        (f32::from_bits(SHADE[0].load(Ordering::Relaxed)), f32::from_bits(SHADE[1].load(Ordering::Relaxed)))
    } else {
        (f32::NEG_INFINITY, f32::from_bits(CUT.load(Ordering::Relaxed)))
    };
    let cut = sharpness_gauge_core::crop_span(
        [x_scale, x_shear, y_shear, x].map(f32::from_bits),
        anchors,
        flags & NODE_FLIPPED != 0,
        f32::from_bits(width),
        source.map(f32::from_bits),
        x0,
        x1,
    );
    match cut {
        Some(cut) => {
            set_window(node, slot, live, cut.window.map(f32::to_bits));
            let _ = memory::write_word(node + NODE_MATRIX, cut.x_scale.to_bits());
            let _ = memory::write_word(node + NODE_MATRIX + 0x30, cut.x.to_bits());
            CROPS[slot].fetch_add(1, Ordering::Relaxed);
        }
        None if shade => {
            let _ = memory::write_word(node + NODE_MATRIX, 0);
        }
        None => set_window(node, slot, live, source),
    }
    Some(saved)
}

/// Put back the matrix words `crop_before` replaced: the next update composes children and the
/// next frame's cut from the game's own matrix.
pub fn crop_after(node: u32, saved: Saved) {
    let _ = memory::write_word(node + NODE_MATRIX, saved.x_scale);
    let _ = memory::write_word(node + NODE_MATRIX + 0x30, saved.x);
}

/// Draws cut per sprite (bar, effect, edge, copy) since the row was built, once per row.
pub(super) static CROPS_REPORTED: AtomicBool = AtomicBool::new(false);
pub fn take_crop_report() -> Option<([u32; 4], u32)> {
    let draws = BAR_DRAWS.load(Ordering::Relaxed);
    if draws < 120 || CROPS_REPORTED.swap(true, Ordering::Relaxed) {
        return None;
    }
    Some((core::array::from_fn(|i| CROPS[i].load(Ordering::Relaxed)), draws))
}

pub(super) fn set_cut(cut: f32, shade: [f32; 2]) {
    CUT.store(cut.to_bits(), Ordering::Relaxed);
    SHADE[0].store(shade[0].to_bits(), Ordering::Relaxed);
    SHADE[1].store(shade[1].to_bits(), Ordering::Relaxed);
}

/// The bar's box in the space its `+0x10` matrix maps into, which is where the cut is made: the
/// game's rect, unless the matrix places it elsewhere (a plugin's rect rewrite goes stale between
/// rebuilds, the matrix does not).
pub(super) fn node_rect(bar: u32) -> [i32; 4] {
    let words = [0u32, 1, 4, 5, 12, 13].map(|index| memory::word(bar + NODE_MATRIX + index * 4));
    if let (Some(anchors), Some(flags), Some(width), Some(height)) = (
        memory::word(bar + NODE_ANCHORS),
        memory::word(bar + NODE_FLAGS),
        memory::word(bar + NODE_QUAD_WIDTH),
        memory::word(bar + NODE_QUAD_WIDTH + 4),
    ) {
        if words.iter().all(Option::is_some) {
            if let Some(rect) = sharpness_gauge_core::drawn_rect(
                words.map(|w| f32::from_bits(w.unwrap_or(0))),
                anchors,
                flags & NODE_FLIPPED != 0,
                [width as i32, height as i32],
            ) {
                return rect;
            }
        }
    }
    rect_at(bar, NODE_RECT)
}

/// The atlas window of a node, in float pixels: the bar's live blade window, and the authored
/// pair, are stored as floats.
pub(super) fn window_at(node: u32, offset: u32) -> [f32; 4] {
    let mut out = [0.0f32; 4];
    for edge in 0..4 {
        out[edge] = f32::from_bits(memory::word(node + offset + edge as u32 * 4).unwrap_or(0));
    }
    out
}

/// Times a check found the mask's links gone. The enter hook catches a mask still being entered
/// after its row's links broke, the one place the game proves it live; the draw walker's check
/// catches a mask freed with its row, whose enter is no longer called.
pub(super) static MISSES: AtomicU32 = AtomicU32::new(0);
pub(super) static MASK: AtomicU32 = AtomicU32::new(0);
pub(super) static BAR: AtomicU32 = AtomicU32::new(0);
pub(super) static ROOT: AtomicU32 = AtomicU32::new(0);
/// The bar's box as last drawn, when the draw's matrix differs from the node's: a plugin rescaled it.
pub(super) static DRAWN: [AtomicI32; 4] = [const { AtomicI32::new(0) }; 4];
pub(super) static DRAWN_SET: AtomicBool = AtomicBool::new(false);
/// One report per row of the modelled box against the game's rect: 0 due, 1 ready to log, 2 logged.
pub(super) static RECT_REPORT: AtomicU32 = AtomicU32::new(0);
pub(super) static REPORT_RECT: [AtomicI32; 4] = [const { AtomicI32::new(0) }; 4];
pub(super) static REPORT_PLAIN: AtomicBool = AtomicBool::new(false);
/// Whether `sampling::fill` refused this row: 0 not refused, 1 refused and not logged yet, 2
/// logged. One log line per row, so a row stuck on the stock bar cannot flood the log.
pub(super) static FILL_REFUSED: AtomicU8 = AtomicU8::new(0);

/// The four words of a rectangle field as signed pixels (the bar's screen rect).
pub fn is_bar(node: u32) -> bool {
    node != 0 && BAR.load(Ordering::Relaxed) == node
}

/// The matrix block of the context's latest upload: main+0xa4eb9c and main+0xa3e3b0 store its address
/// at `*(context+4)+0x18bc`. Zero when unreadable.
pub fn uploaded_block(context: u32) -> u32 {
    memory::word(context + 4)
        .and_then(|target| memory::word(target + 0x18bc))
        .unwrap_or(0)
}

/// Record where the bar really drew. A draw that uploaded nothing leaves the block address as it
/// was, and that block belongs to another node. The block's words 0..13 are the node's `+0x10`
/// matrix unless a plugin edited them, so equal words mean a plain draw and the game's rect stays
/// the source. Only a rescaled bar reaches the model, so a plain game's cut never depends on it.
///
/// The node's words are the cut ones during the draw, so a plain draw matches them. The box is the
/// uncut bar's: the game's words `crop_before` saved, taken through the same x scale and shift the
/// drawn words show, so a rescaled bar still reports and places the shade's mask where the whole
/// bar was drawn.
pub fn capture_drawn(node: u32, context: u32, before: u32, saved: Option<Saved>) {
    let block = uploaded_block(context);
    if block == 0 || block == before {
        return;
    }
    let mut drawn = [0u32; 6];
    let mut native = [0u32; 6];
    for (slot, index) in [0u32, 1, 4, 5, 12, 13].into_iter().enumerate() {
        match (memory::word(block + index * 4), memory::word(node + 0x10 + index * 4)) {
            (Some(d), Some(n)) => (drawn[slot], native[slot]) = (d, n),
            _ => return,
        }
    }
    let plain = drawn == native;
    // The drawn x is `s * cut + t` for whatever x scale `s` a plugin applied after the upload (1 in
    // a plain draw), so the uncut bar is drawn at scale `s * game` and moved by `s * (game - cut)`.
    let mut measured = drawn;
    if let Some(saved) = saved {
        let [d0, d4, n0, n4] = [drawn[0], drawn[4], native[0], native[4]].map(f32::from_bits);
        let (g0, g4) = (f32::from_bits(saved.x_scale), f32::from_bits(saved.x));
        if n0 != 0.0 {
            let s = d0 / n0;
            (measured[0], measured[4]) = ((s * g0).to_bits(), (d4 + s * (g4 - n4)).to_bits());
        }
    }
    let (Some(anchors), Some(flags), Some(width), Some(height)) = (
        memory::word(node + 0xa0),
        memory::word(node + 0x54),
        memory::word(node + 0xd8),
        memory::word(node + 0xdc),
    ) else {
        return;
    };
    let box_words = sharpness_gauge_core::drawn_rect(
        measured.map(f32::from_bits),
        anchors,
        flags & 0x0040_0000 != 0,
        [width as i32, height as i32],
    );
    if RECT_REPORT.load(Ordering::Relaxed) == 0 {
        for (cell, value) in REPORT_RECT.iter().zip(box_words.unwrap_or([0; 4])) {
            cell.store(value, Ordering::Relaxed);
        }
        REPORT_PLAIN.store(plain, Ordering::Relaxed);
        RECT_REPORT.store(1, Ordering::Release);
    }
    match box_words {
        Some(words) if !plain => {
            for (cell, value) in DRAWN.iter().zip(words) {
                cell.store(value, Ordering::Relaxed);
            }
            DRAWN_SET.store(true, Ordering::Release);
        }
        _ => DRAWN_SET.store(false, Ordering::Release),
    }
}

/// The box the cut and the shade work from.
pub(super) fn bar_rect(bar: u32) -> [i32; 4] {
    if DRAWN_SET.load(Ordering::Acquire) {
        return core::array::from_fn(|edge| DRAWN[edge].load(Ordering::Relaxed));
    }
    rect_at(bar, NODE_RECT)
}

/// The modelled box, the game's rect and whether the draw was plain, once per row, for the log.
pub fn take_rect_report() -> Option<([i32; 4], [i32; 4], bool)> {
    let bar = BAR.load(Ordering::Relaxed);
    if bar == 0
        || RECT_REPORT
            .compare_exchange(1, 2, Ordering::AcqRel, Ordering::Relaxed)
            .is_err()
    {
        return None;
    }
    Some((
        core::array::from_fn(|edge| REPORT_RECT[edge].load(Ordering::Relaxed)),
        rect_at(bar, NODE_RECT),
        REPORT_PLAIN.load(Ordering::Relaxed),
    ))
}

pub(super) fn rect_at(node: u32, offset: u32) -> [i32; 4] {
    let mut out = [0i32; 4];
    for edge in 0..4 {
        out[edge] = memory::word(node + offset + edge as u32 * 4).unwrap_or(0) as i32;
    }
    out
}
