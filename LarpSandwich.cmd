@echo off
rem Starts the launcher, LarpClubSandwich.exe (this file is here for old shortcuts).
if exist "%~dp0LarpClubSandwich.exe" (start "" "%~dp0LarpClubSandwich.exe" & exit /b)
echo LarpClubSandwich.exe is not here yet. Run build-stable.ps1, it builds the launcher and the game's program.
pause
