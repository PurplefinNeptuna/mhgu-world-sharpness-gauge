//! Building what the insertion adds to the gauge row: the allocator it borrows, the clip node, the grown object
//! map and draw cache, and the shade blade.
use super::*;

/// A DTI's MT allocator and its free (main+0x7aa47c is `MtDti::getAllocator`). Game-owned GUI
/// memory must come from and go back to this allocator, not Forge's malloc.
pub(super) struct Allocator {
    handle: u32,
    free: u32,
}

impl Allocator {
    fn find(name: &str) -> Option<Self> {
        let dti = MtDti::find(name)?;
        let getter: u32 = base() + 0x7aa47c;
        let handle = memory::call1(getter, dti as *const _ as u32)?;
        let free = memory::method(handle, 0x34)?;
        Some(Self { handle, free })
    }
    /// Slot 0x1c is `memAlloc(bytes, align)`, the Key Quest Markers-verified signature: both
    /// arguments, align 16, which is also what the published block's &15 gate asks for.
    fn alloc(&self, bytes: u32) -> Option<u32> {
        let f = memory::method(self.handle, 0x1c)?;
        memory::call3(f, self.handle, bytes, 16).filter(|p| *p != 0)
    }
    /// Slot 0x20 is the allocate the class's objects are built with: `(bytes, align, dti id)`,
    /// the id the destructor frees the block by.
    fn alloc_text(&self, bytes: u32, id: u32) -> Option<u32> {
        let f = memory::method(self.handle, TEXTURE_ALLOC_SLOT)?;
        memory::call4(f, self.handle, bytes, 16, id).filter(|p| *p != 0)
    }
    fn release(&self, pointer: u32) {
        if pointer != 0 {
            let _ = memory::call2(self.free, self.handle, pointer);
        }
    }
}

/// Build the node the shade's clip needs. It comes from the class factory the accepted mask build
/// uses (main+0xa4b6cc: it allocates the 0xd0-byte object through the mask DTI's MT allocator and
/// constructs it), borrows the bar's owning cGUI and resource, and carries its own marker word so
/// the accepted mask's enter hook ignores it.
///
/// It gets the accepted rebuild-and-apply pair, so its box is rebuilt from its translation and
/// authored pair every frame, and its scope clips whatever is drawn inside it. Its flags carry bit 17
/// (main+0xa4964c / main+0xa4969c): the transform walk composes a node with its parent's matrix only
/// while that bit is set, and passes it down, so without it the clip node and the copy under it keep
/// the identity matrix their constructors left and never take the gauge row's transform.
pub(super) fn build_clip_node(owner: u32, resource: u32) -> Result<u32, u32> {
    let dti = MtDti::find("cGUIObjScissorMask").ok_or(53u32)?;
    let node = memory::call0(base() + MASK_FACTORY).ok_or(53u32)?;
    if node == 0 || !is_type(node, dti as *const _ as u32) {
        return Err(53);
    }
    let owned = memory::method(node, 0x04);
    let ready = memory::write_word(node + MASK_ID, CLIP_MARKER)
        && memory::write_word(node + MASK_OWNER, owner)
        && memory::write_word(node + MASK_RESOURCE, resource)
        // The node has to stay drawable, or the walker skips the subtree under it; the scissor is a
        // separate word at +0xa4. Bit 17 is the walk's own gate (main+0xa4964c / main+0xa4969c): with
        // it the walk calls this node's setMatrix with the root's matrix and pushes it down to the
        // copy; without it this node and the copy keep their constructor's matrix.
        && memory::word(node + TEX_FLAGS).is_some_and(|word| {
            memory::write_word(node + TEX_FLAGS, word | NODE_DRAWABLE | 1 | TRANSFORM_DIRTY)
        })
        && memory::write_word(node + MASK_FLAGS, REBUILD_ONLY);
    if !ready {
        if let Some(destructor) = owned {
            let _ = memory::call1(destructor, node);
        }
        return Err(54);
    }
    Ok(node)
}

