use crate::net::{LobbyClient, Request, RoomMember, ServerEvent};
use crate::wram;
use eframe::egui;
use std::collections::HashMap;

const HOST_COLOR: egui::Color32 = egui::Color32::from_rgb(0, 153, 0);
const PENDING_COLOR: egui::Color32 = egui::Color32::from_rgb(51, 102, 255);
const READY_COLOR: egui::Color32 = egui::Color32::from_rgb(230, 200, 0);
const GAP_COLOR: egui::Color32 = egui::Color32::from_rgb(235, 110, 110);

const CHARACTER_ICON_BYTES: [&[u8]; wram::NUM_CHARACTERS] = [
    include_bytes!("../assets/sprites/mario.png"),
    include_bytes!("../assets/sprites/luigi.png"),
    include_bytes!("../assets/sprites/bowser.png"),
    include_bytes!("../assets/sprites/peach.png"),
    include_bytes!("../assets/sprites/dkj.png"),
    include_bytes!("../assets/sprites/koopa.png"),
    include_bytes!("../assets/sprites/toad.png"),
    include_bytes!("../assets/sprites/yoshi.png"),
];

const HELD_ITEM_ICON_BYTES: [&[u8]; wram::NUM_HELD_ITEM_ICONS] = [
    include_bytes!("../assets/sprites/mushroom.png"),
    include_bytes!("../assets/sprites/feather.png"),
    include_bytes!("../assets/sprites/star.png"),
    include_bytes!("../assets/sprites/banana.png"),
    include_bytes!("../assets/sprites/greenshell.png"),
    include_bytes!("../assets/sprites/redshell.png"),
    include_bytes!("../assets/sprites/coin.png"),
    include_bytes!("../assets/sprites/shock.png"),
];

#[derive(Debug, Clone, PartialEq)]
enum PlayerStatus {
    Host,
    Active,
    Pending,
    Ready,
}

#[derive(Debug, Clone)]
struct RosterRow {
    name: String,
    slot: i32,
    status: PlayerStatus,
    character: Option<usize>,
}

enum Screen {
    NotInRoom,
    InRoom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    GrandPrix,
    TimeTrial,
}

impl Default for GameMode {
    fn default() -> Self {
        GameMode::GrandPrix
    }
}

impl GameMode {
    pub fn to_wire(self) -> String {
        match self {
            GameMode::GrandPrix => "gp".to_string(),
            GameMode::TimeTrial => "tt".to_string(),
        }
    }

    pub fn from_wire(s: &str) -> Self {
        match s {
            "tt" => GameMode::TimeTrial,
            _ => GameMode::GrandPrix,
        }
    }
}

pub struct LobbyApp {
    client: Option<LobbyClient>,
    screen: Screen,
    game_mode: GameMode,
    track_mode: TrackMode,
    vote: Option<VoteUi>,

    name_input: String,
    join_code_input: String,
    create_public: bool,
    public_rooms: Vec<(String, i32)>,
    last_refresh: std::time::Instant,
    refresh_interval: std::time::Duration,

    room_code: String,
    roster: Vec<RosterRow>,
    status: String,
    is_host: bool,

    last_error: Option<String>,

    server_addr: String,

    start_track_input: u8,
    cc_input: u8,

    show_mushroom_prompt: bool,
    received_first_race_start: bool,
    all_active_ready: bool,
    settings_clicked: bool,
    leave_room_clicked: bool,
    can_join: bool,

    item_box_mode: wram::ItemBoxSyncMode,
    coin_mode: wram::CoinSyncMode,
    sync_rng: bool,
    broadcast_items: bool,
    race_timeout_secs: u32,

    show_room_options: bool,

    next_ping_nonce: u32,
    pending_ping: Option<(u32, std::time::Instant)>,
    last_ping_sent: std::time::Instant,
    ping_interval: std::time::Duration,
    latency_ms: Option<f64>,

    character_map: HashMap<i32, usize>,
    character_textures: [Option<egui::TextureHandle>; wram::NUM_CHARACTERS],

