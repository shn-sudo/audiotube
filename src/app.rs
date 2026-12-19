use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use image::DynamicImage;
use ratatui::layout::Size;
use ratatui::widgets::ListState;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::Protocol;
use ratatui_image::Resize;

use crate::message::Message;
use crate::player::{Player, PlayerEvent, PlayerEventKind};
use crate::search::Video;
use crate::thumbnails;

const SEARCH_LIMIT: usize = 25;
const THUMB_CACHE_LIMIT: usize = 64;
const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Search,
    List,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Playback {
    Stopped,
    Loading,
    Playing,
    Paused,
}

pub struct NowPlaying {
    pub id: String,
    pub title: String,
    pub channel: String,
}

#[derive(Clone)]
pub struct DetailTarget {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub duration: Option<u64>,
    pub live: bool,
    pub playing: bool,
}

pub struct App {
    pub picker: Picker,
    pub query: String,
    pub focus: Focus,
    pub results: Vec<Video>,
    pub selected: usize,
    pub list_state: ListState,
    pub searching: bool,
    pub status: Option<String>,
    pub needs_redraw: bool,
    pub should_quit: bool,
    pub now_playing: Option<NowPlaying>,
    pub playback: Playback,
    pub position: f64,
    pub duration: f64,
    pub volume: i64,
    pub tick: u64,

    play_epoch: u64,
    search_generation: u64,
    tx: Sender<Message>,
    player: Player,

    thumb_tx: Sender<(String, String)>,
    pub thumb_images: HashMap<String, DynamicImage>,
    pub thumb_pending: HashSet<String>,
    pub thumb_failed: HashSet<String>,
    thumb_protocol: Option<(String, Size, Protocol)>,

    last_progress_draw: f64,
}

impl App {
    pub fn new(picker: Picker, tx: Sender<Message>, player: Player) -> Self {
        let thumb_tx = thumbnails::spawn_worker(tx.clone());
        let app = Self {
            picker,
            query: String::new(),
            focus: Focus::Search,
            results: Vec::new(),
            selected: 0,
            list_state: ListState::default(),
            searching: false,
            status: None,
            needs_redraw: true,
            should_quit: false,
            now_playing: None,
            playback: Playback::Stopped,
            position: 0.0,
            duration: 0.0,
            volume: 100,
            tick: 0,
            play_epoch: 0,
            search_generation: 0,
            tx,
            player,
            thumb_tx,
            thumb_images: HashMap::new(),
            thumb_pending: HashSet::new(),
            thumb_failed: HashSet::new(),
            thumb_protocol: None,
            last_progress_draw: 0.0,
        };
        app.player.set_volume(app.volume);
        app
    }

    pub fn handle(&mut self, message: Message) {
        match message {
            Message::Key(key) => self.handle_key(key),
            Message::Paste(text) => {
                if self.focus == Focus::Search {
                    let cleaned: String = text
                        .chars()
                        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
                        .collect();
                    self.query.push_str(&cleaned);
                    self.needs_redraw = true;
                }
            }
            Message::Redraw => self.needs_redraw = true,
            Message::SearchDone { generation, result } => {
                if generation != self.search_generation {
                    return;
                }
                self.searching = false;
                match result {
                    Ok(videos) => {
                        self.results = videos;
                        self.selected = 0;
                        self.list_state
                            .select(if self.results.is_empty() { None } else { Some(0) });
                        self.status = None;
                    }
                    Err(error) => {
                        self.status = Some(error);
                    }
                }
                self.needs_redraw = true;
            }
            Message::ThumbDone { id, result } => {
                self.thumb_pending.remove(&id);
                match result {
                    Ok(image) => {
                        self.thumb_failed.remove(&id);
                        if self.thumb_images.len() >= THUMB_CACHE_LIMIT {
                            self.thumb_images.clear();
                            self.thumb_protocol = None;
                        }
                        self.thumb_images.insert(id, image);
                    }
                    Err(_) => {
                        self.thumb_failed.insert(id);
                    }
                }
                self.needs_redraw = true;
            }
            Message::Player(event) => self.handle_player(event),
        }
    }

