# AudioTube

> A tiny, audio-only YouTube client for the terminal. Search, browse thumbnails and listen — without a browser, video decoding or an Electron runtime.

![AudioTube Screenshot](https://raw.githubusercontent.com/audiotube/audiotube/main/screenshot.png?raw=true)

## Table of Contents

- [Features](#features)
- [Installation](#installation)
  - [From Pre-built Binaries](#from-pre-built-binaries)
  - [Building from Source](#building-from-source)
  - [Uninstallation](#uninstallation)
- [Dependencies](#dependencies)
- [Usage](#usage)
- [Keyboard Shortcuts](#keyboard-shortcuts)
- [Troubleshooting](#troubleshooting)
- [Development](#development)
- [Project Structure](#project-structure)
- [License](#license)

---

## Features

- **Terminal-based YouTube client** - Audio-only playback, no video decoding
- **Lightweight** - Binary ~2.5 MB, minimal runtime dependencies
- **Thumbnail display** - Supports Kitty, WezTerm, Sixel, iTerm2, Ghostty, foot, and falls back to colored Unicode half-blocks
- **Fast search** - Uses yt-dlp's flat playlist mode for metadata-only queries
- **Smart playback** - Automatic next-track continuation when current track ends
- **No async runtime** - Simple TUI architecture using ratatui + crossterm

---

## Installation

### From Pre-built Binaries

Download the latest release from the [GitHub Releases](https://github.com/audiotube/audiotube/releases) page:

```bash
# Linux x86_64
wget https://github.com/audiotube/audiotube/releases/latest/download/audiotube-x86_64-unknown-linux-gnu.tar.gz
tar -xzf audiotube-x86_64-unknown-linux-gnu.tar.gz
sudo mv audiotube /usr/local/bin/

# macOS (Intel/Apple Silicon)
wget https://github.com/audiotube/audiotube/releases/latest/download/audiotube-x86_64-apple-darwin.tar.gz
tar -xzf audiotube-x86_64-apple-darwin.tar.gz
sudo mv audiotube /usr/local/bin/
```

### Building from Source

#### Prerequisites

Before building, install the following:

| Requirement | Version | Purpose |
|-------------|---------|---------|
| **Rust** | 1.86+ | Compiler for building from source |
| **yt-dlp** | latest | YouTube metadata extraction |
| **mpv** | latest | Audio playback backend |

#### Install Rust

If you don't have Rust installed:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env
```

Verify installation:

```bash
rustc --version  # Should show 1.86 or later
cargo --version
```

#### Install System Dependencies

**Debian/Ubuntu:**
```bash
sudo apt update
sudo apt install -y mpv yt-dlp
```

**Fedora:**
```bash
sudo dnf install -y mpv yt-dlp
```

**Arch Linux:**
```bash
sudo pacman -S --needed mpv yt-dlp
```

**macOS (using Homebrew):**
```bash
brew install mpv yt-dlp
```

#### Build the Project

```bash
# Clone the repository
git clone https://github.com/audiotube/audiotube.git
cd audiotube

# Build in release mode (optimized)
cargo build --release

# Install to a local bin directory
install -m755 target/release/audiotube ~/.local/bin/audiotube

# Or install system-wide
sudo install -m755 target/release/audiotube /usr/local/bin/audiotube
```

#### Build Options

The project is configured with these release optimizations:

| Setting | Purpose |
|---------|---------|
| `opt-level = "z"` | Optimize for binary size |
| `lto = true` | Link-time optimization |
| `codegen-units = 1` | Better optimization, slower build |
| `panic = "abort"` | Smaller binary, no unwinding |
| `strip = true` | Remove debug symbols |

For faster development builds, use:

```bash
cargo build  # Debug build (faster iteration)
```

### Uninstallation

**If installed via package manager or pre-built binary:**

```bash
# Remove binary
rm ~/.local/bin/audiotube
# or
rm /usr/local/bin/audiotube

# Remove any configuration files (if created)
rm -rf ~/.config/audiotube
```

**If built from source:**

```bash
# If you installed to ~/.local/bin
rm ~/.local/bin/audiotube

# Clean build artifacts
cargo clean
```

---

## Dependencies

### Required External Tools

| Tool | Purpose | Install Command |
|------|---------|-----------------|
| `yt-dlp` | YouTube metadata extraction | See [yt-dlp docs](https://github.com/yt-dlp/yt-dlp#installation) |
| `mpv` | Audio playback | See [mpv installation](https://mpv.io/installation/) |

### Runtime Requirements

- **UTF-8 terminal** - Required for proper text display
- **Truecolor support (recommended)** - For half-block thumbnails
- **Network access** - For YouTube API and video streaming
- **Audio output device** - For actual playback

### Supported Terminals

| Terminal | Thumbnail Support | Notes |
|----------|------------------|-------|
| Kitty | ✓ Graphics protocol | Full resolution images |
| WezTerm | ✓ Graphics protocol | Full resolution images |
| Ghostty | ✓ Graphics protocol | Modern sixel support |
| foot | ✓ Sixel | Via sixel |
| iTerm2 | ✓ Graphics protocol | macOS only |
| Most others | ✓ Half-blocks | Colored Unicode blocks |

---

## Usage

### Running AudioTube

```bash
audiotube
```

Type a search query and press **Enter** to search YouTube. Browse results with the list and press **Enter** to play.

### Quick Start

1. Launch: `audiotube`
2. Type your search (e.g., "lofi hip hop")
3. Press `Enter` to search
4. Use `↑`↓ to navigate results
5. Press `Enter` to play selected track
6. Use `Space` to pause/resume
7. Press `q` or `Ctrl+C` to quit

---

## Keyboard Shortcuts

### Global Shortcuts

| Key | Action |
|-----|--------|
| `Enter` | In search box: start search. In list: play selected |
| `Esc` | Leave list / clear empty search |
| `Ctrl+C` | Quit |
| `Ctrl+U` | Clear search box |
| `/` | Focus search box |
| `Tab` / `Down` | Move to results list |

### List Navigation

| Key | Action |
|-----|--------|
| `↑` / `k` | Move selection up |
| `↓` / `j` | Move selection down |
| `PgUp` | Move up 5 results |
| `PgDn` | Move down 5 results |
| `g` | Jump to first result |
| `G` | Jump to last result |

### Playback Controls

| Key | Action |
|-----|--------|
| `Space` | Pause / resume |
| `n` | Next track |
| `p` | Previous track |
| `←` / `h` | Seek backward 5 seconds |
| `→` / `l` | Seek forward 5 seconds |
| `+` / `=` | Volume up |
| `-` | Volume down |
| `q` | Quit (only when browsing results) |

---

## Troubleshooting

### Common Issues

#### "audiotube: missing required tool(s): yt-dlp, mpv"

**Solution:** Install both `yt-dlp` and `mpv` in your PATH.

```bash
# Verify installation
which yt-dlp
which mpv

yt-dlp --version
mpv --version
```

#### "could not initialize the terminal"

**Solution:** You're likely not in a proper terminal. Try running from a real terminal emulator, not an SSH session or IDE embedded terminal.

#### "mpv did not start within 5 seconds"

**Solution:** This usually means mpv couldn't find a YouTube stream. This can happen if:
- YouTube is blocking the request
- Your network is blocking access
- yt-dlp needs an update: `yt-dlp -U`

#### Thumbnails not displaying correctly

**Solution:** AudioTube automatically detects terminal graphics protocols. If you're in tmux or experiencing issues:
- Try running directly in your terminal
- Use `foot` or another sixel terminal
- Fall back to half-block mode (automatic)

#### No audio output

**Solution:** Run mpv directly to test audio:

```bash
mpv --no-video "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
```

If mpv works but AudioTube doesn't, check your audio configuration.

#### Debug without audio hardware

```bash
AUDIOTUBE_MPV_ARGS="--ao=null" audiotube
```

### Getting Help

1. Check the [GitHub Issues](https://github.com/audiotube/audiotube/issues) page
2. Search existing issues with keywords like "mpv" or "yt-dlp"
3. Create a new issue including:
   - Your OS and terminal
   - Error message
   - Output of `audiotube --version` (if available)

---

## Development

### Building for Development

```bash
# Clone and enter directory
git clone https://github.com/audiotube/audiotube.git
cd audiotube

# Build debug version (faster iteration)
cargo build

# Run directly
./target/debug/audiotube

# Run with debug logging (if added)
RUST_LOG=debug ./target/debug/audiotube
```

### Running Tests

```bash
cargo test
```

### Code Formatting

```bash
# Format code
cargo fmt

# Check formatting
cargo fmt --check
```

### Linting

```bash
cargo clippy --all-targets --all-features -- -D warnings
```

### Cross-compilation

AudioTube uses only Rust standard library + well-maintained crates, making cross-compilation straightforward:

```bash
# Install cross-compilation target
rustup target add x86_64-unknown-linux-musl

# Build statically linked binary
cargo build --release --target x86_64-unknown-linux-musl
```

---

## Project Structure

```
audiotube/
├── Cargo.toml          # Project configuration & dependencies
├── Cargo.lock          # Locked dependency versions
├── README.md           # Project readme
├── src/
│   ├── main.rs         # Application entry point
│   ├── app.rs          # Main application state & logic
│   ├── ui.rs           # TUI rendering code
│   ├── player.rs       # mpv process management
│   ├── search.rs       # YouTube search via yt-dlp
│   ├── thumbnails.rs   # Thumbnail download & caching
│   └── message.rs      # Internal message types
└── target/             # Build artifacts (gitignored)
```

### Key Components

| Module | Responsibility |
|--------|----------------|
| `main.rs` | Entry point, dependency checking, main event loop |
| `app.rs` | Application state, keyboard handling, playback logic |
| `player.rs` | Spawns and controls mpv process via JSON IPC |
| `search.rs` | Queries YouTube via yt-dlp flat playlist mode |
| `thumbnails.rs` | Background thumbnail download worker |
| `ui.rs` | Renders the TUI interface |

### Architecture Highlights

- **Single-threaded TUI** - No async runtime, simple event loop
- **One mpv per track** - mpv exits at EOF, no idle processes
- **Background workers** - Search and thumbnail workers run in separate threads
- **IPC communication** - mpv controlled via Unix socket JSON IPC

---

## License

This project is licensed under the MIT License.

**Important:** AudioTube is a client for YouTube's services. Please:

1. Respect [YouTube's Terms of Service](https://www.youtube.com/t/terms)
2. Use this tool only for content you have rights to access
3. Support content creators by listening legally

---

## Acknowledgments

- [ratatui](https://ratatui.rs/) - Terminal user interface library
- [ratatui-image](https://github.com/ratatui/ratatui-image) - Image rendering for TUI
- [yt-dlp](https://github.com/yt-dlp/yt-dlp) - Download and metadata extraction
- [mpv](https://mpv.io/) - Media player backend

---

*Made with ❤️ for the terminal enthusiasts*