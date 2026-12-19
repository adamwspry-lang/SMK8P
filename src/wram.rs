pub const NUM_KART_SLOTS: u8 = 8;
pub const LOCAL_KART_SLOT: u8 = 0;

pub const RACER_STRUCT_BASE: usize = 0x1000;
pub const RACER_STRUCT_SIZE: usize = 0x100;
pub const CURRENT_LAP_OFFSET: usize = 0xC1;
pub const LAP_NOT_STARTED_VALUE: u8 = 0x7F;
pub const RACE_STARTED_LAP_VALUE: u8 = 0x80;
pub const CURRENT_LAP_LAP2_VALUE: u8 = 0x81;
pub const FINISHED_LAP_VALUE: u8 = 0x85;
pub const Z_POSITION_OFFSET: usize = 0x20;

pub const Z_POSITION_HIGH_BYTE_OFFSET: usize = 0x21;
pub const Z_POSITION_HIGH_BYTE_NONCOLLIDE: u8 = 0xFF;
pub const Z_POSITION_HIGH_BYTE_GHOST: u8 = 0x01;
pub const CHECKPOINT_OFFSET: usize = 0xC0;
pub const CHECKPOINT_COUNT_ADDR: usize = 0x0148;
pub const CURRENT_TILE_INDEX_OFFSET: usize = 0x58;
pub const CURRENT_TILE_TYPE_OFFSET: usize = 0x68;

pub const TOP_SCREEN_SPRITE_Y_OFFSET: usize = 0x2E;
pub const TOP_SCREEN_SPRITE_TEMP_Y_OFFSET: usize = 0x38;
pub const BOTTOM_SCREEN_SPRITE_Y_OFFSET: usize = 0x34;
pub const BOTTOM_SCREEN_SPRITE_TEMP_Y_OFFSET: usize = 0x3A;

pub const RNG_ADDR: usize = 0x1F26;

pub const GAMEMODE_ADDR: usize = 0x0036;
pub const GAMEMODE_NONE: u8 = 0x00;
pub const GAMEMODE_IN_RACE: u8 = 0x02;
pub const GAMEMODE_TITLE: u8 = 0x04;
pub const GAMEMODE_TRACK_SELECT: u8 = 0x08;
pub const GAMEMODE_RESULTS: u8 = 0x0A;

pub const RESULTS_READY_ADDR: usize = 0x1980;
pub const RESULTS_READY_VALUE: u16 = 0x000F;
pub const CUP_NUMBER_ADDR: usize = 0x0150;
pub const RACE_NUMBER_ADDR: usize = 0x0152;
pub const RACE_CC_ADDR: usize = 0x0030;
pub const CC_50: u8 = 0x00;
pub const CC_100: u8 = 0x02;
pub const CC_150: u8 = 0x04;

pub const LAP_COUNTER_DISPLAY_ADDR: usize = 0x0154;
pub const LAP_COUNTER_BASE_SUBTRAHEND: u8 = 0x7E;
pub const LAP_COUNTER_CLAMP_FLOOR_SOURCE: u8 = 0x80;
pub const LAP_COUNTER_CLAMP_FLOOR_VALUE: u8 = 0x02;
pub const LAP_COUNTER_CLAMP_CEILING_SOURCE: u8 = 0x84;
pub const LAP_COUNTER_CLAMP_CEILING_VALUE: u8 = 0x06;

pub fn cc_label(cc: u8) -> &'static str {
    match cc {
        CC_50 => "50cc",
        CC_100 => "100cc",
        CC_150 => "150cc",
        _ => "???",
    }
}

pub const LAKITU_SCRIPT_PTR_ADDR: usize = 0x1C04;
pub const LAKITU_PARKED_VALUE: u16 = 0xDC06;
pub const PAUSE_MENU_ADDR: usize = 0x0163;
pub const PAUSE_MENU_OPEN_BIT: u8 = 0x80;
pub const MAILBOX_ADDR: usize = 0x0E58;
pub const CAN_ENTER_RACE_BIT: u8 = 0b0000_0001;
pub const ALL_READY_BIT: u8 = 0b0000_0010;
pub const TT_COLLISION_DISABLE_BIT: u8 = 0b0000_0100;


