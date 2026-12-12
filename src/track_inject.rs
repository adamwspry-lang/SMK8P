//! Custom-track blob loader + WRAM injector (v1: tilemap only) with a dev hook.
//!
//! Blob format v2 is produced by `extract_tracks.py`:
//!   "SMKT" | version u8 | slot u8 | field_count u8
//!   field_count x { tag[16] NUL-padded | offset u32 LE | length u32 LE }
//!   payload (field offsets are relative to the start of the payload)
//!
//! What is injected today, all at race entry, confirmed against real WRAM/VRAM dumps
//! rather than guessed:
//!   * Tilemap (128x128), written to both of its destinations --
//!     - WRAM $7F:0000 (`wram::TILE_MAP_BASE`), which the game reads for collision/AI, and
//!     - VRAM word address 0 (`VRAM_MAP_BASE`/`VRAM_MAP_BYTES`), which is what gets drawn.
//!     The VRAM layout (tile index in the low byte of each 16-bit word, high byte left
//!     alone) was confirmed by dumping both at race entry and diffing: the WRAM copy
//!     matched the low byte of every one of the 16384 words in the VRAM dump, byte for
//!     byte, starting at word 0.
//!   * Lap line: the first 16-bit word of the LAP_LINE record, written to $7E:014A
//!     (`wram::LAP_LINE_Y_ADDR`). Confirmed exact match against a real dump.
//!   * Start position: the first two 16-bit words of the START_POSITION record (base grid
//!     X/Y), written to kart slot 0's racer struct at offsets 0x18/0x1C
//!     (`wram::RACER_X_POSITION_OFFSET`/`RACER_Y_POSITION_OFFSET`). This is an
//!     approximation -- the dump shows all 8 racer slots holding a per-slot zigzag offset
//!     of this same base value, and the exact per-slot formula hasn't been derived, so only
//!     the local player (slot 0, single-player dev use) gets a write, using the raw base
//!     value rather than a correctly-lane-offset one.
//!   * Theme: the raw (un-shifted) THEME_RAW byte, written to $7E:0126 (`wram::THEME_ADDR`).
//!     This address is confirmed to hold the game's own copy of this exact byte. UNLIKE
//!     the other three fields above, this is written early -- at the loading-edge arm,
//!     before the observation window opens -- on the hypothesis that the theme byte is
//!     read once, early in loading, to select which palette/graphics banks get DMA'd in.
//!     That timing is not yet confirmed the way the tilemap/VRAM timing was (no dump has
//!     yet shown palette/sprites actually changing); treat it as untested until checked.
//! The remaining fields (AI areas/targets, object positions/properties/areas, overlay
//! tiles) are parsed and validated, but their WRAM destinations are still unknown --
//! AI areas are known to live as a rasterized 64x64 zone-id grid at $7F:5000, not the
//! compact ROM record, so injecting them needs a rect-to-grid conversion, not a plain copy.
//!
//! Two bugs fixed here, both found by actually running this against a race:
//!   1. The $7E:0120 loading-screen flag also reads 0 at boot and on menu transitions,
//!      not just when a race is loading, so the window used to arm on the title screen.
//!      It now only arms on a loading-screen edge seen while leaving track-select, which
//!      is the one transition that actually precedes a race load.
//!   2. The hook used to write the tilemap into WRAM on every frame of the loading
//!      window. The game decompresses the real map into that same region and its
//!      decompressor reads back its own output for back-references, so stomping it
//!      mid-decompress can corrupt the load. The window is now observe-only (it just
//!      traces when the region changes); the only write happens once, at race entry.
//!
//! Dev hook (single-player testing only; never use it in a room, other players
//! would not receive the same data):
//!   SMK_DEV_TRACK=/path/to/tracks/NN.bin   inject this track's tilemap once, at race entry
//!   SMK_DEV_DUMP_WRAM=/path/to/wram.bin    dump all WRAM once, when a race is entered

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::wram;

const MAGIC: &[u8; 4] = b"SMKT";
const SUPPORTED_VERSION: u8 = 2;
const HEADER_LEN: usize = 7;
const FIELD_ENTRY_LEN: usize = 24;
const TAG_LEN: usize = 16;

/// Safety cap on how long the per-frame injection window stays open after the
/// loading-screen edge (frames). The window also closes when the race is entered.
const MAX_WINDOW_FRAMES: u32 = 1800;
/// Max number of tilemap-change trace lines printed per load.
const TRACE_BUDGET: u32 = 40;

#[derive(Debug)]
pub struct TrackBlob {
    pub slot: u8,
    fields: HashMap<String, Vec<u8>>,
    tilemap_hash: u64,
}

