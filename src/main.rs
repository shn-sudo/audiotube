mod app;
mod message;
mod player;
mod search;
mod thumbnails;
mod ui;

use std::io::stdout;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use ratatui::crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind,
};
use ratatui::crossterm::execute;
use ratatui::DefaultTerminal;
use ratatui_image::picker::Picker;

use app::App;
use message::Message;
use player::Player;

fn main() {
    if let Err(error) = check_dependencies() {
        eprintln!("audiotube: {error}");
        eprintln!();
        eprintln!("audiotube needs both tools in PATH:");
        eprintln!("  yt-dlp  https://github.com/yt-dlp/yt-dlp#installation");
        eprintln!("  mpv     https://mpv.io/installation/");
        std::process::exit(1);
    }

    // Query the terminal for a graphics protocol before entering the alternate
    // screen. If the query fails (or the terminal is not a TTY), halfblocks
    // still give us colored thumbnails everywhere.
    let picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());

    let terminal = match ratatui::try_init() {
        Ok(terminal) => terminal,
        Err(error) => {
            eprintln!("audiotube: could not initialize the terminal: {error}");
            std::process::exit(1);
        }
    };

    let _ = execute!(stdout(), EnableBracketedPaste);
    let result = run(terminal, picker);
    let _ = execute!(stdout(), DisableBracketedPaste);
    ratatui::restore();

    if let Err(error) = result {
        eprintln!("audiotube: {error}");
        std::process::exit(1);
    }
}

fn run(mut terminal: DefaultTerminal, picker: Picker) -> std::io::Result<()> {
    let (tx, rx) = mpsc::channel::<Message>();

    // Terminal events are read on their own thread so the main loop can wait
    // for input, search results, thumbnails and player events in one place.
    {
        let tx = tx.clone();
        std::thread::spawn(move || loop {
            match event::read() {
                Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => {
                    if tx.send(Message::Key(key)).is_err() {
                        break;
                    }
                }
                Ok(Event::Paste(text)) => {
                    if tx.send(Message::Paste(text)).is_err() {
                        break;
                    }
                }
                Ok(Event::Resize(_, _)) => {
                    if tx.send(Message::Redraw).is_err() {
                        break;
                    }
                }
                Ok(_) => {}
                Err(_) => break,
            }
        });
    }

    let player = Player::spawn(tx.clone());
    let mut app = App::new(picker, tx, player);

    loop {
        if app.should_quit {
            break;
        }

        if app.needs_redraw {
            app.needs_redraw = false;
            terminal.draw(|frame| ui::draw(frame, &mut app))?;
        }

        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(message) => app.handle(message),
            Err(mpsc::RecvTimeoutError::Timeout) => app.tick(),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    app.shutdown();
    Ok(())
}

fn check_dependencies() -> Result<(), String> {
    let mut missing = Vec::new();

    for (tool, argument) in [("yt-dlp", "--version"), ("mpv", "--version")] {
        let found = Command::new(tool)
            .arg(argument)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());

        if !found {
            missing.push(tool);
        }
    }

    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("missing required tool(s): {}", missing.join(", ")))
    }
}