pub const ITEM_SLOTS_ADDR: usize = 0x1A00;
pub const ITEM_SLOT_SIZE: usize = 0x80;
pub const NUM_ITEM_SLOTS: usize = 2;
pub const ITEM_SLOT_OCCUPIED_OFFSET: usize = 0x12;
pub const ITEM_SLOT_OCCUPIED_BIT: u16 = 0x8000;
pub const ITEM_SLOT_OWNER_OFFSET: usize = 0x6A;
pub const ITEM_SLOT_TYPE_OFFSET: usize = 0x70;
pub const ITEM_SLOT_Z_VELOCITY_OFFSET: usize = 0x26;
pub const ITEM_HIT_Z_VELOCITY_KICK: u16 = 0x0100;
pub const ITEM_SLOT_COLLISION_TIMER_OFFSET: usize = 0x42;
pub const ITEM_HIT_COLLISION_TIMER_VALUE: u16 = 0x8000;
pub const ITEM_HIT_FLAG: u16 = 0x8000;
pub const ITEM_TYPE_BANANA: u8 = 0;
pub const ITEM_TYPE_GREEN_SHELL: u8 = 1;
pub const ITEM_TYPE_RED_SHELL: u8 = 2;
pub const NUM_ITEM_TYPES: u8 = 3;
pub const ITEM_THROW_REQUEST_SLOT_SHIFT: u8 = 2;
pub const ITEM_THROW_REQUEST_SLOT_MASK: u16 = 0x001C;
pub const ITEM_THROW_REQUEST_TYPE_SHIFT: u8 = 5;
pub const ITEM_THROW_REQUEST_TYPE_MASK: u16 = 0x0060;
pub const ITEM_THROW_DIRECTION_BIT: u16 = 0x0800;
pub const ITEM_THROW_REQUEST_BITS_MASK: u16 =
    ITEM_THROW_REQUEST_SLOT_MASK | ITEM_THROW_REQUEST_TYPE_MASK | ITEM_THROW_DIRECTION_BIT;
pub const ITEM_THROW_REQUEST_PRESERVE_MASK: u16 = !ITEM_THROW_REQUEST_BITS_MASK;

pub const LIGHTNING_REQUEST_BIT: u16 = 0x0080;
pub const LIGHTNING_SLOT_SHIFT: u8 = 8;
pub const LIGHTNING_SLOT_MASK: u16 = 0x0700;
pub const LIGHTNING_REQUEST_BITS_MASK: u16 = LIGHTNING_REQUEST_BIT | LIGHTNING_SLOT_MASK;
pub const LIGHTNING_REQUEST_PRESERVE_MASK: u16 = !LIGHTNING_REQUEST_BITS_MASK;
pub const LIGHTNING_SFX_FLAG_ADDR: usize = 0x00D3;

pub const LOADING_SCREEN_BOOL_ADDR: usize = 0x0120;
pub const LOADING_SCREEN_BOOL_LOADING: u16 = 0x0000;

pub const TILE_MAP_BASE: usize = 0x1_0000;
pub const TILE_MAP_SIZE: usize = 0x4000;
pub const TILE_MAP_ROW_STRIDE: usize = 0x80;
pub const SURFACE_COIN: u8 = 0x1A;
pub const SURFACE_ITEM_PANEL_UNUSED: u8 = 0x14;

pub const VRAM_UPDATE_FLAG_ADDR: usize = 0x1E20;
pub const VRAM_UPDATE_GROUP_ADDR: usize = 0x1E22;
pub const ITEM_BOX_VRAM_DELTA: [i16; 4] = [0x0000, -1, -128, -129];

