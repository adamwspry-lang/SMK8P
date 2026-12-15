use crate::net::{LobbyClient, Request, RoomMember, ServerEvent};
use crate::wram;
use eframe::egui;

const HOST_COLOR: egui::Color32 = egui::Color32::from_rgb(0, 153, 0);
const PENDING_COLOR: egui::Color32 = egui::Color32::from_rgb(51, 102, 255);
const READY_COLOR: egui::Color32 = egui::Color32::from_rgb(230, 200, 0);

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
}

enum Screen {
    NotInRoom,
    InRoom,
}

pub struct LobbyApp {
    client: Option<LobbyClient>,
    screen: Screen,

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
    settings_clicked: bool,
    can_join: bool,

    item_box_mode: wram::ItemBoxSyncMode,
    coin_mode: wram::CoinSyncMode,
    sync_rng: bool,
    race_timeout_secs: u32,

    show_room_options: bool,
}

const DEFAULT_RACE_TIMEOUT_SECS: u32 = 220;

impl LobbyApp {
    pub fn new(server_addr: String) -> Self {
        Self {
            client: None,
            screen: Screen::NotInRoom,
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
            settings_clicked: false,
            can_join: true,
            item_box_mode: wram::ItemBoxSyncMode::Synced,
            coin_mode: wram::CoinSyncMode::Synced,
            sync_rng: true,
            race_timeout_secs: DEFAULT_RACE_TIMEOUT_SECS,
            show_room_options: false,
        }
    }

    pub fn set_mushroom_prompt(&mut self, can_enter: bool) {
        self.show_mushroom_prompt = can_enter;
    }

    pub fn set_can_join(&mut self, can_join: bool) {
        self.can_join = can_join;
    }

    pub fn take_settings_clicked(&mut self) -> bool {
        std::mem::take(&mut self.settings_clicked)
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
            ServerEvent::CollectibleTaken { .. } => {}
            ServerEvent::CollectibleRespawned { .. } => {}
            ServerEvent::Lap2Entered => {}
            ServerEvent::LightningUsed { .. } => {}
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
                race_timeout_secs,
            } => {
                self.room_code = code;
                self.status = status.clone();

                if let Some(host) = is_host {
                    self.is_host = host;
                }
                self.roster = build_roster(&status, &active, &pending, all_active_ready);

                self.item_box_mode = wram::ItemBoxSyncMode::from_wire(sync_item_boxes, item_box_respawn);
                self.coin_mode = wram::CoinSyncMode::from_wire(sync_coins, coin_respawn);
                self.sync_rng = sync_rng;
                self.race_timeout_secs = race_timeout_secs;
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
                self.return_to_screen1();
            }
            ServerEvent::RaceStart { .. } => {
                self.received_first_race_start = true;
            }
        }
    }

    fn return_to_screen1(&mut self) {
        self.screen = Screen::NotInRoom;
        self.room_code.clear();
        self.roster.clear();
        self.status.clear();
        self.is_host = false;
        self.received_first_race_start = false;
        self.show_room_options = false;
        self.item_box_mode = wram::ItemBoxSyncMode::Synced;
        self.coin_mode = wram::CoinSyncMode::Synced;
        self.sync_rng = true;
        self.race_timeout_secs = DEFAULT_RACE_TIMEOUT_SECS;
        self.cc_input = wram::CC_100;
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) -> Vec<ServerEvent> {
        let events = self.poll_events();
        for event in &events {
            self.handle_event(event.clone());
        }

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
            ui.horizontal(|ui| {
                let label = if self.show_room_options { "▼ Room Options" } else { "▶ Room Options" };
                if ui.button(label).clicked() {
                    self.show_room_options = !self.show_room_options;
                }
            });

            if self.show_room_options {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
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
                                race_timeout_secs: None,
                                cc: Some(cc as i32),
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
                                race_timeout_secs: None,
                                cc: None,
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
                                race_timeout_secs: None,
                                cc: None,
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
                                race_timeout_secs: None,
                                cc: None,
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
                                    race_timeout_secs: Some(value),
                                    cc: None,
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

        for row in &self.roster {
            let text = match row.status {
                PlayerStatus::Host => egui::RichText::new(&row.name).color(HOST_COLOR),
                PlayerStatus::Pending => egui::RichText::new(&row.name).color(PENDING_COLOR),
                PlayerStatus::Ready => egui::RichText::new(&row.name).color(READY_COLOR),
                PlayerStatus::Active => egui::RichText::new(&row.name),
            };
            ui.horizontal(|ui| {
                ui.label(text);
                let is_self = row.name == self.name_input;
                let kickable = show_kick && !is_self && row.status != PlayerStatus::Pending;
                if kickable && ui.small_button("Kick").clicked() {
                    kick_slot = Some(row.slot);
                }
            });
        }
        if let Some(slot) = kick_slot {
            self.send(Request::Kick { slot });
        }

        ui.separator();

        if self.status != "racing" {
            if ui.button("Exit Room").clicked() {
                self.send(Request::LeaveRoom);
                self.return_to_screen1();
            }
        }
    }
}

fn build_roster(
    status: &str,
    active: &[RoomMember],
    pending: &[RoomMember],
    all_active_ready: bool,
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
        rows.push(RosterRow { name: member.name.clone(), slot: member.slot, status: status_for_row });
    }
    for member in pending {
        rows.push(RosterRow { name: member.name.clone(), slot: member.slot, status: PlayerStatus::Pending });
    }
    rows
}

fn valid_name(name: &str) -> bool {
    name.len() == 3 && name.chars().all(|c| c.is_ascii_alphabetic())
}