/// Grow the row's object array by one entry and publish both aliases. `entries` is the length
/// main+0x5456e4 indexes with, so the block and the new entry have to be in place before the
/// tree gains a node: a fifth node against a four-word array is read past its end.
pub(super) fn grow_map(instance: u32, root: u32, entries: u32, node: u32, extra: [u32; 3]) -> Result<u32, u32> {
    let old = memory::word(instance + 0xd8).ok_or(43u32)?;
    if old == 0 || memory::word(root + 0xa0).ok_or(43u32)? != old {
        return Err(43);
    }
    let allocator = Allocator::find("cGUIInstance").ok_or(42u32)?;
    let appended = 1 + extra.iter().filter(|word| **word != 0).count() as u32;
    let bytes = (entries + appended) * 4;
    let fresh = match allocator.alloc(bytes) {
        Some(pointer) if pointer & 15 == 0 => pointer,
        Some(pointer) => {
            allocator.release(pointer);
            return Err(42);
        }
        None => return Err(42),
    };
    let mut published = memory::copy_words(old, fresh, entries as usize)
        && memory::write_word(fresh + entries * 4, node);
    for slot in 0..3usize {
        if extra[slot] != 0 {
            published = published && memory::write_word(fresh + (entries + slot as u32 + 1) * 4, extra[slot]);
        }
    }
    if !published {
        allocator.release(fresh);
        return Err(43);
    }
    if !memory::write_word(instance + 0xd8, fresh) || !memory::write_word(root + 0xa0, fresh) {
        allocator.release(fresh);
        return Err(43);
    }
    // shortcut: the old 4-word block leaks, 16 bytes per quest. The game allocates a row's map
    // through this DTI's allocator (FUN_01401bc0, align 16) and frees it the same way in
    // setAnimationId main+0xa38828, so releasing it here should be sound, but no run has tried
    // it. Upgrade: release it through `allocator` in a version that gets a run.
    Ok(fresh)
}

/// Resize the row's draw block for the extended object count, through the root's own
/// allocate/free pair (slots 0x58/0x5c) so the root's destructor frees an allocation the root
/// made. The block's prefix (`sequences * 12` bytes) is live animation state: row setup
/// (main+0xa484c4) points every object's `+0x64` at its track slice there, and the row update
/// (main+0xa4915c) evaluates and writes those tracks each frame. So the prefix is copied and every
/// `map_words` entry of the published map that points into it is moved to the new block before the
/// old one is freed; the record area after the prefix starts zeroed.
pub(super) fn grow_cache(root: u32, objects: u32, sequences: u32, map: u32, map_words: u32) -> Result<(u32, u32), u32> {
    const TRACK_POINTER: u32 = 0x64;
    let (size, prefix, area) = sharpness_gauge_core::cache_layout(objects, sequences);
    let allocate = memory::method(root, 0x58).ok_or(44u32)?;
    let release = memory::method(root, 0x5c).ok_or(44u32)?;
    let old_alloc = memory::word(root + 0xa4).unwrap_or(0);
    if old_alloc == 0 || map_words as usize > 16 {
        return Err(44);
    }
    let fresh = memory::call2(allocate, root, size).ok_or(45u32)?;
    if fresh == 0 || fresh & 15 != 0 || !memory::writable(fresh, size as usize) {
        if fresh != 0 {
            let _ = memory::call2(release, root, fresh);
        }
        return Err(45);
    }
    if !memory::zero_words(fresh, (size / 4) as usize)
        || !memory::copy_words(old_alloc, fresh, (prefix / 4) as usize)
    {
        let _ = memory::call2(release, root, fresh);
        return Err(46);
    }
    // Every new track pointer is worked out and its word proven writable before any is written,
    // so a failure leaves no object pointing into a block that is about to be released.
    let mut moves = [(0u32, 0u32); 16];
    let mut count = 0;
    for index in 0..map_words {
        let node = memory::word(map + index * 4).unwrap_or(0);
        if node == 0 {
            continue;
        }
        let Some(pointer) = memory::word(node + TRACK_POINTER) else {
            let _ = memory::call2(release, root, fresh);
            return Err(46);
        };
        if let Some(moved) = sharpness_gauge_core::relocate_prefix(pointer, old_alloc, prefix, fresh) {
            if !memory::writable(node + TRACK_POINTER, 4) {
                let _ = memory::call2(release, root, fresh);
                return Err(46);
            }
            moves[count] = (node + TRACK_POINTER, moved);
            count += 1;
        }
    }
    for &(address, moved) in &moves[..count] {
        let _ = memory::write_word(address, moved);
    }
    if !memory::write_word(root + 0xa4, fresh) || !memory::write_word(root + 0x80, fresh + prefix)
    {
        // Put the objects back on the old block, which is still live, before releasing the new one.
        for &(address, moved) in &moves[..count] {
            let _ = memory::write_word(address, moved - fresh + old_alloc);
        }
        let _ = memory::call2(release, root, fresh);
        return Err(46);
    }
    // The root's own destructor frees root+0xa4 through slot 0x5c, so the block it replaces goes
    // back the same way, now that no object's track pointer is left in it.
    if old_alloc != fresh {
        let _ = memory::call2(release, root, old_alloc);
    }
    Ok((fresh, area / 8))
}