    item_map: HashMap<i32, usize>,
    item_textures: [Option<egui::TextureHandle>; wram::NUM_HELD_ITEM_ICONS],

    rank_map: HashMap<i32, usize>,

    gap_map: HashMap<i32, i64>,
}

const TRACK_NAMES: [&str; 20] = [
    "MC1", "DP1", "GV1", "BC1", "MC2", "CI1", "GV2", "DP2", "BC2", "MC3", "KB1", "CI2", "VL1", "BC3",
    "MC4", "DP3", "KB2", "GV3", "VL2", "RR",
];

fn track_name(track: i32) -> &'static str {
    usize::try_from(track).ok().and_then(|i| TRACK_NAMES.get(i)).copied().unwrap_or("???")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackMode {
    Ordered,
    Random,
    Vote,
}

impl TrackMode {
    pub fn to_wire(self) -> String {
        match self {
            TrackMode::Ordered => "ordered",
            TrackMode::Random => "random",
            TrackMode::Vote => "vote",
        }
        .to_string()
    }

    pub fn from_wire(s: &str) -> Self {
        match s {
            "random" => TrackMode::Random,
            "vote" => TrackMode::Vote,
            _ => TrackMode::Ordered,
        }
    }
}

#[derive(Debug, Clone)]
struct VoteUi {
    options: Vec<i32>,
    counts: Vec<i32>,
    my_vote: Option<usize>,
    started: std::time::Instant,
    duration: std::time::Duration,
    winner: Option<(usize, i32, std::time::Instant)>,
}

const VOTE_RESULT_DISPLAY: std::time::Duration = std::time::Duration::from_secs(4);

const DEFAULT_RACE_TIMEOUT_SECS: u32 = 220;
const PING_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);

impl LobbyApp {
    pub fn new(server_addr: String) -> Self {
        Self {
            client: None,
            screen: Screen::NotInRoom,
            game_mode: GameMode::default(),
            track_mode: TrackMode::Ordered,
            vote: None,
            name_input: String::new(),
            join_code_input: String::new(),
            create_public: true,
            public_rooms: Vec::new(),
            last_refresh: std::time::Instant::now(),
            refresh_interval: std::time::Duration::from_secs(4),
            room_code: String::new(),
            roster: Vec::new(),
            status: String::new(),
            is_host: false,
            last_error: None,
            server_addr,
            start_track_input: 0,
            cc_input: wram::CC_150,
            show_mushroom_prompt: false,
            received_first_race_start: false,
            all_active_ready: false,
            settings_clicked: false,
            leave_room_clicked: false,
            can_join: true,
            item_box_mode: wram::ItemBoxSyncMode::Synced,
            coin_mode: wram::CoinSyncMode::Synced,
            sync_rng: true,
            broadcast_items: true,
            race_timeout_secs: DEFAULT_RACE_TIMEOUT_SECS,
            show_room_options: false,
            next_ping_nonce: 0,
            pending_ping: None,
            last_ping_sent: std::time::Instant::now(),
            ping_interval: PING_INTERVAL,
            latency_ms: None,
            character_map: HashMap::new(),
            character_textures: Default::default(),
            item_map: HashMap::new(),
            item_textures: Default::default(),
            rank_map: HashMap::new(),
            gap_map: HashMap::new(),
        }
    }

    pub fn latency_ms(&self) -> Option<f64> {
        self.latency_ms
    }

    pub fn set_mushroom_prompt(&mut self, can_enter: bool) {
        self.show_mushroom_prompt = can_enter;
    }

    pub fn set_can_join(&mut self, can_join: bool) {
        self.can_join = can_join;
    }

    pub fn set_character_map(&mut self, map: HashMap<i32, usize>) {
        self.character_map = map;
    }

    pub fn set_item_map(&mut self, map: HashMap<i32, usize>) {
        self.item_map = map;
    }

    pub fn set_rank_map(&mut self, map: HashMap<i32, usize>) {
        self.rank_map = map;
    }