impl TrackBlob {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < HEADER_LEN {
            return Err(format!("blob too short ({} bytes)", bytes.len()));
        }
        if &bytes[0..4] != MAGIC {
            return Err("bad magic (not an SMKT track blob)".into());
        }
        let version = bytes[4];
        if version != SUPPORTED_VERSION {
            return Err(format!("unsupported blob version {version} (expected {SUPPORTED_VERSION}); re-run extract_tracks.py"));
        }
        let slot = bytes[5];
        let count = bytes[6] as usize;
        if count == 0 {
            return Err("blob has no fields".into());
        }
        let table_end = HEADER_LEN
            .checked_add(count * FIELD_ENTRY_LEN)
            .ok_or("field table size overflow")?;
        if bytes.len() < table_end {
            return Err("blob truncated inside field table".into());
        }
        let payload = &bytes[table_end..];

        let mut fields = HashMap::new();
        for i in 0..count {
            let e = HEADER_LEN + i * FIELD_ENTRY_LEN;
            let tag_raw = &bytes[e..e + TAG_LEN];
            let tag_end = tag_raw.iter().position(|&b| b == 0).unwrap_or(TAG_LEN);
            let tag = std::str::from_utf8(&tag_raw[..tag_end])
                .map_err(|_| format!("field {i}: tag is not valid UTF-8"))?
                .to_string();
            if tag.is_empty() {
                return Err(format!("field {i}: empty tag"));
            }
            let off = u32::from_le_bytes(bytes[e + 16..e + 20].try_into().unwrap()) as usize;
            let len = u32::from_le_bytes(bytes[e + 20..e + 24].try_into().unwrap()) as usize;
            let end = off.checked_add(len).ok_or_else(|| format!("field {tag}: offset+length overflow"))?;
            if end > payload.len() {
                return Err(format!("field {tag}: range {off}..{end} outside payload ({} bytes)", payload.len()));
            }
            if fields.insert(tag.clone(), payload[off..end].to_vec()).is_some() {
                return Err(format!("duplicate field {tag}"));
            }
        }

        let tilemap = fields.get("TILEMAP").ok_or("blob has no TILEMAP field")?;
        if tilemap.len() != wram::TILE_MAP_SIZE {
            return Err(format!("TILEMAP is {} bytes, expected {}", tilemap.len(), wram::TILE_MAP_SIZE));
        }
        let tilemap_hash = fnv1a(tilemap);
        Ok(Self { slot, fields, tilemap_hash })
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("cannot read {path:?}: {e}"))?;
        Self::parse(&bytes).map_err(|e| format!("{path:?}: {e}"))
    }

    pub fn field(&self, tag: &str) -> Option<&[u8]> {
        self.fields.get(tag).map(|v| v.as_slice())
    }

    pub fn tilemap(&self) -> &[u8] {
        // Length was validated in parse().
        &self.fields["TILEMAP"]
    }

    pub fn theme(&self) -> Option<u8> {
        self.field("THEME").and_then(|f| f.first().copied())
    }

    pub fn track_index(&self) -> Option<u8> {
        self.field("TRACK_INDEX").and_then(|f| f.first().copied())
    }

    /// First 16-bit (LE) word of the 6-byte LAP_LINE record: the lap-counting Y threshold.
    /// `None` if the field is missing or too short.
    pub fn lap_line_y(&self) -> Option<u16> {
        let f = self.field("LAP_LINE")?;
        Some(u16::from_le_bytes(f.get(0..2)?.try_into().ok()?))
    }

    /// First two 16-bit (LE) words of the 6-byte START_POSITION record: base grid X, Y.
    /// `None` if the field is missing or too short.
    pub fn start_position_xy(&self) -> Option<(u16, u16)> {
        let f = self.field("START_POSITION")?;
        let x = u16::from_le_bytes(f.get(0..2)?.try_into().ok()?);
        let y = u16::from_le_bytes(f.get(2..4)?.try_into().ok()?);
        Some((x, y))
    }

    /// Raw (un-shifted) theme byte, exactly as it sits in the ROM's track_themes table.
    /// Falls back to `THEME << 1` for older blobs that predate THEME_RAW -- that loses
    /// whatever the ROM's low bit meant, so prefer re-running extract_tracks.py over
    /// relying on the fallback.
    pub fn theme_raw(&self) -> Option<u8> {
        if let Some(raw) = self.field("THEME_RAW").and_then(|f| f.first().copied()) {
            return Some(raw);
        }
        self.theme().map(|t| t << 1)
    }
}

