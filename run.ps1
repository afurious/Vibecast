<#
.SYNOPSIS
    VibeCast Platform Runner Script (PowerShell)
.DESCRIPTION
    Validates Docker prerequisites, initializes environment configurations,
    and starts the complete VibeCast multi-destination streaming stack.
#>

[CmdletBinding()]
param (
    [switch]$Detach,
    [switch]$Down,
    [switch]$Logs
)

$ErrorActionPreference = "Stop"

Write-Host ""
Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "   VibeCast | Cloud Multistreaming Platform Runner       " -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host ""

# Handle teardown request
if ($Down) {
    Write-Host "[+] Stopping all VibeCast services..." -ForegroundColor Yellow
    docker compose down
    Write-Host "[✓] All services stopped." -ForegroundColor Green
    exit 0
}

# Handle logs request
if ($Logs) {
    docker compose logs -f
    exit 0
}

# 1. Verify Docker installation
Write-Host "[1/4] Verifying Docker runtime..." -ForegroundColor Yellow
if (-not (Get-Command docker -ErrorAction SilentlyContinue)) {
    Write-Host "[!] Error: Docker is not installed or not in PATH." -ForegroundColor Red
    Write-Host "    Please install Docker Desktop: https://www.docker.com/products/docker-desktop" -ForegroundColor Red
    exit 1
}

# Verify Docker daemon is responsive
try {
    $null = docker info 2>&1
    Write-Host "    Docker daemon is active." -ForegroundColor Green
} catch {
    Write-Host "[!] Error: Docker daemon is not running." -ForegroundColor Red
    Write-Host "    Please start Docker Desktop and try again." -ForegroundColor Red
    exit 1
}

# 2. Setup Environment File
Write-Host "[2/4] Checking environment configuration..." -ForegroundColor Yellow
$EnvPath = Join-Path $PSScriptRoot ".env"
$EnvExamplePath = Join-Path $PSScriptRoot ".env.example"

if (-not (Test-Path $EnvPath)) {
    if (Test-Path $EnvExamplePath) {
        Copy-Item -Path $EnvExamplePath -Destination $EnvPath
        Write-Host "    Created .env from .env.example with default secrets." -ForegroundColor Green
    } else {
        Write-Host "[!] Error: Neither .env nor .env.example was found." -ForegroundColor Red
        exit 1
    }
} else {
    Write-Host "    Existing .env configuration detected." -ForegroundColor Green
}

# 3. Build and Start Services
Write-Host "[3/4] Launching VibeCast services via Docker Compose..." -ForegroundColor Yellow
$ComposeArgs = @("compose", "up", "--build")
if ($Detach) {
    $ComposeArgs += "-d"
}

Write-Host "    Executing: docker $($ComposeArgs -join ' ')" -ForegroundColor DarkGray
& docker @ComposeArgs

if ($LASTEXITCODE -ne 0) {
    Write-Host "[!] Failed to start containers." -ForegroundColor Red
    exit $LASTEXITCODE
}

# 4. Display Endpoint Information
Write-Host ""
Write-Host "==========================================================" -ForegroundColor Green
Write-Host "   VibeCast is Live and Ready!                            " -ForegroundColor Green
Write-Host "==========================================================" -ForegroundColor Green
Write-Host ""
Write-Host "  * Creator Web Studio:      http://localhost:3000" -ForegroundColor White
Write-Host "  * Rust Control Plane API:  http://localhost:8080" -ForegroundColor White
Write-Host "  * Health Check Endpoint:   http://localhost:8080/health" -ForegroundColor White
Write-Host "  * RTMP Ingest (OBS Feed):  rtmp://localhost:1935/live/<YOUR_KEY>" -ForegroundColor White
Write-Host "  * WHIP Studio Ingest:      http://localhost:8889/live/<YOUR_KEY>" -ForegroundColor White
Write-Host "  * PostgreSQL Database:     localhost:5432 (vibecast_db)" -ForegroundColor White
Write-Host ""
Write-Host "  Useful Commands:" -ForegroundColor Gray
Write-Host "    Stop stack:              .\run.ps1 -Down" -ForegroundColor Gray
Write-Host "    View live logs:          .\run.ps1 -Logs" -ForegroundColor Gray
Write-Host "==========================================================" -ForegroundColor Green
Write-Host ""