    pub fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if (self.searching || self.playback == Playback::Loading) && self.tick % 2 == 0 {
            self.needs_redraw = true;
        }
    }

    pub fn spinner(&self) -> &'static str {
        SPINNER[(self.tick as usize / 2) % SPINNER.len()]
    }

    pub fn request_thumbnail(&mut self) {
        let Some(target) = self.detail_target() else {
            return;
        };

        let mut ids = vec![target.id.clone()];
        if let Some(next) = self.results.get(self.selected + 1) {
            ids.push(next.id.clone());
        }
        if self.selected > 0 {
            if let Some(previous) = self.results.get(self.selected - 1) {
                ids.push(previous.id.clone());
            }
        }

        for id in ids {
            if self.thumb_images.contains_key(&id)
                || self.thumb_pending.contains(&id)
                || self.thumb_failed.contains(&id)
            {
                continue;
            }
            self.thumb_pending.insert(id.clone());
            let url = format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg");
            if self.thumb_tx.send((id, url)).is_err() {
                break;
            }
        }
    }

    pub fn detail_target(&self) -> Option<DetailTarget> {
        if let Some(video) = self.results.get(self.selected) {
            let playing = self
                .now_playing
                .as_ref()
                .is_some_and(|now| now.id == video.id);
            Some(DetailTarget {
                id: video.id.clone(),
                title: video.title.clone(),
                channel: video.channel.clone(),
                duration: video.duration,
                live: video.live,
                playing,
            })
        } else {
            self.now_playing.as_ref().map(|now| DetailTarget {
                id: now.id.clone(),
                title: now.title.clone(),
                channel: now.channel.clone(),
                duration: None,
                live: false,
                playing: true,
            })
        }
    }

    /// Encode the cached thumbnail for the requested cell area. Encoding is
    /// only redone when the selected video or the pane size changes.
    pub fn thumbnail_protocol(&mut self, id: &str, size: Size) -> Option<&Protocol> {
        if size.width == 0 || size.height == 0 {
            return None;
        }

        let stale = match &self.thumb_protocol {
            Some((current_id, current_size, _)) => current_id != id || *current_size != size,
            None => true,
        };

        if stale {
            let image = self.thumb_images.get(id)?.clone();
            match self.picker.new_protocol(image, size, Resize::Fit(None)) {
                Ok(protocol) => {
                    self.thumb_protocol = Some((id.to_string(), size, protocol));
                }
                Err(_) => {
                    self.thumb_protocol = None;
                    return None;
                }
            }
        }

        self.thumb_protocol.as_ref().map(|(_, _, protocol)| protocol)
    }

    pub fn shutdown(&mut self) {
        self.player.shutdown();
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('c'))
        {
            self.should_quit = true;
            return;
        }

        match self.focus {
            Focus::Search => self.handle_search_key(key),
            Focus::List => self.handle_list_key(key),
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent) {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        match key.code {
            KeyCode::Enter => {
                if self.query.trim().is_empty() {
                    if !self.results.is_empty() {
                        self.focus = Focus::List;
                        self.needs_redraw = true;
                    }
                } else {
                    self.start_search();
                }
            }
            KeyCode::Esc => {
                if !self.results.is_empty() {
                    self.focus = Focus::List;
                } else {
                    self.query.clear();
                }
                self.needs_redraw = true;
            }
            KeyCode::Tab | KeyCode::Down => {
                if !self.results.is_empty() {
                    self.focus = Focus::List;
                    self.needs_redraw = true;
                }
            }
            KeyCode::Backspace => {
                self.query.pop();
                self.needs_redraw = true;
            }
            KeyCode::Char('u') if control => {
                self.query.clear();
                self.needs_redraw = true;
            }
            KeyCode::Char(c) if !control && !alt => {
                self.query.push(c);
                self.needs_redraw = true;
            }
            _ => {}
        }
    }

    fn handle_list_key(&mut self, key: KeyEvent) {
        let plain = !key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT);

        match key.code {
            KeyCode::Esc => {
                self.focus = Focus::Search;
                self.needs_redraw = true;
            }
            KeyCode::Char('/') if plain => {
                self.focus = Focus::Search;
                self.needs_redraw = true;
            }
            KeyCode::Char('q') if plain => self.should_quit = true,
            KeyCode::Down | KeyCode::Char('j') if plain => self.move_selection(1),
            KeyCode::Up | KeyCode::Char('k') if plain => self.move_selection(-1),
            KeyCode::PageDown if plain => self.move_selection(5),
            KeyCode::PageUp if plain => self.move_selection(-5),
            KeyCode::Home | KeyCode::Char('g') if plain => self.select_index(0),
            KeyCode::End | KeyCode::Char('G') if plain => {
                if !self.results.is_empty() {
                    self.select_index(self.results.len() - 1);
                }
            }
            KeyCode::Enter => self.play_selected(),
            KeyCode::Char(' ') if plain => {
                if self.now_playing.is_some() && self.playback != Playback::Stopped {
                    self.player.toggle_pause();
                }
            }
            KeyCode::Char('n') if plain => self.skip(1),
            KeyCode::Char('p') if plain => self.skip(-1),
            KeyCode::Char('+') | KeyCode::Char('=') if plain => self.change_volume(5),
            KeyCode::Char('-') if plain => self.change_volume(-5),
            KeyCode::Right | KeyCode::Char('l') if plain => self.seek(5),
            KeyCode::Left | KeyCode::Char('h') if plain => self.seek(-5),
            _ => {}
        }
    }

    fn start_search(&mut self) {
        let query = self.query.trim().to_string();
        if query.is_empty() {
            return;
        }

        self.search_generation += 1;
        self.searching = true;
        self.status = None;
        self.focus = Focus::List;
        self.needs_redraw = true;

        let generation = self.search_generation;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = crate::search::search(&query, SEARCH_LIMIT);
            let _ = tx.send(Message::SearchDone { generation, result });
        });
    }

    fn move_selection(&mut self, delta: isize) {
        if self.results.is_empty() {
            return;
        }
        let last = self.results.len() - 1;
        let next = (self.selected as isize + delta).clamp(0, last as isize) as usize;
        self.select_index(next);
    }

    fn select_index(&mut self, index: usize) {
        if self.results.is_empty() {
            return;
        }
        self.selected = index.min(self.results.len() - 1);
        self.list_state.select(Some(self.selected));
        self.needs_redraw = true;
    }

    fn play_selected(&mut self) {
        if self.results.is_empty() {
            return;
        }
        self.play_index(self.selected);
    }

    fn play_index(&mut self, index: usize) {
        let Some(video) = self.results.get(index).cloned() else {
            return;
        };

        self.selected = index;
        self.list_state.select(Some(index));
        self.play_epoch = self.play_epoch.wrapping_add(1);
        self.player.play(&video.id, self.play_epoch);
        self.now_playing = Some(NowPlaying {
            id: video.id,
            title: video.title,
            channel: video.channel,
        });
        self.playback = Playback::Loading;
        self.position = 0.0;
        self.duration = video.duration.unwrap_or(0) as f64;
        self.last_progress_draw = 0.0;
        self.status = None;
        self.needs_redraw = true;
    }

    fn skip(&mut self, direction: isize) {
        if self.results.is_empty() {
            return;
        }

        let current = self.now_playing.as_ref().and_then(|now| {
            self.results
                .iter()
                .position(|video| video.id == now.id)
        });

        let target = match current {
            Some(index) => index as isize + direction,
            None => self.selected as isize,
        };

        if target >= 0 && (target as usize) < self.results.len() {
            self.play_index(target as usize);
        }
    }

    fn change_volume(&mut self, delta: i64) {
        self.volume = (self.volume + delta).clamp(0, 130);
        self.player.set_volume(self.volume);
        self.needs_redraw = true;
    }

    fn seek(&mut self, seconds: i64) {
        if self.now_playing.is_some() && self.playback != Playback::Stopped {
            self.player.seek(seconds);
        }
    }

    fn handle_player(&mut self, event: PlayerEvent) {
        if event.epoch != self.play_epoch {
            return;
        }

        match event.kind {
            PlayerEventKind::Loaded => {
                if self.now_playing.is_some() && self.playback == Playback::Loading {
                    self.playback = Playback::Playing;
                }
                self.needs_redraw = true;
            }
            PlayerEventKind::Paused(paused) => {
                if self.now_playing.is_some() {
                    if paused {
                        self.playback = Playback::Paused;
                    } else if self.playback == Playback::Paused {
                        self.playback = Playback::Playing;
                    }
                }
                self.needs_redraw = true;
            }
            PlayerEventKind::Progress { position, duration } => {
                self.position = position;
                if duration.is_finite() && duration > 0.0 {
                    self.duration = duration;
                }
                if (position - self.last_progress_draw).abs() >= 0.25 {
                    self.last_progress_draw = position;
                    self.needs_redraw = true;
                }
            }
            PlayerEventKind::Volume(volume) => {
                self.volume = volume.round() as i64;
                self.needs_redraw = true;
            }
            PlayerEventKind::Eof => self.auto_next(),
            PlayerEventKind::Failed(error) => {
                self.now_playing = None;
                self.playback = Playback::Stopped;
                self.position = 0.0;
                self.duration = 0.0;
                self.status = Some(format!("Playback failed: {error}"));
                self.needs_redraw = true;
            }
        }
    }

    fn auto_next(&mut self) {
        let Some(now) = &self.now_playing else {
            return;
        };

        let current = self
            .results
            .iter()
            .position(|video| video.id == now.id);

        match current {
            Some(index) if index + 1 < self.results.len() => self.play_index(index + 1),
            _ => {
                self.now_playing = None;
                self.playback = Playback::Stopped;
                self.position = 0.0;
                self.duration = 0.0;
                self.needs_redraw = true;
            }
        }
    }
}
