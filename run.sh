#!/usr/bin/env bash
# ==========================================================
#   VibeCast | Cloud Multistreaming Platform Runner (Bash)
# ==========================================================

set -euo pipefail

CYAN='\033[0;36m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
GRAY='\033[0;90m'
NC='\033[0m' # No Color

echo -e "\n${CYAN}==========================================================${NC}"
echo -e "${CYAN}   VibeCast | Cloud Multistreaming Platform Runner       ${NC}"
echo -e "${CYAN}==========================================================${NC}\n"

# Handle flags
ACTION="${1:-up}"

if [ "$ACTION" == "down" ] || [ "$ACTION" == "--down" ]; then
    echo -e "${YELLOW}[+] Stopping all VibeCast services...${NC}"
    docker compose down
    echo -e "${GREEN}[✓] All services stopped.${NC}"
    exit 0
fi

if [ "$ACTION" == "logs" ] || [ "$ACTION" == "--logs" ]; then
    docker compose logs -f
    exit 0
fi

# 1. Verify Docker runtime
echo -e "${YELLOW}[1/4] Verifying Docker runtime...${NC}"
if ! command -v docker &> /dev/null; then
    echo -e "${RED}[!] Error: Docker is not installed or not in PATH.${NC}"
    exit 1
fi

if ! docker info &> /dev/null; then
    echo -e "${RED}[!] Error: Docker daemon is not running.${NC}"
    exit 1
fi
echo -e "${GREEN}    Docker daemon is active.${NC}"

# 2. Check environment configuration
echo -e "${YELLOW}[2/4] Checking environment configuration...${NC}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [ ! -f "$SCRIPT_DIR/.env" ]; then
    if [ -f "$SCRIPT_DIR/.env.example" ]; then
        cp "$SCRIPT_DIR/.env.example" "$SCRIPT_DIR/.env"
        echo -e "${GREEN}    Created .env from .env.example with default secrets.${NC}"
    else
        echo -e "${RED}[!] Error: .env.example not found.${NC}"
        exit 1
    fi
else
    echo -e "${GREEN}    Existing .env configuration detected.${NC}"
fi

# 3. Launch Docker Compose stack
echo -e "${YELLOW}[3/4] Launching VibeCast services via Docker Compose...${NC}"
COMPOSE_FLAGS="--build"
if [ "$ACTION" == "-d" ] || [ "$ACTION" == "--detach" ]; then
    COMPOSE_FLAGS="$COMPOSE_FLAGS -d"
fi

echo -e "${GRAY}    Executing: docker compose up $COMPOSE_FLAGS${NC}"
docker compose up $COMPOSE_FLAGS

# 4. Display endpoint details
echo -e "\n${GREEN}==========================================================${NC}"
echo -e "${GREEN}   VibeCast is Live and Ready!                            ${NC}"
echo -e "${GREEN}==========================================================${NC}\n"
echo -e "  * Creator Web Studio:      http://localhost:3000"
echo -e "  * Rust Control Plane API:  http://localhost:8080"
echo -e "  * Health Check Endpoint:   http://localhost:8080/health"
echo -e "  * RTMP Ingest (OBS Feed):  rtmp://localhost:1935/live/<YOUR_KEY>"
echo -e "  * WHIP Studio Ingest:      http://localhost:8889/live/<YOUR_KEY>"
echo -e "  * PostgreSQL Database:     localhost:5432 (vibecast_db)\n"
echo -e "  Useful Commands:"
echo -e "    Stop stack:              ./run.sh down"
echo -e "    View live logs:          ./run.sh logs"
echo -e "${GREEN}==========================================================${NC}\n"