pub const HAZARD_SLOT_BASES: [usize; 4] = [0x1840, 0x18C0, 0x1940, 0x19C0];
pub const HAZARD_SLOT_SIZE: usize = 0x80;

pub const FISH_POS0_LO_OFFSET: usize = 0x1F;
pub const FISH_POS0_HI_OFFSET: usize = 0x20;
pub const FISH_VEL0_OFFSET: usize = 0x26;
pub const FISH_POS1_FRAC_OFFSET: usize = 0x17;
pub const FISH_POS1_WORD_OFFSET: usize = 0x18;
pub const FISH_VEL1_OFFSET: usize = 0x22;
pub const FISH_TGT1_OFFSET: usize = 0x28;
pub const FISH_POS2_FRAC_OFFSET: usize = 0x1B;
pub const FISH_POS2_WORD_OFFSET: usize = 0x1C;
pub const FISH_VEL2_OFFSET: usize = 0x24;
pub const FISH_TGT2_OFFSET: usize = 0x2A;

pub const THWOMP_POS_FRAC_OFFSET: usize = 0x1F;
pub const THWOMP_POS_WORD_OFFSET: usize = 0x20;
pub const THWOMP_VEL_OFFSET: usize = 0x26;
pub const THWOMP_STATE_OFFSET: usize = 0x28;
pub const THWOMP_CD_OFFSET: usize = 0x2A;

pub const MOLE_POS_LO_OFFSET: usize = 0x1F;
pub const MOLE_POS_HI_OFFSET: usize = 0x20;
pub const MOLE_VEL_OFFSET: usize = 0x26;
pub const MOLE_STATE_OFFSET: usize = 0x28;
pub const MOLE_CD_OFFSET: usize = 0x2A;

pub const TRACK_ID_FISH_KB1: u8 = 10;
pub const TRACK_ID_FISH_KB2: u8 = 16;
pub const TRACK_IDS_THWOMP: [u8; 4] = [3, 8, 13, 19];
pub const TRACK_IDS_MOLES: [u8; 2] = [7, 15];

pub const ENGINE_PITCH_OFFSET: usize = 0xC2;

pub const NEAREST_KART_DISTANCE_BEHIND_OFFSET: usize = 0x90;
pub const NEAREST_KART_DISTANCE_AHEAD_OFFSET: usize = 0x92;
pub const NEAREST_KART_PTR_BEHIND_OFFSET: usize = 0x94;
pub const NEAREST_KART_PTR_AHEAD_OFFSET: usize = 0x96;
pub const NO_NEARBY_KART_DISTANCE: u16 = 0xFFFF;

pub const DOPPLER_VALUE_ADDR: usize = 0x0E14;
pub const DOPPLER_OLD_VALUE_ADDR: usize = 0x0E16;

pub const CHARACTER_NUMBER_OFFSET: usize = 0x12;
pub const NUM_CHARACTERS: usize = 8;

pub const NUM_HELD_ITEM_ICONS: usize = 8;

pub const P1_ITEM_BOX_STATE_ADDR: usize = 0x0D71;
pub const P1_PREDETERMINED_ITEM_ADDR: usize = 0x0D7C;
pub const ITEM_BOX_STATE_FLASHING: u8 = 0x80;
pub const ITEM_BOX_STATE_READY: u8 = 0xC0;

pub fn item_id_to_icon_index(id: u8) -> Option<usize> {
    match id {
        0x00..=0x05 => Some(id as usize),
        0x07 => Some(6),
        0x08 => Some(7),
        _ => None,
    }
}

pub fn held_item_icon_index(ram: &[u8], kart_slot: u8) -> Option<usize> {
    if kart_slot != LOCAL_KART_SLOT {
        return None;
    }
    let state = *ram.get(P1_ITEM_BOX_STATE_ADDR)?;
    if state != ITEM_BOX_STATE_FLASHING && state != ITEM_BOX_STATE_READY {
        return None;
    }
    item_id_to_icon_index(*ram.get(P1_PREDETERMINED_ITEM_ADDR)?)
}

