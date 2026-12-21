@echo off
rem Starts the LarpSandwich launcher window from its script (no stub exe needed).
start "" powershell -NoProfile -ExecutionPolicy Bypass -STA -WindowStyle Hidden -File "%~dp0launcher\LarpSandwich-Launcher.ps1"
