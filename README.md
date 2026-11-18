# VibeCast 🎥⚡

> High-performance cloud multistreaming platform control plane and broadcast dashboard.

VibeCast allows creators and streamers to broadcast from a single ingest point (RTMP / WHIP WebRTC) and simultaneously restream to multiple platforms (Twitch, YouTube, Facebook, Custom RTMP) with low latency and real-time destination health monitoring.

---

## 🏗️ Architecture

- **Control Plane (`backend/`)**: Rust (Axum, SQLx, Tokio, AES-256-GCM destination encryption)
- **Media Engine (`media-server/`)**: MediaMTX (RTMP/WHIP ingest with dynamic multi-egress fanout)
- **Broadcaster Dashboard (`frontend/`)**: Next.js 15, React 19, Tailwind CSS, Lucide icons
- **Database (`postgres`)**: PostgreSQL 16 with automated migrations
- **Orchestration**: Docker Compose + automated startup scripts (`run.ps1` / `run.sh`)

---

## 🚀 Quick Start

### Prerequisites
- Docker Desktop / Docker Engine & Docker Compose
- Rust toolchain (optional, for native backend dev)
- Node.js & pnpm (optional, for native frontend dev)

### Environment Setup
Copy the environment template:
```bash
cp .env.example .env
```

### Running with Docker Compose
Run the stack using the runner script:

**Windows (PowerShell):**
```powershell
.\run.ps1
```

**Linux / macOS:**
```bash
chmod +x run.sh
./run.sh
```

Or directly via Docker Compose:
```bash
docker compose up -d
```

---

## 📡 Endpoints & Ports

| Service | Port / Protocol | Description |
|---|---|---|
| Frontend Web App | `http://localhost:3000` | Broadcaster control dashboard |
| Rust API | `http://localhost:8080` | REST API & WebSocket control plane |
| MediaMTX RTMP Ingest | `rtmp://localhost:1935` | Stream ingest endpoint |
| MediaMTX WebRTC (WHIP) | `http://localhost:8889` | WebRTC WHIP / WHEP ingest |
| PostgreSQL | `localhost:5432` | Relational store for users & destinations |

---

## 📄 License
MIT
