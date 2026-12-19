@echo off
cd /d "%~dp0"
if exist "dist\Ajedrez-Originario.exe" (
    start "" "dist\Ajedrez-Originario.exe"
) else if exist "target\release\chess_app.exe" (
    start "" "target\release\chess_app.exe"
) else (
    cargo run --release -p chess_app
)
