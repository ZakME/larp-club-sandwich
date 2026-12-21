@echo off
rem Sends one command to the running game's test-spot toolkit (LARP_DBG_TELE = 1 in install\env.ini).
rem   tele go <spot> | tele save <spot> | tele cam off | tele cam on | tele time 23:00 | tele time off
rem   tele weather <id> | tele weather off | tele list
setlocal
set "ROOT=%~dp0."
if /i "%~1"=="list" (type "%ROOT%\dbg-tele.txt" 2>nul & exit /b)
if "%~1"=="" (echo usage: tele go ^<spot^> ^| save ^<spot^> ^| cam on^|off ^| time h:m^|off ^| weather id^|off ^| list & exit /b 1)
del "%ROOT%\dbg-tele.status" 2>nul
> "%ROOT%\dbg-tele.ctl.tmp" echo %*
move /y "%ROOT%\dbg-tele.ctl.tmp" "%ROOT%\dbg-tele.ctl" >nul
for /l %%i in (1,1,100) do (
  if exist "%ROOT%\dbg-tele.status" (type "%ROOT%\dbg-tele.status" & exit /b 0)
  powershell -NoProfile -Command "Start-Sleep -Milliseconds 200"
)
echo no answer: is the game in the world, with LARP_DBG_TELE = 1?
exit /b 1