pub const X_POSITION_OFFSET: usize = 0x18;
pub const Y_POSITION_OFFSET: usize = 0x1C;

pub const TT_SPAWN_POINTS: &[(&str, u16, u16)] = &[
    ("MC1", 0x03A0, 0x023C),
    ("DP1", 0x0088, 0x020C),
    ("GV1", 0x03C0, 0x0250),
    ("BC1", 0x0398, 0x029C),
    ("MC2", 0x0390, 0x01B4),
    ("CI1", 0x0378, 0x023C),
    ("GV2", 0x0060, 0x0130),
    ("DP2", 0x0398, 0x0250),
    ("BC2", 0x0048, 0x0170),
    ("MC3", 0x0058, 0x01BC),
    ("KB1", 0x00B0, 0x0110),
    ("CI2", 0x0066, 0x029C),
    ("VL1", 0x00B8, 0x021C),
    ("BC3", 0x0398, 0x0140),
    ("MC4", 0x03A0, 0x023C),
    ("DP3", 0x007A, 0x0220),
    ("KB2", 0x02C0, 0x0138),
    ("GV3", 0x0060, 0x0130),
    ("VL2", 0x0370, 0x0204),
    ("RR", 0x0046, 0x01C0),
];

pub fn tt_spawn_point_for_track(track_index: u8) -> Option<(u16, u16)> {
    TT_SPAWN_POINTS.get(track_index as usize).map(|&(_, x, y)| (x, y))
}

pub const GP_RESULTS_HOOK_ROM_OFFSET: usize = 0x5C443;
pub const GP_RESULTS_LOOP_END_ROM_OFFSET: usize = 0x5C459;

pub const GP_RESULTS_NAME_TABLE_ADDR: usize = 0x1F40;
pub const GP_RESULTS_ENTRY_STRIDE: usize = 8;

pub const KART_SPRITE_VRAM_BYTE_OFFSET: usize = 0x8BC0;
pub const KART_SPRITE_REPLACEMENT_BYTES: [u8; 64] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0xFE, 0xAA, 0xFE, 0xD4, 0xFE, 0xAA, 0xFE, 0xD4, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

pub const GLYPH_PTR_HIGH_BYTE: u8 = 0x20;
pub const GLYPH_TILE_A: u8 = 0x0A;
pub const GLYPH_TILE_DOTS: u8 = 0x25;

pub const DRIVER_RANK_ORDER_TABLE_ADDR: usize = 0x010E;
pub const DRIVER_RANK_ORDER_TABLE_SIZE: usize = 16;

pub fn rank_ordered_kart_slots(ram: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(NUM_KART_SLOTS as usize);
    for i in 0..(DRIVER_RANK_ORDER_TABLE_SIZE / 2) {
        let addr = DRIVER_RANK_ORDER_TABLE_ADDR + i * 2;
        let Some(lo) = ram.get(addr) else { break };
        let Some(hi) = ram.get(addr + 1) else { break };
        let base = (*lo as u16) | ((*hi as u16) << 8);
        if base == 0 {
            continue;
        }
        if let Some(kart_slot) = kart_slot_from_owner_addr(base) {
            out.push(kart_slot);
        }
    }
    out
}

pub fn racer_offset(kart_slot: u8) -> usize {
    RACER_STRUCT_BASE + (kart_slot as usize) * RACER_STRUCT_SIZE
}

pub fn kart_slot_from_owner_addr(addr: u16) -> Option<u8> {
    let addr = addr as usize;
    if addr < RACER_STRUCT_BASE {
        return None;
    }
    let offset = addr - RACER_STRUCT_BASE;
    if offset % RACER_STRUCT_SIZE != 0 {
        return None;
    }
    let kart_slot = offset / RACER_STRUCT_SIZE;
    if kart_slot < NUM_KART_SLOTS as usize {
        Some(kart_slot as u8)
    } else {
        None
    }
}

pub fn is_valid_item_type(raw: u8) -> bool {
    raw < NUM_ITEM_TYPES
}

