use std::env;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::message::Message;

/// Every event is tagged with the epoch of the `Play` command that caused it,
/// so events from a replaced mpv process can never affect a newer track.
#[derive(Debug, Clone)]
pub struct PlayerEvent {
    pub epoch: u64,
    pub kind: PlayerEventKind,
}

#[derive(Debug, Clone)]
pub enum PlayerEventKind {
    /// mpv finished resolving the stream and playback can start.
    Loaded,
    /// The track reached its natural end.
    Eof,
    Failed(String),
    Paused(bool),
    Progress { position: f64, duration: f64 },
    Volume(f64),
}

pub enum PlayerCommand {
    Play { video_id: String, epoch: u64 },
    TogglePause,
    Seek(i64),
    SetVolume(i64),
    Quit,
}

/// Owns the mpv child process and its IPC socket. One fresh mpv is spawned per
/// track: it exits on its own at EOF, so no idle process is left behind.
pub struct Player {
    tx: Sender<PlayerCommand>,
    handle: Option<thread::JoinHandle<()>>,
}

impl Player {
    pub fn spawn(tx: Sender<Message>) -> Self {
        let (command_tx, command_rx) = mpsc::channel();
        let handle = thread::spawn(move || manager(tx, command_rx));
        Self {
            tx: command_tx,
            handle: Some(handle),
        }
    }

    pub fn play(&self, video_id: &str, epoch: u64) {
        let _ = self.tx.send(PlayerCommand::Play {
            video_id: video_id.to_string(),
            epoch,
        });
    }

    pub fn toggle_pause(&self) {
        let _ = self.tx.send(PlayerCommand::TogglePause);
    }

    pub fn seek(&self, seconds: i64) {
        let _ = self.tx.send(PlayerCommand::Seek(seconds));
    }

    pub fn set_volume(&self, volume: i64) {
        let _ = self.tx.send(PlayerCommand::SetVolume(volume));
    }

