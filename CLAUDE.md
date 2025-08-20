# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

This is a Rust application built using the Pingora framework that implements an IP-based rate-limiting reverse proxy. The proxy uses token bucket rate limiting with per-IP state tracking, allowing configurable requests per second limits.

## Core Architecture

### Key Components

- **RateLimitProxy**: Main proxy struct implementing the `ProxyHttp` trait
  - `upstream`: Target backend server address
  - `limiters`: Concurrent HashMap (`DashMap`) storing per-IP rate limiters
  - `quota`: Rate limit configuration (requests per second)

- **Rate Limiting Strategy**: 
  - Uses governor crate's token bucket algorithm
  - Per-IP rate limiting with concurrent state management
  - Returns HTTP 429 (Too Many Requests) when limits exceeded

### Request Flow

1. Client request arrives at proxy (port 80)
2. `request_filter()` extracts client IP and checks rate limit
3. If within limits: request continues to `upstream_peer()` 
4. If exceeded: returns 429 response and terminates request
5. Successful requests are proxied to the configured upstream server

## Development Commands

### Build and Run
```bash
# Check for compilation errors
cargo check

# Build the project
cargo build

# Run in development mode
cargo run

# Build optimized release version
cargo build --release
```

### Testing
```bash
# Run all tests
cargo test

# Run tests with verbose output
cargo test -- --nocapture

# Run specific test
cargo test <test_name>
```

### Code Quality
```bash
# Format code
cargo fmt

# Run clippy linter
cargo clippy

# Run clippy with all targets
cargo clippy --all-targets
```

## Configuration

The application is currently configured with hardcoded values in `main()`:
- **Upstream server**: `127.0.0.1:8080`
- **Rate limit**: 5 requests per second per IP
- **Listen port**: 80 (requires root/sudo)

## Dependencies

- **pingora**: CloudFlare's async HTTP proxy framework
- **tokio**: Async runtime (full features enabled)
- **dashmap**: Concurrent HashMap for thread-safe per-IP state
- **governor**: Token bucket rate limiting algorithm

## Known Issues

The current code has compilation errors that need to be addressed:
1. Missing `async-trait` crate dependency for `#[async_trait]` macro
2. Incorrect lifetime parameters in trait implementation methods
3. Client IP extraction method needs correction
4. HTTP response construction API usage needs updating
5. Address parsing for upstream peer creation needs type annotation

## Development Notes

- The proxy listens on port 80, which requires root privileges on Unix systems
- Rate limiting state is stored in memory and will reset on application restart
- The application uses Pingora's async architecture with tokio runtime
- Chinese comments are present in the source code