pub fn glyph_tile_for_letter(c: u8) -> u8 {
    debug_assert!(c.is_ascii_uppercase());
    GLYPH_TILE_A + (c - b'A')
}

pub fn character_index(ram: &[u8], kart_slot: u8) -> Option<usize> {
    let addr = racer_offset(kart_slot) + CHARACTER_NUMBER_OFFSET;
    ram.get(addr).map(|&raw| (raw / 2) as usize)
}

pub type ServerSlot = u8;
pub type KartSlot = u8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemBoxSyncMode {
    Off,
    Synced,
    Respawn,
}

impl ItemBoxSyncMode {
    pub fn from_wire(synced: bool, respawn: bool) -> Self {
        if respawn {
            ItemBoxSyncMode::Respawn
        } else if synced {
            ItemBoxSyncMode::Synced
        } else {
            ItemBoxSyncMode::Off
        }
    }

    pub fn to_wire(self) -> (bool, bool) {
        match self {
            ItemBoxSyncMode::Off => (false, false),
            ItemBoxSyncMode::Synced => (true, false),
            ItemBoxSyncMode::Respawn => (true, true),
        }
    }

    pub fn is_synced_at_all(self) -> bool {
        !matches!(self, ItemBoxSyncMode::Off)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoinSyncMode {
    Off,
    Synced,
    Respawn,
}

impl CoinSyncMode {
    pub fn from_wire(synced: bool, respawn: bool) -> Self {
        if respawn {
            CoinSyncMode::Respawn
        } else if synced {
            CoinSyncMode::Synced
        } else {
            CoinSyncMode::Off
        }
    }

    pub fn to_wire(self) -> (bool, bool) {
        match self {
            CoinSyncMode::Off => (false, false),
            CoinSyncMode::Synced => (true, false),
            CoinSyncMode::Respawn => (true, true),
        }
    }

    pub fn is_synced_at_all(self) -> bool {
        !matches!(self, CoinSyncMode::Off)
    }
}

#[derive(Clone)]
pub struct SlotMap {
    map: std::collections::HashMap<ServerSlot, KartSlot>,
    used_kart_slots: [bool; NUM_KART_SLOTS as usize],
}

impl SlotMap {
    pub fn new() -> Self {
        let mut used_kart_slots = [false; NUM_KART_SLOTS as usize];
        used_kart_slots[LOCAL_KART_SLOT as usize] = true;
        Self { map: std::collections::HashMap::new(), used_kart_slots }
    }

    pub fn get(&self, server_slot: ServerSlot) -> Option<KartSlot> {
        self.map.get(&server_slot).copied()
    }

    pub fn assign(&mut self, server_slot: ServerSlot) -> Option<KartSlot> {
        if let Some(&kart_slot) = self.map.get(&server_slot) {
            return Some(kart_slot);
        }
        for kart_slot in 0..NUM_KART_SLOTS {
            if !self.used_kart_slots[kart_slot as usize] {
                self.used_kart_slots[kart_slot as usize] = true;
                self.map.insert(server_slot, kart_slot);
                return Some(kart_slot);
            }
        }
        eprintln!(
            "wram::SlotMap::assign: no free kart slot available for server_slot {server_slot} (map has {} entries)",
            self.map.len()
        );
        None
    }

    pub fn server_slot_for_kart(&self, kart_slot: KartSlot) -> Option<ServerSlot> {
        self.map.iter().find(|&(_, &k)| k == kart_slot).map(|(&s, _)| s)
    }

    pub fn free(&mut self, server_slot: ServerSlot) {
        if let Some(kart_slot) = self.map.remove(&server_slot) {
            self.used_kart_slots[kart_slot as usize] = false;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (ServerSlot, KartSlot)> + '_ {
        self.map.iter().map(|(&server_slot, &kart_slot)| (server_slot, kart_slot))
    }
}

impl Default for SlotMap {
    fn default() -> Self {
        Self::new()
    }
}