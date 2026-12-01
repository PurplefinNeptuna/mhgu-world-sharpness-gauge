//! The fake memory and fixtures the host tests share.
#![allow(dead_code)]
use sharpness_gauge_core::{
    CONTROLLER_ROW, MAX_SHARPNESS, Memory, NODE_CHILD, NODE_DRAWABLE, NODE_FLAGS, NODE_SIBLING, NODE_VISIBLE,
    PLAYER_ARRAY, SESSION_CELL, SESSION_LOCAL_INDEX, SHARPNESS, SPLAYER_CELL,
};
use std::collections::BTreeMap;

pub const BASE: u32 = 0x0123_4000;

#[derive(Default)]
pub struct Fake {
    pub words: BTreeMap<u32, u32>,
}
impl Fake {
    pub fn put(&mut self, address: u32, value: u32) {
        self.words.insert(address, value);
    }
    pub fn get(&self, address: u32) -> Option<u32> {
        self.words.get(&address).copied()
    }
}
impl Memory for Fake {
    fn word(&self, address: u32) -> Option<u32> {
        self.get(address)
    }
}

/// A plain `current * 10_000 / maximum` bar, clamped, in basis points: the reference for a gauge
/// whose points sit in one band, which is what a tier rule answering 0 for any points gives.
pub fn ratio(current: i32, maximum: i32) -> Option<u32> {
    if maximum <= 0 {
        return None;
    }
    Some(((current as i64 * 10_000 / maximum as i64).clamp(0, 10_000)) as u32)
}

/// Build the gauge controller fixture: animation row (id 4, packed counts 4 objects and 15
/// sequences, first object 29), the bar, glow and edge as siblings, and a local player with
/// 150/160 points.
pub fn gauge_fixture() -> Fake {
    let mut fake = Fake::default();
    let (row, controller, root, sharp, efx, edge, player) =
        (0x5000u32, 0x6000u32, 0x7000u32, 0x7100u32, 0x7200u32, 0x7300u32, 0x9c00u32);
    fake.put(BASE + SESSION_CELL, 0x3000);
    fake.put(0x3000 + SESSION_LOCAL_INDEX, 0);
    fake.put(BASE + SPLAYER_CELL, 0x4000);
    fake.put(0x4000 + PLAYER_ARRAY, player);
    fake.put(player + SHARPNESS, 150);
    fake.put(player + MAX_SHARPNESS, 160);
    fake.put(controller + CONTROLLER_ROW, row);
    fake.put(controller + NODE_CHILD, root);
    fake.put(row, 4); // animation id
    fake.put(row + 4, 4 | (15 << 16)); // objects | sequences << 16
    fake.put(row + 0x0c, 29); // first object row
    fake.put(root + NODE_FLAGS, NODE_VISIBLE);
    fake.put(root + NODE_CHILD, sharp);
    fake.put(sharp + NODE_FLAGS, NODE_VISIBLE | NODE_DRAWABLE);
    fake.put(sharp + NODE_SIBLING, efx);
    fake.put(efx + NODE_FLAGS, NODE_VISIBLE | NODE_DRAWABLE);
    fake.put(efx + NODE_SIBLING, edge);
    // The edge glyph is drawable but its visibility bit is clear, which is what the looping
    // tiers do.
    fake.put(edge + NODE_FLAGS, NODE_DRAWABLE);
    fake
}
