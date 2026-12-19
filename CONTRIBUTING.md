# Contributing to AudioTube

Thank you for your interest in contributing to AudioTube! This document provides guidelines and instructions for contributing.

## Table of Contents

- [Code of Conduct](#code-of-conduct)
- [How to Contribute](#how-to-contribute)
- [Development Setup](#development-setup)
- [Pull Request Process](#pull-request-process)
- [Coding Standards](#coding-standards)
- [Testing](#testing)
- [Reporting Issues](#reporting-issues)

---

## Code of Conduct

By participating in this project, you agree to maintain a respectful and inclusive environment. Be constructive, patient, and helpful to fellow contributors.

---

## How to Contribute

### 1. Find Something to Work On

- Browse [open issues](https://github.com/audiotube/audiotube/issues)
- Comment on an issue you'd like to work on
- New features should be discussed first via issues

### 2. Fork and Clone

```bash
git clone https://github.com/YOUR_USERNAME/audiotube.git
cd audiotube
git remote add upstream https://github.com/audiotube/audiotube.git
```

### 3. Create a Branch

```bash
git checkout -b your-branch-name
```

Use descriptive branch names:
- `feature/add-sort-option` for new features
- `fix/pause-bug` for bug fixes
- `docs/update-readme` for documentation

### 4. Make Your Changes

- Write clean, well-documented code
- Add tests for new functionality
- Update documentation if needed

### 5. Push and Create PR

```bash
git push origin your-branch-name
```

Then create a Pull Request on GitHub.

---

## Development Setup

### Prerequisites

See [DEVELOPMENT.md](./DEVELOPMENT.md#development-environment-setup) for detailed setup instructions.

Quick start:

```bash
# Install Rust 1.86+
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install system dependencies (example for Ubuntu)
sudo apt install -y mpv yt-dlp

# Clone and build
git clone https://github.com/audiotube/audiotube.git
cd audiotube
cargo build
```

---

## Pull Request Process

### Before Submitting

1. **Run Tests**
   ```bash
   cargo test
   ```

2. **Check Formatting**
   ```bash
   cargo fmt --check
   cargo fmt
   ```

3. **Lint with Clippy**
   ```bash
   cargo clippy --all-targets --all-features -- -D warnings
   ```

4. **Build Release**
   ```bash
   cargo build --release
   ```

### PR Checklist

- [ ] Target the correct branch (usually `main`)
- [ ] Update documentation if needed
- [ ] Add tests for new functionality
- [ ] All CI checks pass
- [ ] PR description is clear and complete

### Review Process

- All PRs require at least one review from a maintainer
- Reviews typically happen within 24-48 hours
- Be responsive to feedback and make requested changes

---

## Coding Standards

### Rust Style

```rust
// Good: Descriptive variable names
let video_duration = duration.as_secs();

// Good: Pattern matching with meaningful names
match video_result {
    Ok(video) => process_video(video),
    Err(e) => log_error(e),
}

// Avoid: unwrap on potential errors
// Bad:
let value = input.unwrap();

// Good:
let value = input?;  // Propagate error
```

### Error Handling

Always handle errors properly:

```rust
// Good: Use Result with ? operator
pub fn search(query: &str) -> Result<Vec<Video>, Error> {
    let output = Command::new("yt-dlp")
        .args(["--flat-playlist", "-J", query])
        .output()?;  // Propagate error
    
    parse_output(&output.stdout)
}

// Good: Provide meaningful error messages
fn clean_error(stderr: &str) -> String {
    stderr.lines()
        .rev()
        .find(|line| line.contains("ERROR"))
        .unwrap_or("Unknown error")
        .to_string()
}
```

### Documentation

Document public functions:

```rust
/// Search YouTube for videos matching the query.
///
/// # Arguments
/// * `query` - The search term
/// * `limit` - Maximum number of results to return
///
/// # Returns
/// A vector of Video structs on success, or an error message.
///
/// # Example
/// ```
/// let results = search("lofi hip hop", 10)?;
/// ```
pub fn search(query: &str, limit: usize) -> Result<Vec<Video>, String> {
    // ...
}
```

---

## Testing

### Running Tests

```bash
# Run all tests
cargo test

# Run specific test module
cargo test search

# Run with verbose output
cargo test -- --nocapture
```

### Adding Tests

Add unit tests in the same file:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_returns_results() {
        let results = search("test", 5).unwrap();
        assert!(!results.is_empty());
    }
}
```

---

## Reporting Issues

### Before Creating an Issue

- Search existing issues first
- Check documentation
- Try reproducing with the latest codebase

### Issue Template

Create issues with this information:

```
## Description
Clear description of the issue

## Steps to Reproduce
1. ...
2. ...
3. ...

## Expected Behavior
What you expected to happen

## Actual Behavior
What actually happened

## Environment
- OS: [e.g., Ubuntu 22.04]
- Terminal: [e.g., Kitty 0.26.3]
- AudioTube: [commit hash or version]
- yt-dlp: [version]
- mpv: [version]
```

---

## Questions?

Feel free to open an issue or join GitHub Discussions for questions about contributing.