/// Build the dim blade: a `cGUIObjTexture` allocated through its own DTI's MT allocator (slot
/// 0x20 with the DTI id) and constructed by the class's standalone constructor on a zeroed block,
/// then given the bar's owner, resource, texture id, sampler state, authored size, position and flat
/// colours. Nothing is linked and no field is copied from the bar: the node has no animation entry, so
/// no keyframe writes to it, which is what keeps it constant and non-pulsing and leaves `Txt_sharp`'s
/// own keyframes untouched. Stages 50..52.
pub(super) fn build_dim(bar: u32) -> Result<u32, u32> {
    let dti = MtDti::find("cGUIObjTexture").ok_or(50u32)?;
    let (owner, resource, gui, texture) = (
        memory::word(bar + TEX_OWNER).ok_or(50u32)?,
        memory::word(bar + TEX_RESOURCE).ok_or(50u32)?,
        memory::word(bar + TEX_GUI).ok_or(50u32)?,
        memory::word(bar + TEX_TEXTURE_ID).ok_or(50u32)?,
    );
    if owner == 0 || resource == 0 || texture == 0 {
        return Err(50);
    }
    // No cGUI to resolve a texture id through: the setter would leave the texture object 0, so
    // say so at the stage that reports it instead of building a node that cannot draw.
    if gui == 0 {
        return Err(52);
    }
    // The bar's live quad, in floats: its authored pair (88.0 x 24.0 on the measured bar) and its
    // position pair. The shadow keeps this quad for its whole life; the per-frame write moves the
    // clip mask over it, which is what limits the part that shows.
    let (authored, bar_position) = (window_at(bar, TEX_AUTHORED), window_at(bar, TEX_POSITION));
    let (copy_position, copy_size) = ([bar_position[0], bar_position[1]], [authored[0], authored[1]]);
    // The bar's own sampler state, the low nibble of the style byte at +0x108 where main+0xa4fa5c
    // stores it. `hud0-sharpness.json` authors Txt_sharp with SamplerState 2; on the badge's 0 the
    // copy's edges are filtered by a different sampler than the blade part it sits beside.
    let sampler = memory::word(bar + TEX_SAMPLER).ok_or(50u32)? & 0xf;
    let allocator = Allocator::find("cGUIObjTexture").ok_or(50u32)?;
    let node = match allocator.alloc_text(TEXTURE_SIZE, dti.id()) {
        Some(pointer) if pointer & 15 == 0 => pointer,
        Some(pointer) => {
            allocator.release(pointer);
            return Err(50);
        }
        None => return Err(50),
    };
    // The block comes from a recycled pool, so it arrives as freed-heap fill: constructor inputs
    // and every field the constructor leaves alone have to read 0 first.
    if !memory::zero_words(node, (TEXTURE_SIZE / 4) as usize) {
        allocator.release(node);
        return Err(50);
    }
    let built = memory::call1(base() + TEXTURE_CTOR, node).is_some_and(|got| got == node);
    if !built
        || !is_type(node, dti as *const _ as u32)
        || !memory::writable(node, TEXTURE_SIZE as usize)
    {
        // Not constructed: the block is still ours, so it goes back to its allocator.
        allocator.release(node);
        return Err(51);
    }
    // Constructed: the native destructor owns the block from here. A failure calls the
    // destructor and never the allocator's free - the destructor frees through this allocator.
    let owned = memory::method(node, 0x04);
    // The Key Quest Markers order: identity and ownership, the quad, the flags, the style setters,
    // the colours, the texture id last (its first test is the resource at +0x78, so it runs after
    // that word is written), then the atlas rectangle through its setter, given the bar's own four
    // floats at `+0x10c` so the copy starts on the band the bar is drawing.
    let ready = memory::write_word(node + TEX_MID, DIM_MARKER)
        && memory::write_word(node + TEX_GUI, gui)
        && memory::write_word(node + TEX_OWNER, owner)
        && memory::write_word(node + TEX_RESOURCE, resource)
        && memory::write_word(node + TEX_POSITION, copy_position[0].to_bits())
        && memory::write_word(node + TEX_POSITION + 4, copy_position[1].to_bits())
        && memory::write_word(node + TEX_AUTHORED, copy_size[0].to_bits())
        && memory::write_word(node + TEX_AUTHORED + 4, copy_size[1].to_bits())
        && memory::word(node + TEX_FLAGS).is_some_and(|flags| {
            memory::write_word(node + TEX_FLAGS, flags | DRAWABLE_AND_DIRTY)
        })
        && STYLE_SETTERS
            .iter()
            .enumerate()
            .all(|(index, (setter, value))| {
                // The last setter is SamplerState, and it takes the bar's own state.
                let value = if index + 1 == STYLE_SETTERS.len() {
                    sampler
                } else {
                    *value
                };
                memory::call2(base() + setter, node, value).is_some()
            })
        && (0..4usize).all(|corner| {
            memory::write_word(node + TEX_COLOURS + corner as u32 * 4, DIM_COLOUR)
        })
        && memory::call2(base() + TEXTURE_SETTER, node, texture)
            .is_some_and(|_| memory::word(node + TEX_TEXTURE_OBJECT).is_some_and(|p| p != 0))
        && memory::call2(base() + TEXTURE_RECT_SETTER, node, bar + NODE_TEXTURE_RECT).is_some();
    if !ready {
        if let Some(destructor) = owned {
            let _ = memory::call1(destructor, node);
        }
        return Err(52);
    }
    Ok(node)
}

