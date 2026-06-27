# AI Service Repository (MCP Forge)

A unified, cross-platform hub to discover, deploy, and manage Model Context Protocol (MCP) tools for your local AI agents (Claude, Cursor, Codex, Gemini, etc.).

![License](https://img.shields.io/badge/License-MIT-blue.svg)
![Rust](https://img.shields.io/badge/Rust-1.75+-orange.svg)
![Next.js](https://img.shields.io/badge/Next.js-14+-black.svg)

## 🌟 What is this?

**AI Service Repository** is a standalone, single-executable application built with Rust and Next.js that serves as the ultimate control center for your AI workflows. It allows you to:

1. **Marketplace Integration**: Browse and install tools directly from the official MCP registry and GitHub.
2. **Unified Runtime**: Deploy and manage lifecycle events (start, stop, delete, restart) for local and remote MCP instances.
3. **Environment Checks**: Ensure you have the required toolchains (Node.js, Python, Git, Docker) installed before running an MCP tool.
4. **Agent Connectors**: Native one-click connections to Claude, Cursor, Codex, Gemini, OpenAI, and more.
5. **No Dependencies**: Because the Next.js console is embedded inside the Rust backend, you get a **single standalone executable** that runs without needing to install Node.js or PM2!

## ✨ Key Features

- 🚀 **Single Executable Deployment**: Download one file, double-click, and the web UI opens automatically in your browser.
- 📦 **Multi-Protocol Support**: Seamlessly integrate with standard HTTP APIs, gRPC, and all flavors of MCP (Stdio, SSE, Streamable HTTP).
- 🧩 **Zero-Configuration Skill Sync**: Automatically pull schemas and tool descriptions from MCP servers.
- 🌐 **Managed & External Runtimes**: Bring your own running MCP endpoints or let our built-in Runner spawn and manage local subprocesses for you.

## 🛠️ Getting Started

### Prerequisites

If you want to build from source, you will need:
- [Rust & Cargo](https://rustup.rs/)
- [Node.js](https://nodejs.org/) (for building the Next.js console)

### Compilation

Because the Next.js frontend is embedded into the Rust backend via `rust-embed`, you must build the frontend first.

```bash
# 1. Build the static frontend
cd console
npm install
npm run build

# 2. Compile the Rust standalone backend
cd ../server
cargo build --release
```

Your final, standalone executable will be located at:
- **Windows**: `server/target/release/ai-service-repository-server.exe`
- **Mac/Linux**: `server/target/release/ai-service-repository-server`

Just copy this single file anywhere and run it!

### Cross-Compilation

To build executables for multiple operating systems from a single machine, we recommend using [cross](https://github.com/cross-rs/cross):

```bash
cargo install cross

# Build for Windows (x86_64)
cross build --target x86_64-pc-windows-gnu --release

# Build for Mac (Apple Silicon)
cross build --target aarch64-apple-darwin --release

# Build for Linux (x86_64)
cross build --target x86_64-unknown-linux-gnu --release
```

## 📖 Architecture

The platform consists of three main crates:
- `core`: Shared domain models and protocols.
- `server`: The main Axum web server and embedded Next.js UI, managing the database and APIs.
- `runner`: A lightweight background process manager for managing local subprocess lifecycles.

For deep technical insights, see our [Architecture Documentation](docs/ai-service-repository-architecture.md).

## 🤝 Contributing

Contributions, issues, and feature requests are welcome! Feel free to check the [issues page](https://github.com/your-username/ai-service-repository/issues).

## 📝 License

This project is licensed under the MIT License - see the LICENSE file for details.