pub fn fnv1a(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

pub fn tilemap_hash(ram: &[u8]) -> Option<u64> {
    let end = wram::TILE_MAP_BASE.checked_add(wram::TILE_MAP_SIZE)?;
    ram.get(wram::TILE_MAP_BASE..end).map(fnv1a)
}

/// Bounds-checked tilemap write. Never partially writes.
pub fn inject_tilemap(ram: &mut [u8], blob: &TrackBlob) -> Result<(), String> {
    let end = wram::TILE_MAP_BASE + wram::TILE_MAP_SIZE;
    if end > ram.len() {
        return Err(format!(
            "tilemap destination {:#x}..{end:#x} falls outside WRAM (len {:#x})",
            wram::TILE_MAP_BASE,
            ram.len()
        ));
    }
    ram[wram::TILE_MAP_BASE..end].copy_from_slice(blob.tilemap());
    Ok(())
}

/// VRAM destination for the mode-7 course tilemap: a 128x128 grid, one tile index per
/// 16-bit word, word address 0. Confirmed against a real WRAM+VRAM dump pair taken at
/// race entry (see the module doc comment) -- not guessed.
pub const VRAM_MAP_BASE: usize = 0;
pub const VRAM_MAP_BYTES: usize = wram::TILE_MAP_SIZE * 2;

/// Bounds-checked VRAM tilemap write. Writes only the low byte of each word (the tile
/// index); the high byte of each word is left untouched. Never partially writes.
pub fn inject_tilemap_vram(vram: &mut [u8], blob: &TrackBlob) -> Result<(), String> {
    let end = VRAM_MAP_BASE + VRAM_MAP_BYTES;
    if end > vram.len() {
        return Err(format!(
            "VRAM tilemap destination {VRAM_MAP_BASE:#x}..{end:#x} falls outside VRAM (len {:#x})",
            vram.len()
        ));
    }
    for (i, &tile) in blob.tilemap().iter().enumerate() {
        vram[VRAM_MAP_BASE + 2 * i] = tile;
    }
    Ok(())
}

/// Bounds-checked theme write. Single raw byte, no transform. No-op (returns Ok) if
/// the blob has no theme info at all.
pub fn inject_theme(ram: &mut [u8], blob: &TrackBlob) -> Result<(), String> {
    let Some(raw) = blob.theme_raw() else { return Ok(()) };
    if wram::THEME_ADDR >= ram.len() {
        return Err(format!(
            "theme destination {:#x} falls outside WRAM (len {:#x})",
            wram::THEME_ADDR,
            ram.len()
        ));
    }
    ram[wram::THEME_ADDR] = raw;
    Ok(())
}

/// Bounds-checked lap-line write. Writes the single confirmed 16-bit field. No-op
/// (returns Ok) if the blob has no LAP_LINE field, since this is additive to the
/// tilemap inject and shouldn't block it.
pub fn inject_lap_line(ram: &mut [u8], blob: &TrackBlob) -> Result<(), String> {
    let Some(y) = blob.lap_line_y() else { return Ok(()) };
    let end = wram::LAP_LINE_Y_ADDR + 2;
    if end > ram.len() {
        return Err(format!(
            "lap-line destination {:#x}..{end:#x} falls outside WRAM (len {:#x})",
            wram::LAP_LINE_Y_ADDR,
            ram.len()
        ));
    }
    ram[wram::LAP_LINE_Y_ADDR..end].copy_from_slice(&y.to_le_bytes());
    Ok(())
}

/// Bounds-checked starting-grid-position write for one kart slot. Writes the raw
/// START_POSITION base X/Y (see `wram::RACER_X_POSITION_OFFSET` doc comment for the
/// approximation this makes). No-op (returns Ok) if the blob has no START_POSITION field.
pub fn inject_start_position(ram: &mut [u8], blob: &TrackBlob, kart_slot: u8) -> Result<(), String> {
    let Some((x, y)) = blob.start_position_xy() else { return Ok(()) };
    let base = wram::racer_offset(kart_slot);
    let x_addr = base + wram::RACER_X_POSITION_OFFSET;
    let y_addr = base + wram::RACER_Y_POSITION_OFFSET;
    let end = x_addr.max(y_addr) + 2;
    if end > ram.len() {
        return Err(format!(
            "start-position destination for kart slot {kart_slot} falls outside WRAM (len {:#x})",
            ram.len()
        ));
    }
    ram[x_addr..x_addr + 2].copy_from_slice(&x.to_le_bytes());
    ram[y_addr..y_addr + 2].copy_from_slice(&y.to_le_bytes());
    Ok(())
}

/// Temporary developer hook: injects a chosen track on every race load and/or
/// dumps WRAM, driven by environment variables. Does nothing when neither is set.
#[derive(Default)]
pub struct DevTrackHook {
    blob: Option<TrackBlob>,
    dump_path: Option<PathBuf>,
    dumped: bool,
    vram_dumped: bool,
    active: bool,
    frames: u32,
    last_hash: Option<u64>,
    trace_budget: u32,
}

impl DevTrackHook {
    pub fn from_env() -> Self {
        let mut hook = Self::default();
        if let Ok(p) = std::env::var("SMK_DEV_TRACK") {
            match TrackBlob::load(Path::new(&p)) {
                Ok(blob) => {
                    eprintln!(
                        "dev-track: loaded {p} (slot {}, track index {:?}, theme {:?}); tilemap will be injected on every race load. SINGLE-PLAYER TESTING ONLY.",
                        blob.slot,
                        blob.track_index(),
                        blob.theme()
                    );
                    hook.blob = Some(blob);
                }
                Err(e) => eprintln!("dev-track: SMK_DEV_TRACK ignored: {e}"),
            }
        }
        if let Ok(p) = std::env::var("SMK_DEV_DUMP_WRAM") {
            hook.dump_path = Some(PathBuf::from(p));
        }
        hook
    }

    /// Call once per emulated frame, right after `emu.run`, with the loading-screen edge flag.
    /// This never writes to WRAM -- it only arms and traces the window. The $7E:0120 flag
    /// also edges at boot and on menu transitions, so we additionally require that the edge
    /// was seen while the game was still at track-select (the state right before a race
    /// loads); a boot/menu edge happens from `GAMEMODE_NONE`/`GAMEMODE_TITLE` and is ignored.
    pub fn on_frame(&mut self, ram: &mut [u8], entered_loading_edge: bool) {
        let Some(blob) = &self.blob else { return };

        if entered_loading_edge {
            let gm = ram.get(wram::GAMEMODE_ADDR).copied().unwrap_or(wram::GAMEMODE_NONE);
            if gm != wram::GAMEMODE_TRACK_SELECT {
                eprintln!(
                    "dev-track: loading-screen edge seen outside track-select (gamemode {gm:#04x}) -- ignoring (boot/menu, not a race load)"
                );
                return;
            }
            self.active = true;
            self.frames = 0;
            self.last_hash = None;
            self.trace_budget = TRACE_BUDGET;
            eprintln!("dev-track: loading screen entered from track-select, observing (no tilemap writes during load)");

            // Theme is written here, not at race entry: unlike the tilemap, which the
            // game keeps rewriting throughout the load (so ours has to go last), the
            // theme byte likely only gets read ONCE, early, to pick which palette/
            // graphics banks to DMA in. Writing it this early is a hypothesis, not yet
            // confirmed the way the tilemap/VRAM timing was -- test with a dump to see
            // whether colors/sprites actually follow, not just whether $7E:0126 sticks.
            match inject_theme(ram, blob) {
                Ok(()) => {
                    if let Some(raw) = blob.theme_raw() {
                        eprintln!("dev-track: theme byte set to {raw:#04x} at loading-edge arm (before load's own DMA, unconfirmed timing)");
                    }
                }
                Err(e) => eprintln!("dev-track: theme inject failed: {e}"),
            }
        }
        if !self.active {
            return;
        }

        self.frames += 1;
        if self.frames > MAX_WINDOW_FRAMES {
            self.active = false;
            eprintln!("dev-track: observation window closed (frame cap) -- race never entered?");
            return;
        }

        let cur = tilemap_hash(ram);
        if cur != self.last_hash && self.trace_budget > 0 {
            self.trace_budget -= 1;
            let who = if cur == Some(blob.tilemap_hash) { "our injected map" } else { "GAME wrote/changed it" };
            eprintln!("dev-track: window frame {}: WRAM tilemap hash {:016x?} ({who})", self.frames, cur);
        }
        self.last_hash = cur;
    }

    /// Call when the game enters the race (gamemode edge), before any other race-entry work.
    /// This is the only place the tilemap is actually written -- once, after the game's own
    /// decompression into this same region has finished.
    pub fn on_race_entered(&mut self, ram: &mut [u8]) {
        if let Some(path) = &self.dump_path {
            if !self.dumped {
                match fs::write(path, &*ram) {
                    Ok(()) => eprintln!("dev-track: dumped {} bytes of WRAM to {path:?}", ram.len()),
                    Err(e) => eprintln!("dev-track: WRAM dump to {path:?} failed: {e}"),
                }
                self.dumped = true;
            }
        }

        if let Some(blob) = &self.blob {
            self.active = false;
            let before = tilemap_hash(ram);
            match inject_tilemap(ram, blob) {
                Ok(()) => eprintln!(
                    "dev-track: race entered; final inject done (WRAM tilemap was {} before it)",
                    if before == Some(blob.tilemap_hash) { "already ours" } else { "NOT ours (game re-wrote it after the window)" }
                ),
                Err(e) => eprintln!("dev-track: final inject failed: {e}"),
            }

            match inject_lap_line(ram, blob) {
                Ok(()) => {
                    if let Some(y) = blob.lap_line_y() {
                        eprintln!("dev-track: lap-line Y set to {y} ({:#06x}:014A)", 0x7Eu32);
                    }
                }
                Err(e) => eprintln!("dev-track: lap-line inject failed: {e}"),
            }

            match inject_start_position(ram, blob, wram::LOCAL_KART_SLOT) {
                Ok(()) => {
                    if let Some((x, y)) = blob.start_position_xy() {
                        eprintln!(
                            "dev-track: kart slot {} start position set to X={x} Y={y} (approximate -- base grid value, not the per-slot zigzag offset)",
                            wram::LOCAL_KART_SLOT
                        );
                    }
                }
                Err(e) => eprintln!("dev-track: start-position inject failed: {e}"),
            }
        }
    }

    /// Call once, right after `on_race_entered` and before `write_vram`, with read-only
    /// VRAM. Only takes effect if SMK_DEV_DUMP_WRAM is set (same env var, a sibling
    /// `<path>.vram` file is written). Captures the game's own (pre-injection) VRAM, the
    /// same way `on_race_entered` captures WRAM before writing -- kept around so the
    /// layout can be re-checked against a different ROM/track later if needed.
    pub fn dump_vram_if_needed(&mut self, vram: &[u8]) {
        let Some(path) = &self.dump_path else { return };
        if self.vram_dumped {
            return;
        }
        let vram_path = {
            let mut p = path.clone().into_os_string();
            p.push(".vram");
            PathBuf::from(p)
        };
        match fs::write(&vram_path, vram) {
            Ok(()) => eprintln!("dev-track: dumped {} bytes of VRAM to {vram_path:?}", vram.len()),
            Err(e) => eprintln!("dev-track: VRAM dump to {vram_path:?} failed: {e}"),
        }
        self.vram_dumped = true;
    }

    /// Call once per race entry, right after `on_race_entered`/`dump_vram_if_needed`, with
    /// mutable VRAM. Writes the tilemap into VRAM so the picture matches the WRAM/collision
    /// data that `on_race_entered` already wrote. No-op if no track is loaded.
    pub fn write_vram(&mut self, vram: &mut [u8]) {
        let Some(blob) = &self.blob else { return };
        match inject_tilemap_vram(vram, blob) {
            Ok(()) => eprintln!("dev-track: VRAM tilemap updated -- the picture should now match the injected track."),
            Err(e) => eprintln!("dev-track: VRAM inject failed: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(fields: &[(&str, Vec<u8>)], version: u8) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&[version, 3, fields.len() as u8]);
        let mut payload = Vec::new();
        for (tag, data) in fields {
            let mut t = [0u8; TAG_LEN];
            t[..tag.len()].copy_from_slice(tag.as_bytes());
            out.extend_from_slice(&t);
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            payload.extend_from_slice(data);
        }
        out.extend_from_slice(&payload);
        out
    }

    fn good() -> Vec<u8> {
        let tm: Vec<u8> = (0..wram::TILE_MAP_SIZE).map(|i| (i * 7 % 251) as u8).collect();
        build(&[("TRACK_INDEX", vec![7]), ("THEME", vec![1]), ("TILEMAP", tm), ("LAP_LINE", vec![1, 2, 3, 4, 5, 6])], 2)
    }

    #[test]
    fn parses_good_blob() {
        let b = TrackBlob::parse(&good()).unwrap();
        assert_eq!(b.slot, 3);
        assert_eq!(b.track_index(), Some(7));
        assert_eq!(b.theme(), Some(1));
        assert_eq!(b.field("LAP_LINE"), Some(&[1u8, 2, 3, 4, 5, 6][..]));
        assert_eq!(b.tilemap().len(), wram::TILE_MAP_SIZE);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(TrackBlob::parse(&[]).is_err());
        let mut g = good();
        g[0] = b'X';
        assert!(TrackBlob::parse(&g).is_err());
        let g = good();
        assert!(TrackBlob::parse(&g[..g.len() - 1]).is_err(), "truncated payload");
        assert!(TrackBlob::parse(&g[..20]).is_err(), "truncated table");
        let mut g = good();
        g[4] = 1;
        assert!(TrackBlob::parse(&g).unwrap_err().contains("version"));
        assert!(TrackBlob::parse(&build(&[("THEME", vec![1])], 2)).unwrap_err().contains("TILEMAP"));
        assert!(TrackBlob::parse(&build(&[("TILEMAP", vec![0; 100])], 2)).unwrap_err().contains("expected"));
        let dup = build(&[("THEME", vec![1]), ("THEME", vec![2]), ("TILEMAP", vec![0; wram::TILE_MAP_SIZE])], 2);
        assert!(TrackBlob::parse(&dup).unwrap_err().contains("duplicate"));
        // field range pointing past the payload
        let mut g = good();
        let first_len = HEADER_LEN + 20;
        g[first_len..first_len + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(TrackBlob::parse(&g).is_err());
    }

    #[test]
    fn inject_writes_only_the_tilemap_region() {
        let b = TrackBlob::parse(&good()).unwrap();
        let mut ram = vec![0xEEu8; 0x20000];
        inject_tilemap(&mut ram, &b).unwrap();
        assert!(ram[..wram::TILE_MAP_BASE].iter().all(|&x| x == 0xEE));
        assert_eq!(&ram[wram::TILE_MAP_BASE..wram::TILE_MAP_BASE + wram::TILE_MAP_SIZE], b.tilemap());
        assert!(ram[wram::TILE_MAP_BASE + wram::TILE_MAP_SIZE..].iter().all(|&x| x == 0xEE));
        assert_eq!(tilemap_hash(&ram), Some(fnv1a(b.tilemap())));
    }

    #[test]
    fn inject_vram_writes_low_byte_of_each_word_only() {
        let b = TrackBlob::parse(&good()).unwrap();
        let mut vram = vec![0xAAu8; 0x10000]; // 0xAA in every byte, including high bytes
        inject_tilemap_vram(&mut vram, &b).unwrap();
        for (i, &tile) in b.tilemap().iter().enumerate() {
            assert_eq!(vram[2 * i], tile, "low byte (tile index) at word {i}");
            assert_eq!(vram[2 * i + 1], 0xAA, "high byte at word {i} must be untouched");
        }
        assert!(vram[VRAM_MAP_BYTES..].iter().all(|&x| x == 0xAA), "nothing past the map should be touched");
    }

    #[test]
    fn inject_vram_refuses_small_vram_without_writing() {
        let b = TrackBlob::parse(&good()).unwrap();
        let mut vram = vec![0xAAu8; VRAM_MAP_BYTES - 1];
        assert!(inject_tilemap_vram(&mut vram, &b).is_err());
        assert!(vram.iter().all(|&x| x == 0xAA));
    }

    #[test]
    fn inject_refuses_small_ram_without_writing() {
        let b = TrackBlob::parse(&good()).unwrap();
        let mut ram = vec![0xEEu8; wram::TILE_MAP_BASE + wram::TILE_MAP_SIZE - 1];
        assert!(inject_tilemap(&mut ram, &b).is_err());
        assert!(ram.iter().all(|&x| x == 0xEE));
        assert_eq!(tilemap_hash(&ram), None);
    }

    #[test]
    fn hook_ignores_loading_edge_outside_track_select() {
        // Bug 1: boot/menu also edge the $7E:0120 flag. Those must not arm the window
        // or write anything -- only an edge seen while at track-select should.
        let b = TrackBlob::parse(&good()).unwrap();
        let ours = b.tilemap_hash;
        let mut hook = DevTrackHook { blob: Some(b), ..Default::default() };
        let mut ram = vec![0u8; 0x20000];

        ram[wram::GAMEMODE_ADDR] = wram::GAMEMODE_NONE; // boot
        hook.on_frame(&mut ram, true);
        assert!(!hook.active, "boot edge must not arm the window");
        assert_ne!(tilemap_hash(&ram), Some(ours));

        ram[wram::GAMEMODE_ADDR] = wram::GAMEMODE_TITLE; // menu
        hook.on_frame(&mut ram, true);
        assert!(!hook.active, "menu edge must not arm the window");
        assert_ne!(tilemap_hash(&ram), Some(ours));

        ram[wram::GAMEMODE_ADDR] = wram::GAMEMODE_TRACK_SELECT; // the real race-load edge
        hook.on_frame(&mut ram, true);
        assert!(hook.active, "edge from track-select must arm the window");
    }

    #[test]
    fn hook_window_behaviour() {
        let b = TrackBlob::parse(&good()).unwrap();
        let ours = b.tilemap_hash;
        let mut hook = DevTrackHook { blob: Some(b), ..Default::default() };
        let mut ram = vec![0u8; 0x20000];
        ram[wram::GAMEMODE_ADDR] = wram::GAMEMODE_TRACK_SELECT;

        hook.on_frame(&mut ram, false); // before loading edge: nothing
        assert_ne!(tilemap_hash(&ram), Some(ours));

        hook.on_frame(&mut ram, true); // edge: window opens, but observe-only (no write)
        assert_ne!(tilemap_hash(&ram), Some(ours));

        // Bug 2: the hook must NOT write every frame while the game is still
        // decompressing into this same region -- it could only ever corrupt that,
        // never "help". Simulate several in-progress frames of the game's own writes.
        ram[wram::TILE_MAP_BASE] ^= 0xFF;
        hook.on_frame(&mut ram, false);
        assert_ne!(tilemap_hash(&ram), Some(ours), "hook must not write during the loading window");
        ram[wram::TILE_MAP_BASE] ^= 0xFF;
        hook.on_frame(&mut ram, false);
        assert_ne!(tilemap_hash(&ram), Some(ours), "hook must not write during the loading window");

        // Only race entry performs the single, final write.
        hook.on_race_entered(&mut ram);
        assert_eq!(tilemap_hash(&ram), Some(ours));

        ram[wram::TILE_MAP_BASE] ^= 0xFF; // in-race change (coin taken) must survive
        hook.on_frame(&mut ram, false);
        assert_ne!(tilemap_hash(&ram), Some(ours));
    }

    #[test]
    fn hook_without_config_is_inert() {
        let mut hook = DevTrackHook::default();
        let mut ram = vec![1u8; 0x20000];
        ram[wram::GAMEMODE_ADDR] = wram::GAMEMODE_TRACK_SELECT;
        hook.on_frame(&mut ram, true);
        hook.on_race_entered(&mut ram);
        assert!(ram.iter().all(|&x| x == 1));
    }

    #[test]
    fn parses_python_extractor_blob_if_provided() {
        if let Ok(p) = std::env::var("SMK_TEST_BLOB") {
            let b = TrackBlob::load(Path::new(&p)).expect("python blob must parse");
            assert_eq!(b.tilemap().len(), wram::TILE_MAP_SIZE);
            for tag in ["TRACK_INDEX", "THEME", "AI_AREAS", "AI_TARGETS", "OBJECT_POSITIONS", "OBJECT_PROPS",
                        "OBJECT_AREAS", "START_POSITION", "LAP_LINE", "OVERLAY_TILES", "NAME_INDEXES"] {
                assert!(b.field(tag).is_some(), "missing {tag}");
            }
            assert_eq!(b.field("OBJECT_PROPS").unwrap().len(), 8);
            assert_eq!(b.field("OBJECT_POSITIONS").unwrap().len(), 44);
        }
    }

    fn blob_with(lap_line: Option<[u8; 6]>, start_position: Option<[u8; 6]>) -> TrackBlob {
        blob_with_theme(lap_line, start_position, None)
    }

    fn blob_with_theme(
        lap_line: Option<[u8; 6]>,
        start_position: Option<[u8; 6]>,
        theme_raw: Option<u8>,
    ) -> TrackBlob {
        let mut fields: Vec<(&str, Vec<u8>)> = vec![("TILEMAP", vec![0u8; wram::TILE_MAP_SIZE])];
        if let Some(l) = lap_line {
            fields.push(("LAP_LINE", l.to_vec()));
        }
        if let Some(s) = start_position {
            fields.push(("START_POSITION", s.to_vec()));
        }
        if let Some(t) = theme_raw {
            fields.push(("THEME_RAW", vec![t]));
        }
        TrackBlob::parse(&build(&fields, SUPPORTED_VERSION)).unwrap()
    }

    #[test]
    fn inject_lap_line_writes_first_word_only() {
        let blob = blob_with(Some([0x30, 0x02, 0xAA, 0xBB, 0xCC, 0xDD]), None);
        assert_eq!(blob.lap_line_y(), Some(0x0230));
        let mut ram = vec![0xEEu8; wram::TILE_MAP_BASE + wram::TILE_MAP_SIZE];
        inject_lap_line(&mut ram, &blob).unwrap();
        assert_eq!(&ram[wram::LAP_LINE_Y_ADDR..wram::LAP_LINE_Y_ADDR + 2], &[0x30, 0x02]);
        // Nothing outside the two written bytes changed.
        assert_eq!(ram[wram::LAP_LINE_Y_ADDR - 1], 0xEE);
        assert_eq!(ram[wram::LAP_LINE_Y_ADDR + 2], 0xEE);
    }

    #[test]
    fn inject_lap_line_noop_when_field_missing() {
        let blob = blob_with(None, None);
        let mut ram = vec![0xEEu8; wram::TILE_MAP_BASE + wram::TILE_MAP_SIZE];
        inject_lap_line(&mut ram, &blob).unwrap();
        assert!(ram.iter().all(|&b| b == 0xEE));
    }

    #[test]
    fn inject_start_position_writes_kart_slot_0_only() {
        let blob = blob_with(None, Some([0x98, 0x03, 0x4C, 0x02, 0x20, 0x00]));
        assert_eq!(blob.start_position_xy(), Some((0x0398, 0x024C)));
        let mut ram = vec![0xEEu8; wram::TILE_MAP_BASE + wram::TILE_MAP_SIZE];
        inject_start_position(&mut ram, &blob, wram::LOCAL_KART_SLOT).unwrap();
        let base = wram::racer_offset(wram::LOCAL_KART_SLOT);
        assert_eq!(
            &ram[base + wram::RACER_X_POSITION_OFFSET..base + wram::RACER_X_POSITION_OFFSET + 2],
            &[0x98, 0x03]
        );
        assert_eq!(
            &ram[base + wram::RACER_Y_POSITION_OFFSET..base + wram::RACER_Y_POSITION_OFFSET + 2],
            &[0x4C, 0x02]
        );
        // Kart slot 1's struct must be untouched.
        let base1 = wram::racer_offset(1);
        assert!(ram[base1..base1 + wram::RACER_STRUCT_SIZE].iter().all(|&b| b == 0xEE));
    }

    #[test]
    fn inject_theme_writes_raw_byte() {
        let blob = blob_with_theme(None, None, Some(0x02));
        assert_eq!(blob.theme_raw(), Some(0x02));
        let mut ram = vec![0xEEu8; wram::TILE_MAP_BASE + wram::TILE_MAP_SIZE];
        inject_theme(&mut ram, &blob).unwrap();
        assert_eq!(ram[wram::THEME_ADDR], 0x02);
        assert_eq!(ram[wram::THEME_ADDR - 1], 0xEE);
        assert_eq!(ram[wram::THEME_ADDR + 1], 0xEE);
    }

    #[test]
    fn theme_raw_falls_back_to_shifted_theme_for_old_blobs() {
        // No THEME_RAW field -- only the decoded THEME byte (old-format blob).
        let b = build(&[("TILEMAP", vec![0u8; wram::TILE_MAP_SIZE]), ("THEME", vec![1])], SUPPORTED_VERSION);
        let blob = TrackBlob::parse(&b).unwrap();
        assert_eq!(blob.theme_raw(), Some(1 << 1));
    }

    #[test]
    fn on_frame_writes_theme_at_loading_edge_before_window_writes_tilemap() {
        let blob = blob_with_theme(None, None, Some(0x02));
        let mut hook = DevTrackHook { blob: Some(blob), ..Default::default() };
        let mut ram = vec![0xEEu8; wram::TILE_MAP_BASE + wram::TILE_MAP_SIZE];
        ram[wram::GAMEMODE_ADDR] = wram::GAMEMODE_TRACK_SELECT;
        hook.on_frame(&mut ram, true);
        assert_eq!(ram[wram::THEME_ADDR], 0x02, "theme must be written as soon as the window arms");
        // Tilemap must NOT have been written yet -- that only happens at race entry.
        assert_ne!(tilemap_hash(&ram), Some(hook.blob.as_ref().unwrap().tilemap_hash));
    }

    #[test]
    fn on_race_entered_also_writes_lap_line_and_start_position() {
        let blob = blob_with(
            Some([0x30, 0x02, 0xAA, 0xBB, 0xCC, 0xDD]),
            Some([0x98, 0x03, 0x4C, 0x02, 0x20, 0x00]),
        );
        let mut hook = DevTrackHook { blob: Some(blob), ..Default::default() };
        let mut ram = vec![0xEEu8; wram::TILE_MAP_BASE + wram::TILE_MAP_SIZE];
        hook.on_race_entered(&mut ram);
        assert_eq!(&ram[wram::LAP_LINE_Y_ADDR..wram::LAP_LINE_Y_ADDR + 2], &[0x30, 0x02]);
        let base = wram::racer_offset(wram::LOCAL_KART_SLOT);
        assert_eq!(
            &ram[base + wram::RACER_X_POSITION_OFFSET..base + wram::RACER_X_POSITION_OFFSET + 2],
            &[0x98, 0x03]
        );
    }
}