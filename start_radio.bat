@echo off
rem Запускает радио БЕЗ окна консоли: всё делает лаунчер (он же трей и надзиратель).
rem Раньше здесь стартовал python.exe в новом окне cmd — отсюда и «терминал».
setlocal

set "ROOT=%~dp0"
set "LAUNCHER=ETS2 Radio DJ.exe"

if exist "%ROOT%%LAUNCHER%" (
    start "" "%ROOT%%LAUNCHER%"
    exit /b 0
)

rem Лаунчера нет — запускаем сервер через pythonw (окно не открывается никогда)
set "PYTHON="
for /f "delims=" %%P in ('where pythonw 2^>nul') do if not defined PYTHON set "PYTHON=%%P"

if not defined PYTHON (
    echo Python not found. Install Python 3.10+ from python.org
    exit /b 1
)

start "" "%PYTHON%" "%ROOT%server.py" >nul 2>nul
exit /b 0