    pub fn set_gap_map(&mut self, map: HashMap<i32, i64>) {
        self.gap_map = map;
    }

    fn character_texture(&mut self, ctx: &egui::Context, idx: usize) -> Option<egui::TextureHandle> {
        let slot = self.character_textures.get_mut(idx)?;
        if slot.is_none() {
            match image::load_from_memory(CHARACTER_ICON_BYTES[idx]) {
                Ok(img) => {
                    let img = img.into_rgba8();
                    let (w, h) = img.dimensions();
                    let color_image =
                        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img.into_raw());
                    *slot = Some(ctx.load_texture(format!("char_icon_{idx}"), color_image, egui::TextureOptions::NEAREST));
                }
                Err(e) => eprintln!("lobby: failed to decode character icon {idx}: {e}"),
            }
        }
        slot.clone()
    }

    fn item_texture(&mut self, ctx: &egui::Context, idx: usize) -> Option<egui::TextureHandle> {
        let slot = self.item_textures.get_mut(idx)?;
        if slot.is_none() {
            match image::load_from_memory(HELD_ITEM_ICON_BYTES[idx]) {
                Ok(img) => {
                    let img = img.into_rgba8();
                    let (w, h) = img.dimensions();
                    let color_image =
                        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img.into_raw());
                    *slot = Some(ctx.load_texture(format!("item_icon_{idx}"), color_image, egui::TextureOptions::NEAREST));
                }
                Err(e) => eprintln!("lobby: failed to decode item icon {idx}: {e}"),
            }
        }
        slot.clone()
    }

    pub fn take_settings_clicked(&mut self) -> bool {
        std::mem::take(&mut self.settings_clicked)
    }

    pub fn take_leave_room_clicked(&mut self) -> bool {
        std::mem::take(&mut self.leave_room_clicked)
    }

    pub fn start_track(&self) -> u8 {
        self.start_track_input
    }

    pub fn cc(&self) -> u8 {
        self.cc_input
    }

    pub fn item_box_mode(&self) -> wram::ItemBoxSyncMode {
        self.item_box_mode
    }

    pub fn name_input(&self) -> &str {
        &self.name_input
    }

    pub fn track_mode(&self) -> TrackMode {
        self.track_mode
    }

    pub fn game_mode(&self) -> GameMode {
        self.game_mode
    }

    fn ensure_connected(&mut self) {
        if self.client.is_none() {
            match LobbyClient::connect(&self.server_addr) {
                Ok(c) => self.client = Some(c),
                Err(e) => {
                    self.last_error = Some(format!("couldn't connect to {}: {e}", self.server_addr));
                }
            }
        }
    }

    pub fn send(&mut self, request: Request) {
        self.ensure_connected();
        if let Some(client) = &mut self.client {
            if let Err(e) = client.send(request) {
                self.last_error = Some(format!("send failed: {e}"));
                self.client = None;
                self.return_to_screen1();
            }
        }
    }

    fn poll_events(&mut self) -> Vec<ServerEvent> {
        let Some(client) = &self.client else { return Vec::new() };
        client.poll_events()
    }

    fn handle_event(&mut self, event: ServerEvent) {
        match event {
            ServerEvent::RoomCreated { code, .. } | ServerEvent::Joined { code, .. } => {
                self.room_code = code;
                self.screen = Screen::InRoom;
                self.last_error = None;
            }
            ServerEvent::RoomList { rooms } => {
                self.public_rooms = rooms;
            }
            ServerEvent::FoldedIn { .. } => {}
            ServerEvent::ItemSpawn { .. } => {}
            ServerEvent::ItemUsed { .. } => {}
            ServerEvent::ItemDespawning { .. } => {}
            ServerEvent::ItemHeld { .. } => {}
            ServerEvent::CheckpointGap { .. } => {}
            ServerEvent::CollectibleTaken { .. } => {}
            ServerEvent::CollectibleRespawned { .. } => {}
            ServerEvent::Lap2Entered => {}
            ServerEvent::AllFinished => {}
            ServerEvent::LightningUsed { .. } => {}
            ServerEvent::Pong { nonce } => {
                if let Some((sent_nonce, sent_at)) = self.pending_ping {
                    if sent_nonce == nonce {
                        self.latency_ms = Some(sent_at.elapsed().as_secs_f64() * 1000.0);
                        self.pending_ping = None;
                    }
                }
            }
            ServerEvent::RoomState {
                code,
                status,
                active,
                pending,
                is_host,
                all_active_ready,
                next_track: _,
                next_cc: _,
                next_rng_seed: _,
                sync_item_boxes,
                item_box_respawn,
                sync_coins,
                coin_respawn,
                sync_rng,
                broadcast_items,
                race_timeout_secs,
                game_mode,
                track_mode,
            } => {
                self.room_code = code;
                self.status = status.clone();

                if let Some(host) = is_host {
                    self.is_host = host;
                }
                self.roster =
                    build_roster(&status, &active, &pending, all_active_ready, &self.character_map);
                self.all_active_ready = all_active_ready;

                self.item_box_mode = wram::ItemBoxSyncMode::from_wire(sync_item_boxes, item_box_respawn);
                self.coin_mode = wram::CoinSyncMode::from_wire(sync_coins, coin_respawn);
                self.sync_rng = sync_rng;
                self.broadcast_items = broadcast_items;
                self.race_timeout_secs = race_timeout_secs;
                let _ = GameMode::from_wire(&game_mode);
                self.game_mode = GameMode::GrandPrix;
                self.track_mode = TrackMode::from_wire(&track_mode);
            }
            ServerEvent::VoteStart { options, duration_ms } => {
                self.vote = Some(VoteUi {
                    counts: vec![0; options.len()],
                    options,
                    my_vote: None,
                    started: std::time::Instant::now(),
                    duration: std::time::Duration::from_millis(duration_ms as u64),
                    winner: None,
                });
            }
            ServerEvent::VoteUpdate { counts } => {
                if let Some(v) = &mut self.vote {
                    v.counts = counts;
                }
            }
            ServerEvent::VoteResult { winner_index, track, counts } => {
                if let Some(v) = &mut self.vote {
                    v.counts = counts;
                    v.winner = Some((winner_index.max(0) as usize, track, std::time::Instant::now()));
                }
            }
            ServerEvent::RoomClosed { reason } => {
                self.last_error = Some(format!("room closed: {reason}"));
                self.return_to_screen1();
            }
            ServerEvent::Kicked => {
                self.last_error = Some("you were kicked from the room".to_string());
                self.return_to_screen1();
            }
            ServerEvent::Left => {
                self.return_to_screen1();
            }
            ServerEvent::Error { reason, message } => {
                self.last_error = Some(format!("{reason}: {message}"));
            }
            ServerEvent::Disconnected => {
                self.last_error = Some("disconnected from server".to_string());
                self.client = None;
                self.pending_ping = None;
                self.latency_ms = None;
                self.return_to_screen1();
            }
            ServerEvent::RaceStart { .. } => {
                self.vote = None;
                self.received_first_race_start = true;
            }
        }
    }

    fn maybe_send_ping(&mut self) {
        if self.client.is_none() || self.pending_ping.is_some() {
            return;
        }
        if self.last_ping_sent.elapsed() < self.ping_interval {
            return;
        }
        let nonce = self.next_ping_nonce;
        self.next_ping_nonce = self.next_ping_nonce.wrapping_add(1);
        self.pending_ping = Some((nonce, std::time::Instant::now()));
        self.last_ping_sent = std::time::Instant::now();
        self.send(Request::Ping { nonce });
    }

    fn return_to_screen1(&mut self) {
        self.screen = Screen::NotInRoom;
        self.room_code.clear();
        self.roster.clear();
        self.status.clear();
        self.is_host = false;
        self.received_first_race_start = false;
        self.all_active_ready = false;
        self.show_room_options = false;
        self.vote = None;
        self.track_mode = TrackMode::Ordered;
        self.item_box_mode = wram::ItemBoxSyncMode::Synced;
        self.coin_mode = wram::CoinSyncMode::Synced;
        self.sync_rng = true;
        self.broadcast_items = true;
        self.race_timeout_secs = DEFAULT_RACE_TIMEOUT_SECS;
        self.cc_input = wram::CC_150;
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) -> Vec<ServerEvent> {
        let events = self.poll_events();
        for event in &events {
            self.handle_event(event.clone());
        }
        self.maybe_send_ping();

        if let Some(err) = &self.last_error {
            ui.colored_label(egui::Color32::RED, err);
            ui.separator();
        }

        match self.screen {
            Screen::NotInRoom => self.draw_screen1(ui),
            Screen::InRoom => self.draw_screen2(ui),
        }

        events
    }

    fn draw_screen1(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("SMK 8-Player");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("⚙").on_hover_text("Settings").clicked() {
                    self.settings_clicked = true;
                }
            });
        });
        ui.separator();

        ui.label("Name (3 letters):");
        ui.text_edit_singleline(&mut self.name_input);

        self.name_input = self.name_input.to_uppercase();
        self.name_input.truncate(3);

        let name_valid = valid_name(&self.name_input);
        if !name_valid {
            ui.colored_label(egui::Color32::GRAY, "Enter a 3-letter name to continue");
        }
        if !self.can_join {
            ui.colored_label(egui::Color32::GRAY, "Return to the title screen before joining or creating a room");
        }

        ui.separator();

        ui.add_enabled_ui(name_valid && self.can_join, |ui| {
            ui.label("Create Room");
            ui.checkbox(&mut self.create_public, "Public room");
            if ui.button("Create Room").clicked() {
                self.send(Request::CreateRoom {
                    name: self.name_input.clone(),
                    public: self.create_public,
                    game_mode: self.game_mode.to_wire(),
                });
            }

            ui.separator();

            ui.label("Join Room");
            ui.text_edit_singleline(&mut self.join_code_input);
            self.join_code_input = self.join_code_input.to_uppercase();
            let code_valid = !self.join_code_input.is_empty();
            if ui
                .add_enabled(code_valid, egui::Button::new("Join Room"))
                .clicked()
            {
                self.send(Request::JoinRoom {
                    name: self.name_input.clone(),
                    code: self.join_code_input.clone(),
                });
            }

            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Public Rooms");
                if ui.small_button("Refresh").clicked() {
                    self.send(Request::ListRooms);
                    self.last_refresh = std::time::Instant::now();
                }
            });
            if self.last_refresh.elapsed() >= self.refresh_interval {
                self.send(Request::ListRooms);
                self.last_refresh = std::time::Instant::now();
            }

            let mut clicked_code: Option<String> = None;
            for (code, count) in &self.public_rooms {
                if ui.button(format!("{code}  ({count}/8)")).clicked() {
                    clicked_code = Some(code.clone());
                }
            }
            if let Some(code) = clicked_code {
                self.join_code_input = code.clone();
                self.send(Request::JoinRoom { name: self.name_input.clone(), code });
            }
        });
    }

    fn draw_vote(&mut self, ui: &mut egui::Ui) {
        if let Some(VoteUi { winner: Some((_, _, at)), .. }) = &self.vote {
            if at.elapsed() >= VOTE_RESULT_DISPLAY {
                self.vote = None;
            }
        }
        let Some(vote) = self.vote.clone() else { return };

        ui.separator();
        match vote.winner {
            Some((_, track, _)) => {
                ui.label(egui::RichText::new(format!("Next track: {}", track_name(track))).strong());
            }
            None => {
                let remaining = vote.duration.saturating_sub(vote.started.elapsed());
                ui.label(format!("Vote for the next track ({}s)", remaining.as_secs() + 1));
            }
        }

        let mut clicked: Option<usize> = None;
        egui::Grid::new("vote_grid").show(ui, |ui| {
            for (i, &track) in vote.options.iter().enumerate() {
                ui.vertical(|ui| {
                    let highlighted = match vote.winner {
                        Some((w, _, _)) => w == i,
                        None => vote.my_vote == Some(i),
                    };
                    let button = egui::Button::new(track_name(track)).selected(highlighted);
                    if ui.add_enabled(vote.winner.is_none(), button).clicked() {
                        clicked = Some(i);
                    }
                    let n = vote.counts.get(i).copied().unwrap_or(0);
                    ui.label(format!("{n} vote{}", if n == 1 { "" } else { "s" }));
                });
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        if let Some(i) = clicked {
            self.send(Request::Vote { option: i as u8 });
            if let Some(v) = &mut self.vote {
                v.my_vote = Some(i);
            }
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
    }

    fn draw_screen2(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(format!("Room: {}", self.room_code));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("⚙").on_hover_text("Settings").clicked() {
                    self.settings_clicked = true;
                }
            });
        });
        ui.separator();

        if self.show_mushroom_prompt && !self.received_first_race_start {
            ui.colored_label(READY_COLOR, "Please enter the Mushroom Cup");
            ui.separator();
        }

        if self.is_host && self.status == "lobby" {
            let enabled = self.all_active_ready;
            let button = ui.add_enabled(enabled, egui::Button::new("Start Room"));
            if !enabled {
                button.on_hover_text("Every player must reach the cup-select screen first");
            } else if button.clicked() {
                self.send(Request::StartRoom {
                    start_track: self.start_track_input as i32,
                    cc: self.cc_input as i32,
                });
            }
            ui.separator();
        }

        if self.is_host && self.status == "lobby" {
            ui.horizontal(|ui| {
                let label = if self.show_room_options { "▼ Room Options" } else { "▶ Room Options" };
                if ui.button(label).clicked() {
                    self.show_room_options = !self.show_room_options;
                }
            });

            if self.show_room_options {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        if false {
                            ui.label("Mode:");
                            let mut game_mode = self.game_mode;
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut game_mode, GameMode::GrandPrix, "Grand Prix");
                                ui.radio_value(&mut game_mode, GameMode::TimeTrial, "Time Trial");
                            });
                            if game_mode != self.game_mode {
                                self.game_mode = game_mode;
                                self.send(Request::SetRoomOptions {
                                    sync_item_boxes: None,
                                    item_box_respawn: None,
                                    sync_coins: None,
                                    coin_respawn: None,
                                    sync_rng: None,
                                    broadcast_items: None,
                                    race_timeout_secs: None,
                                    cc: None,
                                    game_mode: Some(game_mode.to_wire()),
                                    track_mode: None,
                                });
                            }
                        }

                        if self.track_mode != TrackMode::Random {
                            ui.horizontal(|ui| {
                            ui.label("Start track:");
                            let mut value = self.start_track_input as i32;
                            if ui
                                .add(egui::DragValue::new(&mut value).range(0..=19))
                                .changed()
                            {
                                self.start_track_input = value as u8;
                            }
                        });
                        }
                        ui.separator();

                        ui.label("Track selection:");
                        let mut track_mode = self.track_mode;
                        ui.vertical(|ui| {
                            ui.radio_value(&mut track_mode, TrackMode::Ordered, "Ordered");
                            ui.radio_value(&mut track_mode, TrackMode::Random, "Random");
                            ui.radio_value(&mut track_mode, TrackMode::Vote, "Vote");
                        });
                        if track_mode != self.track_mode {
                            self.track_mode = track_mode;
                            self.send(Request::SetRoomOptions {
                                sync_item_boxes: None,
                                item_box_respawn: None,
                                sync_coins: None,
                                coin_respawn: None,
                                sync_rng: None,
                                broadcast_items: None,
                                race_timeout_secs: None,
                                cc: None,
                                game_mode: None,
                                track_mode: Some(track_mode.to_wire()),
                            });
                        }
                        ui.separator();

                        ui.label("cc:");
                        let mut cc = self.cc_input;
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut cc, wram::CC_50, "50cc");
                            ui.radio_value(&mut cc, wram::CC_100, "100cc");
                            ui.radio_value(&mut cc, wram::CC_150, "150cc");
                        });
                        if cc != self.cc_input {
                            self.cc_input = cc;
                            self.send(Request::SetRoomOptions {
                                sync_item_boxes: None,
                                item_box_respawn: None,
                                sync_coins: None,
                                coin_respawn: None,
                                sync_rng: None,
                                broadcast_items: None,
                                race_timeout_secs: None,
                                cc: Some(cc as i32),
                                game_mode: None,
                                track_mode: None,
                            });
                        }
                        ui.separator();

                        ui.label("Item boxes:");
                        let mut mode = self.item_box_mode;
                        ui.vertical(|ui| {
                            ui.radio_value(&mut mode, wram::ItemBoxSyncMode::Off, "Unsynced");
                            ui.radio_value(&mut mode, wram::ItemBoxSyncMode::Synced, "Synced");
                            ui.radio_value(&mut mode, wram::ItemBoxSyncMode::Respawn, "Respawn");
                        });
                        if mode != self.item_box_mode {
                            self.item_box_mode = mode;
                            let (sync_item_boxes, item_box_respawn) = mode.to_wire();
                            self.send(Request::SetRoomOptions {
                                sync_item_boxes: Some(sync_item_boxes),
                                item_box_respawn: Some(item_box_respawn),
                                sync_coins: None,
                                coin_respawn: None,
                                sync_rng: None,
                                broadcast_items: None,
                                race_timeout_secs: None,
                                cc: None,
                                game_mode: None,
                                track_mode: None,
                            });
                        }
                        ui.separator();

                        ui.label("Coins:");
                        let mut coin_mode = self.coin_mode;
                        ui.vertical(|ui| {
                            ui.radio_value(&mut coin_mode, wram::CoinSyncMode::Off, "Unsynced");
                            ui.radio_value(&mut coin_mode, wram::CoinSyncMode::Synced, "Synced");
                            ui.radio_value(&mut coin_mode, wram::CoinSyncMode::Respawn, "Respawn");
                        });
                        if coin_mode != self.coin_mode {
                            self.coin_mode = coin_mode;
                            let (sync_coins, coin_respawn) = coin_mode.to_wire();
                            self.send(Request::SetRoomOptions {
                                sync_item_boxes: None,
                                item_box_respawn: None,
                                sync_coins: Some(sync_coins),
                                coin_respawn: Some(coin_respawn),
                                sync_rng: None,
                                broadcast_items: None,
                                race_timeout_secs: None,
                                cc: None,
                                game_mode: None,
                                track_mode: None,
                            });
                        }
                        ui.separator();

                        let mut sync_rng = self.sync_rng;
                        if ui.checkbox(&mut sync_rng, "Sync RNG").changed() {
                            self.sync_rng = sync_rng;
                            self.send(Request::SetRoomOptions {
                                sync_item_boxes: None,
                                item_box_respawn: None,
                                sync_coins: None,
                                coin_respawn: None,
                                sync_rng: Some(sync_rng),
                                broadcast_items: None,
                                race_timeout_secs: None,
                                cc: None,
                                game_mode: None,
                                track_mode: None,
                            });
                        }
                        ui.separator();

                        let mut broadcast_items = self.broadcast_items;
                        if ui.checkbox(&mut broadcast_items, "Broadcast held items").changed() {
                            self.broadcast_items = broadcast_items;
                            self.send(Request::SetRoomOptions {
                                sync_item_boxes: None,
                                item_box_respawn: None,
                                sync_coins: None,
                                coin_respawn: None,
                                sync_rng: None,
                                broadcast_items: Some(broadcast_items),
                                race_timeout_secs: None,
                                cc: None,
                                game_mode: None,
                                track_mode: None,
                            });
                        }
                        ui.separator();

                        ui.horizontal(|ui| {
                            ui.label("Race timeout (seconds):");
                            let mut value = self.race_timeout_secs;
                            if ui
                                .add(egui::DragValue::new(&mut value).range(0..=3600))
                                .changed()
                            {
                                self.race_timeout_secs = value;
                                self.send(Request::SetRoomOptions {
                                    sync_item_boxes: None,
                                    item_box_respawn: None,
                                    sync_coins: None,
                                    coin_respawn: None,
                                    sync_rng: None,
                                    broadcast_items: None,
                                    race_timeout_secs: Some(value),
                                    cc: None,
                                    game_mode: None,
                                    track_mode: None,
                                });
                            }
                        });
                    });
                });
            }
            ui.separator();
        }

        ui.label(format!("{}/8 players", self.roster.len()));
        ui.separator();

        let show_kick = self.is_host && self.status == "lobby";
        let mut kick_slot: Option<i32> = None;

        let mut roster = self.roster.clone();
        roster.sort_by_key(|row| match self.rank_map.get(&row.slot) {
            Some(&pos) => (0u8, pos),
            None => (1u8, 0usize),
        });
        for row in &roster {
            let text = match row.status {
                PlayerStatus::Host => egui::RichText::new(&row.name).color(HOST_COLOR),
                PlayerStatus::Pending => egui::RichText::new(&row.name).color(PENDING_COLOR),
                PlayerStatus::Ready => egui::RichText::new(&row.name).color(READY_COLOR),
                PlayerStatus::Active => egui::RichText::new(&row.name),
            };
            let icon = if self.status != "lobby" {
                row.character.and_then(|idx| self.character_texture(ui.ctx(), idx))
            } else {
                None
            };
            let item_icon = if self.status != "lobby" {
                self.item_map.get(&row.slot).copied().and_then(|idx| self.item_texture(ui.ctx(), idx))
            } else {
                None
            };
            let gap_text = if self.status != "lobby" {
                self.gap_map
                    .get(&row.slot)
                    .copied()
                    .filter(|&ms| ms > 0)
                    .map(|ms| format!("+{:.2}", ms as f64 / 1000.0))
            } else {
                None
            };
            ui.horizontal(|ui| {
                if let Some(tex) = &icon {
                    ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(16.0, 16.0)));
                }
                ui.label(text);
                if let Some(g) = &gap_text {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(g).monospace().italics().small().color(GAP_COLOR));
                }
                let is_self = row.name == self.name_input;
                let kickable = show_kick && !is_self && row.status != PlayerStatus::Pending;
                if kickable && ui.small_button("Kick").clicked() {
                    kick_slot = Some(row.slot);
                }
                if let Some(tex) = &item_icon {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(16.0, 16.0)));
                    });
                }
            });
        }
        if let Some(slot) = kick_slot {
            self.send(Request::Kick { slot });
        }

        self.draw_vote(ui);

        ui.separator();

        if self.status != "racing" {
            if ui.button("Exit Room").clicked() {
                self.send(Request::LeaveRoom);
                self.return_to_screen1();
            }
        } else if ui.button("Leave Room").clicked() {
            self.send(Request::LeaveRoom);
            self.leave_room_clicked = true;
        }
    }
}

fn build_roster(
    status: &str,
    active: &[RoomMember],
    pending: &[RoomMember],
    all_active_ready: bool,
    character_map: &HashMap<i32, usize>,
) -> Vec<RosterRow> {
    let mut rows = Vec::new();
    for (i, member) in active.iter().enumerate() {
        let status_for_row = if status == "lobby" && i == 0 {
            PlayerStatus::Host
        } else if member.ready && !all_active_ready {
            PlayerStatus::Ready
        } else {
            PlayerStatus::Active
        };
        rows.push(RosterRow {
            name: member.name.clone(),
            slot: member.slot,
            status: status_for_row,
            character: character_map.get(&member.slot).copied(),
        });
    }
    for member in pending {
        rows.push(RosterRow {
            name: member.name.clone(),
            slot: member.slot,
            status: PlayerStatus::Pending,
            character: character_map.get(&member.slot).copied(),
        });
    }
    rows
}

fn valid_name(name: &str) -> bool {
    name.len() == 3 && name.chars().all(|c| c.is_ascii_alphabetic())
}