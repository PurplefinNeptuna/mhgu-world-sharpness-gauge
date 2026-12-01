//! Exact 32-byte windows from the original main NSO. Ghidra's imported .text differs
//! from the target, so signatures come only from these bytes (recorded in
//! work/world-sharpness-gauge/PHASE0_RESEARCH.md). scripts/verify.py rechecks every
//! window against the supplied input before a candidate is packaged. At start the plugin
//! compares only `BUILD_NOTE` and the first 8 bytes of each hook target's window.

/// The GNU note holding the 16-byte build ID, with its header and name.
pub const BUILD_NOTE: (u32, [u8; 32]) = (0x172e52c, [
    0x04, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x47, 0x4e, 0x55, 0x00,
    0xfb, 0x08, 0xf1, 0xd2, 0x0f, 0xd1, 0x20, 0x4f, 0xe7, 0x07, 0x06, 0x72, 0x77, 0x7f, 0x86, 0x9b,
]);
pub const HOOK: u32 = 0xa494a0;
/// The instance draw entry main+0xa39300: the caller of the walker. Its 12-word
/// window is already a required signature below, and its first argument is the
/// cGUIInstance that owns the row's controller at instance+0xdc.
/// Same 12-word pattern as the SIGNATURES entry for 0xa39300, from original main.
pub const INSTANCE_HOOK: u32 = 0xa39300;
/// The cGUIObjScissorMask enter handler main+0xa4ba94, reached through the class vtable
/// during the draw walk. It is the call that reads the mask's rectangle at +0xb0..+0xbc and
/// applies the scissor, rebuilding that rectangle first from the node's own transform and
/// authored pair while `+0xa4` bit 1 is set, so it is the point where written inputs are
/// certain to be the ones that get applied.
pub const MASK_ENTER_HOOK: u32 = 0xa4ba94;
/// `uPlayerBase::calculateSharpnessType`, `(player, s32 points) -> u32 tier`: the game's own
/// points-to-tier rule. The fill calls it, never hooks it, and its 32-byte window below is one of
/// the required signatures, so no call happens unless these bytes are in place. It tail-calls the
/// level object's vtable slot 0x84 (main+0xf4794) with the points, and returns 0, the red tier, on
/// every gate and lookup failure.
pub const CALCULATE_SHARPNESS_TYPE: u32 = 0x29cdfc;
/// The texture draw slot 0x3c main+0xa4fc9c, `(node, context)`. It uploads the node's matrix through
/// main+0xa4eb9c or main+0xa3e3b0, and a plugin that rescales the HUD edits that uploaded block.
pub const TEXTURE_DRAW_HOOK: u32 = 0xa4fc9c;
pub const SIGNATURES: &[(u32, [u8; 32])] = &[
    // main+0xa494a0: draw walker entry; the hook target. A push of four saved
    // registers plus lr, so the relocated window has no PC-relative operand; unique
    // 12-word pattern.
    (0xa494a0, [
        48, 72, 45, 233, 1, 64, 160, 225,
        128, 16, 144, 229, 0, 0, 81, 227,
        48, 136, 189, 8, 140, 32, 208, 229,
        1, 0, 18, 227, 64, 0, 0, 10,
    ]),
    // main+0xa49b28: animation controller setup; sizes the draw cache from the animation row counts
    (0xa49b28, [
        16, 64, 45, 233, 0, 64, 160, 225,
        0, 48, 160, 227, 156, 16, 132, 229,
        160, 32, 132, 229, 8, 0, 145, 229,
        32, 24, 160, 225, 32, 8, 83, 225,
    ]),
    // main+0xa39300: instance draw; the caller that hands the controller to the draw walker
    (0xa39300, [
        240, 79, 45, 233, 28, 176, 141, 226,
        4, 208, 77, 226, 6, 139, 45, 237,
        128, 208, 77, 226, 31, 208, 195, 231,
        1, 64, 160, 225, 0, 80, 160, 225,
    ]),
    // main+0xa37c1c: scissor routine; writes the effective clip into the draw object
    (0xa37c1c, [
        240, 65, 45, 233, 1, 10, 145, 237,
        49, 42, 144, 237, 4, 32, 144, 229,
        51, 26, 144, 237, 3, 58, 145, 237,
        0, 112, 160, 227, 200, 224, 130, 226,
    ]),
    // main+0xa4e628: sprite prepaint; intersects the live scissor rect with the sprite rect
    (0xa4e628, [
        240, 72, 45, 233, 16, 208, 77, 226,
        0, 80, 160, 225, 1, 64, 160, 225,
        5, 96, 160, 225, 204, 0, 182, 229,
        4, 16, 150, 229, 1, 0, 17, 227,
    ]),
    // main+0x61912c: HUD widget driver; its case 8 reads player +0x2784, not the sharpness tier
    (0x61912c, [
        240, 79, 45, 233, 36, 208, 77, 226,
        0, 64, 160, 225, 156, 84, 253, 235,
        16, 3, 159, 229, 76, 128, 132, 226,
        0, 96, 160, 227, 1, 160, 160, 227,
    ]),
    // main+0x276278: sPlayer::getMainPlayer; documented local-player lookup helper
    (0x276278, [
        16, 64, 45, 233, 0, 64, 160, 225,
        20, 0, 159, 229, 0, 0, 159, 231,
        0, 0, 144, 229, 65, 8, 6, 235,
        0, 1, 132, 224, 28, 0, 144, 229,
    ]),
    // main+0x3f8398: local hunter index reader over the session singleton
    (0x3f8398, [
        48, 0, 144, 229, 30, 255, 47, 225,
        48, 16, 128, 229, 30, 255, 47, 225,
        64, 16, 144, 229, 1, 16, 129, 226,
        64, 16, 128, 229, 92, 16, 159, 229,
    ]),
    // main+0x2ad288: uPlayerQuest::adjustSharpness; the writer of mSharpness during a quest
    (0x2ad288, [
        240, 72, 45, 233, 2, 96, 160, 225,
        1, 80, 160, 225, 0, 64, 160, 225,
        140, 58, 255, 235, 1, 0, 80, 227,
        121, 0, 0, 26, 4, 0, 160, 225,
    ]),
    // main+0x26893c: uPlayerBase::getSharpnessType; returns mSharpnessType verbatim
    (0x26893c, [
        240, 19, 1, 227, 1, 0, 144, 231,
        30, 255, 47, 225, 0, 10, 183, 238,
        30, 255, 47, 225, 0, 0, 160, 227,
        30, 255, 47, 225, 0, 0, 160, 227,
    ]),
    // main+0x29cdfc: uPlayerBase::calculateSharpnessType; the fill's points-to-tier call. Its
    // window contains a relative `bl`, which is fine for a compare window and fatal only for a
    // relocated hook, and nothing hooks this function.
    (0x29cdfc, [
        240, 72, 45, 233, 1, 64, 160, 225,
        1, 16, 160, 227, 0, 96, 160, 225,
        118, 126, 255, 235, 0, 80, 160, 227,
        0, 0, 80, 227, 38, 0, 0, 26,
    ]),
    // main+0xa4faf0: cGUIObjTexture setTexture
    (0xa4faf0, [
        16, 64, 45, 233, 0, 64, 160, 225,
        120, 0, 148, 229, 0, 0, 80, 227,
        12, 0, 0, 10, 0, 33, 148, 229,
        1, 0, 82, 225, 16, 128, 189, 8,
    ]),
    // main+0xa4fb58: cGUIObjTexture setTextureRect
    (0xa4fb58, [
        16, 64, 45, 233, 0, 64, 160, 225,
        0, 10, 145, 237, 67, 26, 148, 237,
        192, 26, 180, 238, 16, 250, 241, 238,
        14, 0, 0, 26, 1, 10, 145, 237,
    ]),
    // main+0xa4ba20: cGUIObjScissorMask Enable setter
    (0xa4ba20, [
        164, 32, 144, 229, 31, 32, 192, 231,
        17, 32, 192, 231, 164, 32, 128, 229,
        30, 255, 47, 225, 216, 42, 193, 225,
        240, 32, 192, 225, 30, 255, 47, 225,
    ]),
    // main+0xa4ba40: cGUIObjScissorMask Size setter
    (0xa4ba40, [
        48, 72, 45, 233, 216, 74, 192, 225,
        208, 32, 193, 225, 5, 48, 35, 224,
        4, 80, 34, 224, 3, 48, 149, 225,
        48, 136, 189, 8, 168, 32, 128, 229,
    ]),
    // main+0xa4844c: the native sibling linker. It stores the second argument into
    // the first argument's sibling link at +0x6c, then copies the first argument's
    // parent into the attached node. main+0xa48460 is the native child linker: it
    // stores the second argument into the first's child link at +0x68, then stores
    // the first argument into the attached node's parent link at +0x70. The
    // insertion calls both.
    (0xa4844c, [
        108, 16, 128, 229, 0, 0, 81, 227,
        112, 0, 144, 21, 112, 0, 129, 21,
        30, 255, 47, 225, 0, 0, 81, 227,
        104, 16, 128, 229, 112, 0, 129, 21,
    ]),
    (0xa48460, [
        0, 0, 81, 227, 104, 16, 128, 229,
        112, 0, 129, 21, 30, 255, 47, 225,
        48, 72, 45, 233, 96, 32, 144, 229,
        1, 64, 160, 225, 92, 16, 144, 229,
    ]),
    // main+0xa4b6cc: cGUIObjScissorMask factory; it allocates 0xd0 bytes through the
    // mask DTI's own MT allocator. Called, never hooked.
    (0xa4b6cc, [
        16, 64, 45, 233, 40, 0, 159, 229,
        0, 64, 159, 231, 4, 0, 160, 225,
        102, 123, 245, 235, 0, 16, 144, 229,
        28, 48, 148, 229, 16, 32, 160, 227,
    ]),
    // main+0x7aa47c: MtDti::getAllocator, the DTI's MT allocator getter. Ghidra names it;
    // Key Quest Markers calls the same entry to allocate game-owned GUI memory. Called,
    // never hooked. Window from original main.
    (0x7aa47c, [
        16, 16, 159, 229, 24, 0, 144, 229,
        1, 16, 159, 231, 208, 11, 229, 231,
        0, 1, 145, 231, 30, 255, 47, 225,
        192, 239, 8, 1, 48, 72, 45, 233,
    ]),
    // main+0xa4ba94: the mask enter handler; a hook target. A push of the callee-saved
    // registers plus lr, then a frame-pointer set-up from the stack pointer: no
    // PC-relative operand in the relocated eight bytes.
    (0xa4ba94, [
        240, 77, 45, 233, 24, 176, 141, 226,
        80, 208, 77, 226, 31, 208, 195, 231,
        0, 80, 160, 225, 1, 128, 160, 225,
        164, 0, 149, 229, 2, 0, 16, 227,
    ]),
    // The twelve style setters Key Quest Markers' badge calls on cGUIObjTexture, in its
    // order: the same offsets its accepted signature record verifies (mods/key-quest-markers/
    // src/signatures.rs), with their 32-byte windows rechecked here against the same main NSO.
    // main+0x0a47a04: cGUIObjTexture Priority setter
    (0xa47a04, [
        0, 72, 45, 233, 0, 32, 160, 225,
        92, 192, 178, 229, 4, 224, 146, 229,
        126, 48, 255, 230, 1, 0, 83, 225,
        0, 136, 189, 8, 255, 63, 15, 227,
    ]),
    // main+0x0a47a94: cGUIObjTexture FixFrame setter
    (0xa47a94, [
        84, 32, 144, 229, 0, 0, 81, 227,
        2, 48, 160, 225, 159, 49, 195, 231,
        8, 48, 130, 19, 84, 48, 128, 229,
        30, 255, 47, 225, 240, 72, 45, 233,
    ]),
    // main+0x0a4a9f4: cGUIObjTexture ControlPoint setter
    (0xa4a9f4, [
        160, 32, 144, 229, 15, 48, 2, 226,
        1, 0, 83, 225, 30, 255, 47, 1,
        17, 32, 195, 231, 160, 32, 128, 229,
        0, 16, 144, 229, 80, 16, 145, 229,
    ]),
    // main+0x0a4aa24: cGUIObjTexture ReferencePosition setter
    (0xa4aa24, [
        160, 32, 144, 229, 16, 48, 2, 226,
        35, 2, 49, 225, 30, 255, 47, 1,
        31, 34, 196, 231, 1, 18, 130, 225,
        160, 16, 128, 229, 84, 16, 144, 229,
    ]),
    // main+0x0a4aa5c: cGUIObjTexture ReferenceRotation setter
    (0xa4aa5c, [
        160, 32, 144, 229, 32, 48, 2, 226,
        163, 2, 49, 225, 30, 255, 47, 1,
        159, 34, 197, 231, 129, 18, 130, 225,
        160, 16, 128, 229, 84, 16, 144, 229,
    ]),
    // main+0x0a4aa94: cGUIObjTexture ReferenceScaleX setter
    (0xa4aa94, [
        160, 32, 144, 229, 82, 51, 225, 231,
        1, 0, 83, 225, 30, 255, 47, 1,
        17, 35, 199, 231, 160, 32, 128, 229,
        84, 16, 144, 229, 2, 24, 129, 227,
    ]),
    // main+0x0a4aac8: cGUIObjTexture ReferenceScaleY setter
    (0xa4aac8, [
        160, 32, 144, 229, 82, 52, 225, 231,
        1, 0, 83, 225, 30, 255, 47, 1,
        17, 36, 201, 231, 160, 32, 128, 229,
        84, 16, 144, 229, 2, 24, 129, 227,
    ]),
    // main+0x0a4aafc: cGUIObjTexture ReferenceScaleZ setter
    (0xa4aafc, [
        160, 32, 144, 229, 82, 53, 225, 231,
        1, 0, 83, 225, 30, 255, 47, 1,
        17, 37, 203, 231, 160, 32, 128, 229,
        84, 16, 144, 229, 2, 24, 129, 227,
    ]),
    // main+0x0a4dc24: cGUIObjTexture BlendState setter
    (0xa4dc24, [
        204, 32, 144, 229, 208, 48, 144, 229,
        17, 34, 203, 231, 204, 32, 128, 229,
        208, 48, 128, 229, 30, 255, 47, 225,
        45, 10, 144, 237, 46, 10, 208, 237,
    ]),
    // main+0x0a4dc54: cGUIObjTexture Reverse setter
    (0xa4dc54, [
        0, 72, 45, 233, 0, 32, 160, 225,
        204, 224, 178, 229, 1, 58, 14, 226,
        35, 6, 49, 225, 0, 136, 189, 8,
        1, 0, 81, 227, 4, 192, 146, 229,
    ]),
    // main+0x0a4dca0: cGUIObjTexture Mask setter
    (0xa4dca0, [
        204, 32, 144, 229, 208, 48, 144, 229,
        17, 32, 195, 231, 204, 32, 128, 229,
        208, 48, 128, 229, 30, 255, 47, 225,
        216, 45, 193, 225, 240, 32, 192, 225,
    ]),
    // main+0x0a4fa5c: cGUIObjTexture SamplerState setter
    (0xa4fc9c, [
        240, 71, 45, 233, 8, 208, 77, 226,
        0, 80, 160, 225, 1, 64, 160, 225,
        4, 1, 149, 229, 0, 0, 80, 227,
        40, 0, 144, 21, 0, 0, 80, 19,
    ]),
    (0xa4fa5c, [
        8, 33, 144, 229, 15, 48, 2, 226,
        1, 0, 83, 225, 30, 255, 47, 1,
        17, 32, 195, 231, 8, 33, 128, 229,
        0, 16, 144, 229, 80, 16, 145, 229,
    ]),
];
