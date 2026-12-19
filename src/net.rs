use serde::{Deserialize, Serialize};
use socket2::{Domain, Socket, TcpKeepalive, Type};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

const KEEPALIVE_IDLE: Duration = Duration::from_secs(30);
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(15);
const KEEPALIVE_RETRIES: u32 = 4;

#[derive(Debug, Serialize)]
struct OutMessage {
    #[serde(rename = "type")]
    msg_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    public: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    slot: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_track: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cc: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    item_type: Option<u8>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    alt_direction: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    evicted_owner_slot: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    owner_slot: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tile_index: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tile_byte0: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tile_byte1: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sync_item_boxes: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    item_box_respawn: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sync_coins: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    coin_respawn: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sync_rng: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    broadcast_items: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    race_timeout_secs: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    game_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    track_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    option: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nonce: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    held_item: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    progress: Option<u32>,
}

impl OutMessage {
    fn bare(msg_type: &'static str) -> Self {
        Self {
            msg_type,
            code: None,
            name: None,
            public: None,
            slot: None,
            start_track: None,
            cc: None,
            item_type: None,
            alt_direction: false,
            evicted_owner_slot: None,
            owner_slot: None,
            tile_index: None,
            tile_byte0: None,
            tile_byte1: None,
            sync_item_boxes: None,
            item_box_respawn: None,
            sync_coins: None,
            coin_respawn: None,
            sync_rng: None,
            broadcast_items: None,
            race_timeout_secs: None,
            game_mode: None,
            track_mode: None,
            option: None,
            nonce: None,
            held_item: None,
            progress: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Request {
    CreateRoom { name: String, public: bool, game_mode: String },
    JoinRoom { name: String, code: String },
    ListRooms,
    StartRoom { start_track: i32, cc: i32 },
    Ready,
    Kick { slot: i32 },
    LeaveRoom,
    Finished,
    ThrowItem { item_type: u8, alt_direction: bool, evicted_owner_slot: Option<i32> },
    ItemUsed { owner_slot: i32 },
    ItemDespawning { owner_slot: i32 },
    ItemHeld { icon: Option<u8> },
    Checkpoint { progress: u32 },
    CollectibleTaken { tile_index: u16, tile_byte0: u8, tile_byte1: Option<u8> },
    EnteredLap2,
    LightningUsed,
    Ping { nonce: u32 },
    Vote { option: u8 },
    SetRoomOptions {
        sync_item_boxes: Option<bool>,
        item_box_respawn: Option<bool>,
        sync_coins: Option<bool>,
        coin_respawn: Option<bool>,
        sync_rng: Option<bool>,
        broadcast_items: Option<bool>,
        race_timeout_secs: Option<u32>,
        cc: Option<i32>,
        game_mode: Option<String>,
        track_mode: Option<String>,
    },
}

impl From<Request> for OutMessage {
    fn from(req: Request) -> Self {
        match req {
            Request::CreateRoom { name, public, game_mode } => OutMessage {
                name: Some(name),
                public: Some(public),
                game_mode: Some(game_mode),
                ..OutMessage::bare("create_room")
            },
            Request::JoinRoom { name, code } => OutMessage {
                name: Some(name),
                code: Some(code),
                ..OutMessage::bare("join_room")
            },
            Request::ListRooms => OutMessage::bare("list_rooms"),
            Request::StartRoom { start_track, cc } => OutMessage {
                start_track: Some(start_track),
                cc: Some(cc),
                ..OutMessage::bare("start_room")
            },
            Request::Ready => OutMessage::bare("ready"),
            Request::Kick { slot } => OutMessage {
                slot: Some(slot),
                ..OutMessage::bare("kick")
            },
            Request::LeaveRoom => OutMessage::bare("leave_room"),
            Request::Finished => OutMessage::bare("finished"),
            Request::ThrowItem { item_type, alt_direction, evicted_owner_slot } => OutMessage {
                item_type: Some(item_type),
                alt_direction,
                evicted_owner_slot,
                ..OutMessage::bare("throw_item")
            },
            Request::ItemUsed { owner_slot } => {
                OutMessage { owner_slot: Some(owner_slot), ..OutMessage::bare("item_used") }
            }
            Request::ItemDespawning { owner_slot } => {
                OutMessage { owner_slot: Some(owner_slot), ..OutMessage::bare("item_despawning") }
            }
            Request::ItemHeld { icon } => OutMessage { held_item: icon, ..OutMessage::bare("item_held") },
            Request::CollectibleTaken { tile_index, tile_byte0, tile_byte1 } => OutMessage {
                tile_index: Some(tile_index),
                tile_byte0: Some(tile_byte0),
                tile_byte1,
                ..OutMessage::bare("collectible_taken")
            },
            Request::Checkpoint { progress } => OutMessage { progress: Some(progress), ..OutMessage::bare("checkpoint") },
            Request::EnteredLap2 => OutMessage::bare("entered_lap2"),
            Request::LightningUsed => OutMessage::bare("lightning_used"),
            Request::Ping { nonce } => OutMessage { nonce: Some(nonce), ..OutMessage::bare("ping") },
            Request::Vote { option } => OutMessage { option: Some(option), ..OutMessage::bare("vote") },
            Request::SetRoomOptions {
                sync_item_boxes,
                item_box_respawn,
                sync_coins,
                coin_respawn,
                sync_rng,
                broadcast_items,
                race_timeout_secs,
                cc,
                game_mode,
                track_mode,
            } => OutMessage {
                sync_item_boxes,
                item_box_respawn,
                sync_coins,
                coin_respawn,
                sync_rng,
                broadcast_items,
                race_timeout_secs,
                cc,
                game_mode,
                track_mode,
                ..OutMessage::bare("set_room_options")
            },
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct RoomCreated {
    code: String,
    start_pos: i32,
    #[serde(default)]
    udp_token: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Joined {
    code: String,
    #[serde(default)]
    start_pos: i32,
    #[serde(default)]
    udp_token: String,
}

#[derive(Debug, Clone, Deserialize)]
struct FoldedIn {
    start_pos: i32,
    #[serde(default)]
    next_track: i32,
    #[serde(default = "default_cc")]
    next_cc: i32,
}

#[derive(Debug, Clone, Deserialize)]
struct RoomSummary {
    code: String,
    player_count: i32,
}

#[derive(Debug, Clone, Deserialize)]
struct RoomList {
    #[serde(default)]
    rooms: Option<Vec<RoomSummary>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoomMember {
    pub name: String,
    pub slot: i32,
    pub start_pos: i32,
    #[serde(default)]
    pub ready: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct RoomState {
    code: String,
    status: String,
    active: Vec<RoomMember>,
    pending: Vec<RoomMember>,
    is_host: Option<bool>,
    all_active_ready: bool,
    #[serde(default)]
    next_track: i32,
    #[serde(default = "default_cc")]
    next_cc: i32,
    #[serde(default)]
    next_rng_seed: i32,
    #[serde(default = "default_true")]
    sync_item_boxes: bool,
    #[serde(default)]
    item_box_respawn: bool,
    #[serde(default = "default_true")]
    sync_coins: bool,
    #[serde(default)]
    coin_respawn: bool,
    #[serde(default = "default_true")]
    sync_rng: bool,
    #[serde(default = "default_true")]
    broadcast_items: bool,
    #[serde(default = "default_race_timeout_secs")]
    race_timeout_secs: u32,
    #[serde(default = "default_game_mode")]
    game_mode: String,
    #[serde(default = "default_track_mode")]
    track_mode: String,
}

fn default_true() -> bool {
    true
}

fn default_game_mode() -> String {
    "gp".to_string()
}

fn default_track_mode() -> String {
    "ordered".to_string()
}

fn default_cc() -> i32 {
    4
}

fn default_race_timeout_secs() -> u32 {
    220
}

#[derive(Debug, Clone, Deserialize)]
struct RaceStart {
    rng_seed: i32,
    slot: i32,
    start_pos: Option<i32>,
    #[serde(default)]
    track: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
struct VoteStartMsg {
    options: Vec<i32>,
    #[serde(default)]
    duration_ms: u32,
}

#[derive(Debug, Clone, Deserialize)]
struct VoteUpdateMsg {
    counts: Vec<i32>,
}

#[derive(Debug, Clone, Deserialize)]
struct VoteResultMsg {
    winner_index: i32,
    track: i32,
    #[serde(default)]
    counts: Vec<i32>,
}

#[derive(Debug, Clone, Deserialize)]
struct ItemSpawnMsg {
    thrower_slot: i32,
    item_type: u8,
    #[serde(default)]
    alt_direction: bool,
    #[serde(default)]
    evicted_owner_slot: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
struct ItemUsedMsg {
    owner_slot: i32,
}

#[derive(Debug, Clone, Deserialize)]
struct LightningUsedMsg {
    thrower_slot: i32,
}

#[derive(Debug, Clone, Deserialize)]
struct ItemHeldMsg {
    owner_slot: i32,
    #[serde(default)]
    held_item: Option<u8>,
}

#[derive(Debug, Clone, Deserialize)]
struct CheckpointGapMsg {
    slot: i32,
    #[serde(default)]
    gap_ms: i64,
}

#[derive(Debug, Clone, Deserialize)]
struct CollectibleTakenMsg {
    tile_index: u16,
    tile_byte0: u8,
    #[serde(default)]
    tile_byte1: Option<u8>,
}

#[derive(Debug, Clone, Deserialize)]
struct CollectibleRespawnedMsg {
    tile_index: u16,
    #[serde(default)]
    is_item_box: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct RoomClosed {
    reason: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ErrorMsg {
    reason: String,
    message: String,
}

#[derive(Debug, Clone)]
pub enum ServerEvent {
    RoomCreated { code: String, start_pos: i32, udp_token: String },
    Joined { code: String, start_pos: i32, udp_token: String },
    FoldedIn { start_pos: i32, next_track: i32, next_cc: i32 },
    RoomList { rooms: Vec<(String, i32)> },
    RoomState {
        code: String,
        status: String,
        active: Vec<RoomMember>,
        pending: Vec<RoomMember>,
        is_host: Option<bool>,
        all_active_ready: bool,
        next_track: i32,
        next_cc: i32,
        next_rng_seed: i32,
        sync_item_boxes: bool,
        item_box_respawn: bool,
        sync_coins: bool,
        coin_respawn: bool,
        sync_rng: bool,
        broadcast_items: bool,
        race_timeout_secs: u32,
        game_mode: String,
        track_mode: String,
    },
    RaceStart { rng_seed: i32, slot: i32, start_pos: Option<i32>, track: Option<i32> },
    VoteStart { options: Vec<i32>, duration_ms: u32 },
    VoteUpdate { counts: Vec<i32> },
    VoteResult { winner_index: i32, track: i32, counts: Vec<i32> },
    RoomClosed { reason: String },
    Kicked,
    Left,
    Error { reason: String, message: String },
    ItemSpawn { thrower_slot: i32, item_type: u8, alt_direction: bool, evicted_owner_slot: Option<i32> },
    ItemUsed { owner_slot: i32 },
    ItemDespawning { owner_slot: i32 },
    ItemHeld { owner_slot: i32, icon: Option<u8> },
    CheckpointGap { slot: i32, gap_ms: i64 },
    CollectibleTaken { tile_index: u16, tile_byte0: u8, tile_byte1: Option<u8> },
    CollectibleRespawned { tile_index: u16, is_item_box: bool },
    Lap2Entered,
    AllFinished,
    LightningUsed { thrower_slot: i32 },
    Pong { nonce: u32 },
    Disconnected,
}

#[derive(Debug, Clone, Deserialize)]
struct PongMsg {
    #[serde(default)]
    nonce: u32,
}

#[derive(Debug, Deserialize)]
struct TypeOnly {
    #[serde(rename = "type")]
    msg_type: String,
}

macro_rules! parse_or_log {
    ($ty:ty, $type_name:literal, $line:expr) => {
        match serde_json::from_str::<$ty>($line) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!(
                    "net: failed to parse {} message: {e} (line: {})",
                    $type_name, $line
                );
                None
            }
        }
    };
}

fn parse_event(line: &str) -> Option<ServerEvent> {
    let TypeOnly { msg_type } = match serde_json::from_str(line) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("net: couldn't even read a \"type\" field from server line: {e} (line: {line})");
            return None;
        }
    };
    match msg_type.as_str() {
        "room_created" => {
            let m: RoomCreated = parse_or_log!(RoomCreated, "room_created", line)?;
            Some(ServerEvent::RoomCreated { code: m.code, start_pos: m.start_pos, udp_token: m.udp_token })
        }
        "joined" => {
            let m: Joined = parse_or_log!(Joined, "joined", line)?;
            Some(ServerEvent::Joined { code: m.code, start_pos: m.start_pos, udp_token: m.udp_token })
        }
        "folded_in" => {
            let m: FoldedIn = parse_or_log!(FoldedIn, "folded_in", line)?;
            Some(ServerEvent::FoldedIn {
                start_pos: m.start_pos,
                next_track: m.next_track,
                next_cc: m.next_cc,
            })
        }
        "room_list" => {
            let m: RoomList = parse_or_log!(RoomList, "room_list", line)?;
            Some(ServerEvent::RoomList {
                rooms: m.rooms.unwrap_or_default().into_iter().map(|r| (r.code, r.player_count)).collect(),
            })
        }
        "room_state" => {
            let m: RoomState = parse_or_log!(RoomState, "room_state", line)?;
            Some(ServerEvent::RoomState {
                code: m.code,
                status: m.status,
                active: m.active,
                pending: m.pending,
                is_host: m.is_host,
                all_active_ready: m.all_active_ready,
                next_track: m.next_track,
                next_cc: m.next_cc,
                next_rng_seed: m.next_rng_seed,
                sync_item_boxes: m.sync_item_boxes,
                item_box_respawn: m.item_box_respawn,
                sync_coins: m.sync_coins,
                coin_respawn: m.coin_respawn,
                sync_rng: m.sync_rng,
                broadcast_items: m.broadcast_items,
                race_timeout_secs: m.race_timeout_secs,
                game_mode: m.game_mode,
                track_mode: m.track_mode,
            })
        }
        "race_start" => {
            let m: RaceStart = parse_or_log!(RaceStart, "race_start", line)?;
            Some(ServerEvent::RaceStart { rng_seed: m.rng_seed, slot: m.slot, start_pos: m.start_pos, track: m.track })
        }
        "vote_start" => {
            let m: VoteStartMsg = parse_or_log!(VoteStartMsg, "vote_start", line)?;
            Some(ServerEvent::VoteStart { options: m.options, duration_ms: m.duration_ms })
        }
        "vote_update" => {
            let m: VoteUpdateMsg = parse_or_log!(VoteUpdateMsg, "vote_update", line)?;
            Some(ServerEvent::VoteUpdate { counts: m.counts })
        }
        "vote_result" => {
            let m: VoteResultMsg = parse_or_log!(VoteResultMsg, "vote_result", line)?;
            Some(ServerEvent::VoteResult { winner_index: m.winner_index, track: m.track, counts: m.counts })
        }
        "room_closed" => {
            let m: RoomClosed = parse_or_log!(RoomClosed, "room_closed", line)?;
            Some(ServerEvent::RoomClosed { reason: m.reason })
        }
        "item_spawn" => {
            let m: ItemSpawnMsg = parse_or_log!(ItemSpawnMsg, "item_spawn", line)?;
            Some(ServerEvent::ItemSpawn {
                thrower_slot: m.thrower_slot,
                item_type: m.item_type,
                alt_direction: m.alt_direction,
                evicted_owner_slot: m.evicted_owner_slot,
            })
        }
        "item_used" => {
            let m: ItemUsedMsg = parse_or_log!(ItemUsedMsg, "item_used", line)?;
            Some(ServerEvent::ItemUsed { owner_slot: m.owner_slot })
        }
        "item_despawning" => {
            let m: ItemUsedMsg = parse_or_log!(ItemUsedMsg, "item_despawning", line)?;
            Some(ServerEvent::ItemDespawning { owner_slot: m.owner_slot })
        }
        "item_held" => {
            let m: ItemHeldMsg = parse_or_log!(ItemHeldMsg, "item_held", line)?;
            Some(ServerEvent::ItemHeld { owner_slot: m.owner_slot, icon: m.held_item })
        }
        "checkpoint_gap" => {
            let m: CheckpointGapMsg = parse_or_log!(CheckpointGapMsg, "checkpoint_gap", line)?;
            Some(ServerEvent::CheckpointGap { slot: m.slot, gap_ms: m.gap_ms })
        }
        "collectible_taken" => {
            let m: CollectibleTakenMsg = parse_or_log!(CollectibleTakenMsg, "collectible_taken", line)?;
            Some(ServerEvent::CollectibleTaken {
                tile_index: m.tile_index,
                tile_byte0: m.tile_byte0,
                tile_byte1: m.tile_byte1,
            })
        }
        "collectible_respawned" => {
            let m: CollectibleRespawnedMsg = parse_or_log!(CollectibleRespawnedMsg, "collectible_respawned", line)?;
            Some(ServerEvent::CollectibleRespawned { tile_index: m.tile_index, is_item_box: m.is_item_box })
        }
        "kicked" => Some(ServerEvent::Kicked),
        "left" => Some(ServerEvent::Left),
        "lap2_entered" => Some(ServerEvent::Lap2Entered),
        "all_finished" => Some(ServerEvent::AllFinished),
        "lightning_used" => {
            let m: LightningUsedMsg = parse_or_log!(LightningUsedMsg, "lightning_used", line)?;
            Some(ServerEvent::LightningUsed { thrower_slot: m.thrower_slot })
        }
        "error" => {
            let m: ErrorMsg = parse_or_log!(ErrorMsg, "error", line)?;
            Some(ServerEvent::Error { reason: m.reason, message: m.message })
        }
        "pong" => {
            let m: PongMsg = parse_or_log!(PongMsg, "pong", line)?;
            Some(ServerEvent::Pong { nonce: m.nonce })
        }
        other => {
            eprintln!("net: unrecognized message type from server: {other:?} (line: {line})");
            None
        }
    }
}

pub struct LobbyClient {
    stream: TcpStream,
    events: Receiver<ServerEvent>,
}

impl LobbyClient {
    pub fn connect(addr: &str) -> std::io::Result<Self> {
        let sock_addr: SocketAddr = addr
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "no addresses resolved"))?;

        let socket = Socket::new(Domain::for_address(sock_addr), Type::STREAM, None)?;
        socket.connect(&sock_addr.into())?;

        let keepalive = TcpKeepalive::new()
            .with_time(KEEPALIVE_IDLE)
            .with_interval(KEEPALIVE_INTERVAL);
        #[cfg(any(target_os = "linux", target_os = "macos", target_os = "freebsd"))]
        let keepalive = keepalive.with_retries(KEEPALIVE_RETRIES);
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "freebsd")))]
        let _ = KEEPALIVE_RETRIES;
        if let Err(e) = socket.set_tcp_keepalive(&keepalive) {
            eprintln!("net: couldn't enable TCP keepalive (continuing without it): {e}");
        }

        let stream: TcpStream = socket.into();
        stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
        stream.set_nodelay(true)?;
        let reader_stream = stream.try_clone()?;

        let (tx, rx): (Sender<ServerEvent>, Receiver<ServerEvent>) = mpsc::channel();
        thread::spawn(move || read_loop(reader_stream, tx));

        Ok(Self { stream, events: rx })
    }

    pub fn send(&mut self, request: Request) -> std::io::Result<()> {
        let out: OutMessage = request.into();
        let mut line = serde_json::to_string(&out).expect("OutMessage always serializes");
        line.push('\n');

        match self.stream.write_all(line.as_bytes()) {
            Ok(()) => Ok(()),
            Err(e) => {
                eprintln!("net: WRITE FAILED for {}: {e} (kind: {:?})", line.trim_end(), e.kind());
                Err(e)
            }
        }
    }

    pub fn poll_events(&self) -> Vec<ServerEvent> {
        self.events.try_iter().collect()
    }
}

fn read_loop(stream: TcpStream, tx: Sender<ServerEvent>) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => {
                let _ = tx.send(ServerEvent::Disconnected);
                return;
            }
            Ok(_) => {
                let trimmed = line.trim_end();
                if trimmed.is_empty() {
                    continue;
                }
                if let Some(event) = parse_event(trimmed) {
                    if tx.send(event).is_err() {
                        return;
                    }
                }
            }
            Err(e) => {
                eprintln!("net: read error, treating as disconnect: {e}");
                let _ = tx.send(ServerEvent::Disconnected);
                return;
            }
        }
    }
}