@echo off
setlocal
set "DIR=%~dp0"
if exist "%USERPROFILE%\.cargo\bin" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
set "PYTHONPATH=%DIR%compiler;%PYTHONPATH%"
python -m rs7c %*
