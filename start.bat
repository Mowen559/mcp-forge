@echo off
chcp 65001 >nul
setlocal

:: ============================================================
:: ai-service-repository — 一键启动脚本 (Windows)
:: 启动顺序：Rust 后端 → Runner → Next.js 前端
:: ============================================================

set BACKEND_PORT=18180
set RUNNER_PORT=18181
set FRONTEND_PORT=3200
set ROOT=%~dp0

echo.
echo ╔══════════════════════════════════════════════════════╗
echo ║    AI Service Repository — 启动中                   ║
echo ╚══════════════════════════════════════════════════════╝
echo.

:: ---------- 1. 检查 Rust 二进制 ----------
set SERVER_BIN=%ROOT%target\release\ai-service-repository-server.exe
set RUNNER_BIN=%ROOT%target\release\ai-service-repository-runner.exe

if not exist "%SERVER_BIN%" (
    echo [!] 未找到后端二进制，开始编译（首次约需 2-5 分钟）...
    cargo build --release --bin ai-service-repository-server
    if errorlevel 1 (
        echo [ERROR] 后端编译失败，请检查 Rust 环境
        pause
        exit /b 1
    )
)

:: ---------- 2. 启动 Rust 后端 ----------
echo [1/3] 启动 Rust 后端 (port %BACKEND_PORT%)...
start "AI-Repo Backend" cmd /k "cd /d %ROOT% && set AIREPO_SERVER_PORT=%BACKEND_PORT% && %SERVER_BIN%"
timeout /t 2 /nobreak >nul

:: ---------- 3. 启动 Runner（可选，如存在） ----------
if exist "%RUNNER_BIN%" (
    echo [2/3] 启动 Runner (port %RUNNER_PORT%)...
    start "AI-Repo Runner" cmd /k "cd /d %ROOT% && set AIREPO_RUNNER_PORT=%RUNNER_PORT% && set AIREPO_SERVER_URL=http://127.0.0.1:%BACKEND_PORT% && %RUNNER_BIN%"
    timeout /t 2 /nobreak >nul
) else (
    echo [2/3] Runner 二进制不存在，跳过（管理模式不可用）
)

:: ---------- 4. 启动 Next.js 前端 ----------
echo [3/3] 启动 Next.js 控制台 (port %FRONTEND_PORT%)...
start "AI-Repo Console" cmd /k "cd /d %ROOT%console && set AIREPO_BACKEND_URL=http://127.0.0.1:%BACKEND_PORT% && npm run dev"
timeout /t 3 /nobreak >nul

:: ---------- 5. 打开浏览器 ----------
echo.
echo ✅ 启动完成！
echo.
echo   后端  API: http://127.0.0.1:%BACKEND_PORT%/health
echo   控制台 UI: http://127.0.0.1:%FRONTEND_PORT%
echo   市场页面:  http://127.0.0.1:%FRONTEND_PORT%/market
echo   运行时管理: http://127.0.0.1:%FRONTEND_PORT%/runtime
echo.

timeout /t 2 /nobreak >nul
start http://127.0.0.1:%FRONTEND_PORT%

echo 按任意键关闭此窗口（各服务继续在独立窗口运行）
pause >nul
