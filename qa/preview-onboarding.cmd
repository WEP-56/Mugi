@echo off
setlocal
set "LOCALAPPDATA=%TEMP%\mugi-preview-%RANDOM%-%RANDOM%"
mkdir "%LOCALAPPDATA%" || exit /b 1
set "APPDATA=%LOCALAPPDATA%"
start "" "%~dp0..\target\release\mugi.exe"
