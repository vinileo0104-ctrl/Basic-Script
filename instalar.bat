@echo off
cd /d "%~dp0"
set "DEST=%USERPROFILE%\bs"

if not exist "%DEST%" mkdir "%DEST%"
copy /y "target\release\bs.exe" "%DEST%\" || goto erro

powershell -NoProfile -Command "$p=[Environment]::GetEnvironmentVariable('Path','User'); if(($p -split ';') -notcontains $env:DEST){[Environment]::SetEnvironmentVariable('Path', (($p, $env:DEST) -join ';').TrimStart(';'), 'User')}" || goto erro

echo Pronto! Abra um novo cmd e digite: bs arquivo.bs
pause
exit /b 0

:erro
echo Algo deu errado.
pause
exit /b 1