    pub fn shutdown(&mut self) {
        let _ = self.tx.send(PlayerCommand::Quit);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

struct Mpv {
    child: Child,
    writer: UnixStream,
    socket_path: PathBuf,
}

fn manager(tx: Sender<Message>, rx: Receiver<PlayerCommand>) {
    let generation = Arc::new(AtomicU64::new(0));
    let mut mpv: Option<Mpv> = None;
    let mut volume: i64 = 100;

    while let Ok(command) = rx.recv() {
        match command {
            PlayerCommand::Play { video_id, epoch } => {
                // Invalidate the old reader before killing its process, so its
                // dying end-file events cannot leak into the new track.
                let gen = generation.fetch_add(1, Ordering::SeqCst) + 1;
                stop_mpv(&mut mpv);

                match start_mpv(gen, epoch, generation.clone(), tx.clone(), &video_id) {
                    Ok(mut new_mpv) => {
                        let _ = send_command(
                            &mut new_mpv.writer,
                            json!({ "command": ["set_property", "volume", volume] }),
                        );
                        mpv = Some(new_mpv);
                    }
                    Err(error) => {
                        let _ = tx.send(Message::Player(PlayerEvent {
                            epoch,
                            kind: PlayerEventKind::Failed(error),
                        }));
                    }
                }
            }
            PlayerCommand::TogglePause => {
                if let Some(mpv) = &mut mpv {
                    let _ = send_command(&mut mpv.writer, json!({ "command": ["cycle", "pause"] }));
                }
            }
            PlayerCommand::Seek(seconds) => {
                if let Some(mpv) = &mut mpv {
                    let _ = send_command(
                        &mut mpv.writer,
                        json!({ "command": ["seek", seconds, "relative"] }),
                    );
                }
            }
            PlayerCommand::SetVolume(new_volume) => {
                volume = new_volume.clamp(0, 130);
                if let Some(mpv) = &mut mpv {
                    let _ = send_command(
                        &mut mpv.writer,
                        json!({ "command": ["set_property", "volume", volume] }),
                    );
                }
            }
            PlayerCommand::Quit => {
                generation.fetch_add(1, Ordering::SeqCst);
                stop_mpv(&mut mpv);
                break;
            }
        }
    }

    stop_mpv(&mut mpv);
}

fn start_mpv(
    generation: u64,
    epoch: u64,
    current_generation: Arc<AtomicU64>,
    tx: Sender<Message>,
    video_id: &str,
) -> Result<Mpv, String> {
    let socket_path = socket_path(generation);
    let _ = std::fs::remove_file(&socket_path);

    let mut command = Command::new("mpv");
    command
        .arg("--no-config")
        .arg("--no-video")
        .arg("--audio-display=no")
        .arg("--terminal=no")
        .arg("--really-quiet")
        .arg("--force-window=no")
        .arg("--ytdl-format=bestaudio/best")
        .arg("--audio-client-name=audiotube")
        .arg(format!("--input-ipc-server={}", socket_path.display()));

    // Escape hatch for debugging, e.g. AUDIOTUBE_MPV_ARGS="--ao=null".
    if let Ok(extra) = env::var("AUDIOTUBE_MPV_ARGS") {
        command.args(extra.split_whitespace());
    }

    command
        .arg(format!("https://www.youtube.com/watch?v={video_id}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    let mut child = command
        .spawn()
        .map_err(|e| format!("could not start mpv: {e}"))?;

    // mpv creates the IPC socket during startup. Wait for it, but fail fast if
    // the process died (for example because of a bad command-line option).
    let deadline = Instant::now() + Duration::from_secs(5);
    let stream = loop {
        match UnixStream::connect(&socket_path) {
            Ok(stream) => break stream,
            Err(_) => {
                if let Ok(Some(status)) = child.try_wait() {
                    let _ = std::fs::remove_file(&socket_path);
                    return Err(format!("mpv exited during startup ({status})"));
                }
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = std::fs::remove_file(&socket_path);
                    return Err("mpv did not start within 5 seconds".to_string());
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
    };

    let mut writer = stream
        .try_clone()
        .map_err(|e| format!("could not set up mpv IPC: {e}"))?;

    for (id, property) in [(1, "pause"), (2, "time-pos"), (3, "duration"), (4, "volume")] {
        let _ = send_command(
            &mut writer,
            json!({ "command": ["observe_property", id, property] }),
        );
    }

    spawn_reader(stream, generation, epoch, current_generation, tx);

    Ok(Mpv {
        child,
        writer,
        socket_path,
    })
}

fn spawn_reader(
    stream: UnixStream,
    generation: u64,
    epoch: u64,
    current_generation: Arc<AtomicU64>,
    tx: Sender<Message>,
) {
    thread::spawn(move || {
        let reader = BufReader::new(stream);
        let mut duration = 0.0_f64;
        let mut position = 0.0_f64;
        let mut last_sent_position = -1.0_f64;
        let mut last_sent_duration = -1.0_f64;

        for line in reader.lines() {
            let Ok(line) = line else { break };
            if current_generation.load(Ordering::SeqCst) != generation {
                break;
            }

            let Ok(value) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let Some(event) = value.get("event").and_then(Value::as_str) else {
                continue;
            };

            let mut events: Vec<PlayerEventKind> = Vec::new();
            match event {
                "file-loaded" => events.push(PlayerEventKind::Loaded),
                "property-change" => {
                    let name = value.get("name").and_then(Value::as_str).unwrap_or("");
                    let data = value.get("data");
                    match name {
                        "pause" => {
                            if let Some(paused) = data.and_then(Value::as_bool) {
                                events.push(PlayerEventKind::Paused(paused));
                            }
                        }
                        "volume" => {
                            if let Some(volume) = data.and_then(Value::as_f64) {
                                events.push(PlayerEventKind::Volume(volume));
                            }
                        }
                        "time-pos" => {
                            if let Some(pos) = data.and_then(Value::as_f64) {
                                position = pos;
                                // mpv reports time-pos ~20 times a second; a
                                // coarser stream is plenty for a progress bar.
                                if (position - last_sent_position).abs() >= 0.2 {
                                    last_sent_position = position;
                                    events.push(PlayerEventKind::Progress { position, duration });
                                }
                            }
                        }
                        "duration" => {
                            if let Some(dur) = data.and_then(Value::as_f64) {
                                duration = dur;
                                if (duration - last_sent_duration).abs() > 0.01 {
                                    last_sent_duration = duration;
                                    last_sent_position = position;
                                    events.push(PlayerEventKind::Progress { position, duration });
                                }
                            }
                        }
                        _ => {}
                    }
                }
                "end-file" => {
                    let reason = value.get("reason").and_then(Value::as_str).unwrap_or("");
                    match reason {
                        "eof" => events.push(PlayerEventKind::Eof),
                        "error" => {
                            let message = value
                                .get("file_error")
                                .or_else(|| value.get("error"))
                                .and_then(Value::as_str)
                                .map(clean_error)
                                .unwrap_or_else(|| "mpv could not play this track".to_string());
                            events.push(PlayerEventKind::Failed(message));
                        }
                        // "stop" and "quit" are caused by us replacing the
                        // process, not by the track ending.
                        _ => {}
                    }
                }
                _ => {}
            }

            for kind in events {
                if tx
                    .send(Message::Player(PlayerEvent { epoch, kind }))
                    .is_err()
                {
                    return;
                }
            }
        }
    });
}

fn send_command(writer: &mut UnixStream, command: Value) -> std::io::Result<()> {
    let mut payload = command.to_string();
    payload.push('\n');
    writer.write_all(payload.as_bytes())?;
    writer.flush()
}

fn stop_mpv(mpv: &mut Option<Mpv>) {
    if let Some(mut running) = mpv.take() {
        let _ = running.child.kill();
        let _ = running.child.wait();
        let _ = std::fs::remove_file(&running.socket_path);
    }
}

fn socket_path(generation: u64) -> PathBuf {
    let dir = env::temp_dir().join(format!("audiotube-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("mpv-{generation}.sock"))
}

fn clean_error(error: &str) -> String {
    let line = error
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or(error)
        .trim();
    let line = line.strip_prefix("ERROR: ").unwrap_or(line);
    let line: String = line
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();

    let mut chars = line.chars();
    let truncated: String = chars.by_ref().take(180).collect();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}
