# Development Documentation

This guide is for open-source developers who want to contribute to or maintain AudioTube.

## Table of Contents

- [Getting Started](#getting-started)
- [Development Environment Setup](#development-environment-setup)
- [Building the Project](#building-the-project)
- [Code Structure](#code-structure)
- [Architecture Overview](#architecture-overview)
- [Contributing](#contributing)
- [Testing](#testing)
- [Code Style & Linting](#code-style--linting)
- [Release Process](#release-process)
- [Project Configuration](#project-configuration)
- [Frequently Asked Questions](#frequently-asked-questions)

---

## Getting Started

### Prerequisites

| Requirement | Version | Check |
|-------------|---------|-------|
| **Rust** | 1.86+ | `rustc --version` |
| **Cargo** | 1.86+ | `cargo --version` |
| **yt-dlp** | latest | `yt-dlp --version` |
| **mpv** | latest | `mpv --version` |
| **Git** | 2.30+ | `git --version` |

### Quick Setup

```bash
# Clone the repository
git clone https://github.com/audiotube/audiotube.git
cd audiotube

# Verify Rust version
rustc --version  # Should be 1.86 or later

# Check dependencies
which yt-dlp mpv
```

---

## Development Environment Setup

### Installing Rust

If you don't have Rust installed:

```bash
# Using rustup (recommended)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env

# Verify
rustc --version  # Should show 1.86+
cargo --version
```

**Note:** AudioTube requires Rust 1.86+ due to the `rust-version` field in Cargo.toml.

### Installing System Dependencies

The exact commands vary by distribution:

#### Debian/Ubuntu

```bash
sudo apt update
sudo apt install -y \
    mpv \
    yt-dlp \
    pkg-config \
    libssl-dev \
    build-essential
```

#### Fedora

```bash
sudo dnf install -y \
    mpv \
    yt-dlp \
    openssl-devel \
    pkg-config
```

#### Arch Linux

```bash
sudo pacman -S --needed \
    mpv \
    yt-dlp \
    openssl \
    pkg-config
```

#### macOS (Homebrew)

```bash
brew install \
    mpv \
    yt-dlp \
    openssl@3
```

#### Windows (WSL recommended)

AudioTube is primarily designed for Linux/macOS. For Windows, use WSL2:

```bash
# In WSL2
sudo apt install -y mpv yt-dlp
```

---

## Building the Project

### Normal Development Build

```bash
# Build debug version (fastest iteration)
cargo build

# Run directly
./target/debug/audiotube

# Build with all warnings as errors
cargo build --all-targets --all-features -- -D warnings
```

### Release Build

```bash
# Optimized release build
cargo build --release

# Install locally
install -m755 target/release/audiotube ~/.local/bin/audiotube
```

### Build Artifacts

```bash
# Clean build artifacts
cargo clean

# Clean and rebuild
cargo clean && cargo build --release
```

### Cross-Compilation

```bash
# Add target
rustup target add x86_64-unknown-linux-musl

# Build statically linked binary
cargo build --release --target x86_64-unknown-linux-musl

# Strip symbols for smaller binary
strip target/x86_64-unknown-linux-musl/release/audiotube
```

### Build Output Size

Compare build configurations:

```bash
# Debug build (larger)
cargo build
ls -lh target/debug/audiotube

# Release build (smaller, ~2.5 MB)
cargo build --release
ls -lh target/release/audiotube
```

---

## Code Structure

```
audiotube/
├── Cargo.toml              # Project manifest & dependencies
├── Cargo.lock              # Locked dependency versions
├── README.md               # User documentation
├── DEVELOPMENT.md          # This file
├── LICENSE                 # MIT License
├── CHANGELOG.md            # Release notes (create as needed)
├── src/
│   ├── main.rs             # Application entry point
│   ├── app.rs              # Main application state & logic
│   ├── ui.rs               # Terminal UI rendering (ratatui)
│   ├── player.rs           # mpv process management & IPC
│   ├── search.rs           # YouTube search via yt-dlp
│   ├── thumbnails.rs       # Thumbnail download & caching
│   └── message.rs          # Internal message types (channel-based)
└── tests/                  # Integration tests (create as needed)
```

### Module Responsibilities

| Module | Purpose |
|--------|---------|
| `main.rs` | Entry point, dependency checking, main event loop, terminal setup |
| `app.rs` | Application state machine, keyboard handling, playback coordination |
| `ui.rs` | TUI rendering, layout calculations, widget drawing |
| `player.rs` | mpv child process management, JSON IPC, playback control |
| `search.rs` | yt-dlp subprocess execution, JSON parsing, video metadata |
| `thumbnails.rs` | Background thumbnail download, image decoding, caching |
| `message.rs` | Thread-safe message types for inter-module communication |

---

## Architecture Overview

### Design Principles

1. **Single-threaded TUI** - No async runtime, simple event loop using channels
2. **Zero-copy where possible** - Images decoded once, referenced by ID
3. **Process-isolated mpv** - One fresh mpv per track, exits at EOF
4. **Background workers** - Search and thumbnails in separate threads
5. **Stateless IPC** - mpv controlled via JSON commands over Unix socket

### Event Flow

```
┌─────────────┐     ┌─────────────┐     ┌──────────────┐
│  Terminal   │────▶│  Event Loop │────▶│     App      │
│   Events    │     │   (main.rs) │     │   (app.rs)   │
└─────────────┘     └─────┬───────┘     └──────┬───────┘
                          │                    │
                          │ Search Request     │ Playback Request
                          ▼                    ▼
                 ┌─────────────────┐  ┌─────────────────┐
                 │  Search Worker  │  │   Player Mgr    │
                 │  (thread spawned│  │   (player.rs)   │
                 │   in app.rs)    │  │                 │
                 └────────┬────────┘  └───────┬─────────┘
                          │                    │
                          │ yt-dlp JSON output │ mpv IPC commands
                          ▼                    ▼
                 ┌─────────────────┐  ┌─────────────────┐
                 │ yt-dlp process  │  │     mpv         │
                 └─────────────────┘  └─────────────────┘
```

### Thread Model

| Thread | Role | Communication |
|--------|------|---------------|
| Main Thread | Event loop, UI rendering | Channels (mpsc) |
| Input Thread | Terminal event reading | Message::Key, Message::Paste |
| Search Thread | yt-dlp subprocess | Message::SearchDone |
| Thumbnail Thread | HTTP image fetch | Message::ThumbDone |
| Player Thread | mpv IPC handling | Message::Player events |

---

## Contributing

### How to Contribute

1. **Find an Issue**
   - Look at [GitHub Issues](https://github.com/audiotube/audiotube/issues)
   - Comment "I'll work on this" to avoid duplicate work

2. **Fork & Branch**
   ```bash
   git checkout -b feature/your-feature-name
   ```

3. **Make Changes**
   - Follow existing code style
   - Write tests for new functionality
   - Update documentation if needed

4. **Submit Pull Request**
   - Push to your fork
   - Create PR with clear description
   - Request review from maintainers

### Pull Request Guidelines

#### Before Submitting

- [ ] Code compiles: `cargo build`
- [ ] Tests pass: `cargo test`
- [ ] Clippy clean: `cargo clippy -- -D warnings`
- [ ] Formatted: `cargo fmt`
- [ ] Documentation updated (if applicable)

#### PR Description

Include:
- **What** changed
- **Why** the change was needed
- **How** to test the change
- **Any breaking changes** (if applicable)

Example:

```
## Summary
Adds keyboard shortcut for volume reset to 100%

## Motivation
Users have requested a quick way to reset volume without
multiple presses of '-'.

## Changes
- Added '0' key to set volume to 100%

## Testing
Press '0' while playing - volume should jump to 100%
```

### Issue Reporting

When creating an issue, include:

1. **Description** - Clear explanation of the problem
2. **Steps to Reproduce** - Exact steps to trigger the bug
3. **Expected Behavior** - What should happen
4. **Actual Behavior** - What actually happens
5. **Environment**:
   - OS and version
   - Terminal and version
   - AudioTube version (or commit hash)
   - yt-dlp and mpv versions

---

## Testing

### Running Tests

```bash
# Run all tests
cargo test

# Run specific test file
cargo test search

# Run specific test function
cargo test parses_flat_search_entries

# Run tests with output
cargo test -- --nocapture
```

### Writing Tests

#### Unit Tests

Add tests in the same file as the code being tested:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_feature() {
        // Arrange
        let input = "test";
        
        // Act
        let result = function(input);
        
        // Assert
        assert_eq!(result, expected);
    }
}
```

#### Integration Tests

Create tests in the `tests/` directory:

```rust
// tests/integration_test.rs
use audiotube::search;

#[test]
fn test_search_integration() {
    let videos = search::search("test query", 5).unwrap();
    assert!(videos.len() <= 5);
}
```

### Test Coverage Goals

| Module | Target Coverage |
|--------|-----------------|
| `search.rs` | 100% (JSON parsing) |
| `app.rs` | 80% (keyboard handling) |
| `player.rs` | 70% (process management) |
| `thumbnails.rs` | 60% (network code) |

---

## Code Style & Linting

### Format Code

```bash
# Format all Rust files
cargo fmt

# Check formatting
cargo fmt --check
```

### Linting

```bash
# Run clippy with strict warnings
cargo clippy --all-targets --all-features -- -D warnings

# Run clippy with specific checks
cargo clippy -- -W clippy::correctness -W clippy::suspicious -D warnings
```

### Common Lint Rules

- **Correctness**: `cargo clippy -- -D warnings`
- **Suspicious code**: Avoid `unwrap()`, use `?` operator
- **Style**: Follow rustfmt defaults
- **Complexity**: Keep functions small and focused

### Code Review Checklist

- [ ] No `unwrap()` on user-provided input
- [ ] Proper error handling with `?` operator
- [ ] No dead code (clippy warnings)
- [ ] Documentation comments for public items
- [ ] Variable names are descriptive
- [ ] Functions have single responsibility

---

## Release Process

### Version Scheme

AudioTube follows [Semantic Versioning](https://semver.org/):
- **MAJOR**: Breaking changes
- **MINOR**: New features (backward compatible)
- **PATCH**: Bug fixes (backward compatible)

### Preparing a Release

1. **Update Version**
   ```bash
   # In Cargo.toml
   version = "0.2.0"  # Update to new version
   ```

2. **Update Changelog**
   ```bash
   # Create CHANGELOG.md if doesn't exist
   # Add entry for new version
   ```

3. **Test Release Build**
   ```bash
   cargo build --release
   # Verify:
   # - Binary runs correctly
   # - All features work
   # - Size is reasonable
   ```

4. **Tag Release**
   ```bash
   git add Cargo.toml CHANGELOG.md
   git commit -m "Release v0.2.0"
   git tag -a v0.2.0 -m "Release v0.2.0"
   git push origin main --tags
   ```

5. **Build Artifacts**
   ```bash
   # Build for multiple platforms
   cargo build --release --target x86_64-unknown-linux-gnu
   cargo build --release --target x86_64-apple-darwin
   
   # Create release archives
   tar -czf audiotube-x86_64-unknown-linux-gnu.tar.gz \
       -C target/x86_64-unknown-linux-gnu/release audiotube
   ```

6. **Create GitHub Release**
   - Go to Releases page
   - Draft new release
   - Attach build artifacts
   - Copy changelog content

### CI/CD Considerations

This project should have GitHub Actions for:

- `.github/workflows/ci.yml` - Build on push/PR
- `.github/workflows/release.yml` - Build & upload releases

---

## Project Configuration

### Cargo.toml Structure

```toml
[package]
name = "audiotube"
version = "0.1.0"
edition = "2021"
rust-version = "1.86"
description = "A tiny audio-only YouTube client for the terminal"
license = "MIT"

[dependencies]
# Runtime dependencies
image = { version = "0.25", default-features = false, features = ["jpeg", "png"] }
ratatui = { version = "0.30", default-features = false, features = ["crossterm"] }
ratatui-image = { version = "12", default-features = false, features = ["crossterm"] }
rustls = { version = "0.23", default-features = false, features = ["ring"] }
serde_json = "1"
ureq = { version = "3", default-features = false, features = ["rustls-no-provider", "rustls-webpki-roots"] }

[profile.release]
codegen-units = 1      # Better optimization
lto = true             # Link-time optimization
opt-level = "z"        # Optimize for size
panic = "abort"        # Smaller binary
strip = true           # Remove debug symbols
```

### Dependency Management

```bash
# Update dependencies
cargo update

# Check for outdated dependencies
cargo outdated

# Add new dependency
cargo add crate-name --no-default-features

# Remove dependency
cargo remove crate-name
```

---

## Frequently Asked Questions

### Q: Why is the code single-threaded?

**A:** The main process avoids async complexity. Workers run in separate threads only for:
- Search (blocking yt-dlp call)
- Thumbnails (blocking HTTP requests)

This keeps the TUI responsive without async runtime overhead.

### Q: How does thumbnail caching work?

**A:** Thumnails are fetched in a background thread with:
- LRU-style caching (64 items max)
- Request coalescing (no duplicate downloads)
- Protocol encoding cached per terminal size

### Q: Why spawn a new mpv for each track?

**A:** mpv automatically exits at EOF, preventing idle processes. The JSON IPC socket
is re-established for each new track.

### Q: How does the search work?

**A:** Uses `yt-dlp --flat-playlist` which returns metadata only (no video URLs).
This keeps queries fast and cheap.

### Q: Can I add support for other video platforms?

**A:** Yes! The architecture is extensible. You would need to:
1. Create a new search module (e.g., `search_vimeo.rs`)
2. Potentially add a download module for platform-specific formats
3. Update the UI to show source/platform information

### Q: How do I debug issues?

**A:** 
```bash
# Run with debug logging (if added)
RUST_LOG=debug ./target/debug/audiotube

# Test yt-dlp directly
yt-dlp --flat-playlist -J "ytsearch5:test"

# Test mpv IPC
echo '{"command":["get_property","pause"]}' | socat - UNIX-CONNECT:/tmp/mpv-ipc.sock
```

### Q: How do I add a new keyboard shortcut?

**A:** Edit `src/app.rs`:
1. Add handling in `handle_search_key()` or `handle_list_key()`
2. Update the help text in `src/ui.rs::draw_footer()`
3. Add documentation to README.md

### Q: What platforms are supported?

**A:** Currently optimized for:
- Linux (x86_64, aarch64)
- macOS (Intel & Apple Silicon)

Windows support would require:
- Named pipes instead of Unix sockets for mpv IPC
- Different path handling

---

## Getting Help

- **Documentation**: Read this file, README.md
- **Issues**: Search [GitHub Issues](https://github.com/audiotube/audiotube/issues) first
- **Discussions**: Use GitHub Discussions for design questions
- **Pull Requests**: Review existing PRs for code style examples

---

*Happy contributing! 🎉*