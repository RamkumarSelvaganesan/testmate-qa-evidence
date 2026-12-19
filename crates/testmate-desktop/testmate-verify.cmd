@echo off
setlocal
rem Verify run from cmd or PowerShell: testmate-verify "<run folder>"
rem Waits for the app and passes on its exit code (0 unchanged, 1 changed, 2 missing or unreadable, 3 usage).
rem --help, -h, help, /?, --version and -V go to the app as they are (no "verify" added).
set "first=%~1"
if /i "%first%"=="--help" goto pass
if /i "%first%"=="-h" goto pass
if /i "%first%"=="help" goto pass
if "%first%"=="/?" goto pass
if "%first%"=="--version" goto pass
if "%first%"=="-V" goto pass
start "" /wait /b "%~dp0Testmate QA Evidence.exe" verify %*
exit /b %errorlevel%
:pass
start "" /wait /b "%~dp0Testmate QA Evidence.exe" %*
exit /b %errorlevel%