/// Keep the clip mask's box on the part of the blade past the cut: its translation (`+0x40/+0x44`)
/// at the shade's left edge and the bar rect's top, its authored pair (`+0xa8/+0xac`) the box's
/// width and height. The mask no longer clips (`REBUILD_ONLY`); these are the writes the accepted
/// build made every frame, kept so the copy below the mask is placed exactly as it was. The copy's
/// window and its cut are `crop_before`'s.
pub(super) fn write_shade(clip: u32, rect: [i32; 4], ratio_bp: u32) {
    let box_words = if ratio_bp == u32::MAX {
        [rect[2], rect[1], rect[2], rect[3]]
    } else {
        dim_box(rect, ratio_bp)
    };
    let width = (box_words[2] - box_words[0]).max(1) as u32;
    let height = (rect[3] - rect[1]).max(1) as u32;
    // The box's corner is the mask node's own matrix translation: main+0xa4b390 reads the node's
    // transform and nothing else, so this is the only lever that moves the shade along the blade.
    // The authored width spans forward from it, so the translation is the box's left edge.
    let _ = memory::write_word(clip + MASK_TRANSLATION, (box_words[0] as f32).to_bits());
    let _ = memory::write_word(clip + MASK_TRANSLATION + 4, (box_words[1] as f32).to_bits());
    if let Some(anchors) = memory::word(clip + MASK_ANCHORS) {
        if anchors & 0xf != 0 {
            let _ = memory::write_word(clip + MASK_ANCHORS, anchors & !0xf);
        }
    }
    let _ = memory::write_word(clip + MASK_X_SCALE, 1.0f32.to_bits());
    let _ = memory::write_word(clip + MASK_X_SCALE + 4, 0f32.to_bits());
    let _ = memory::write_word(clip + MASK_SIZE, width);
    let _ = memory::write_word(clip + MASK_SIZE + 4, height);
    let _ = memory::write_word(clip + MASK_FLAGS, REBUILD_ONLY);
}
