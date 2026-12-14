@echo off
setlocal
cd /d "%~dp0"
rustup target add thumbv7em-none-eabi || goto :failed
rustup component add llvm-tools-preview || goto :failed
set "VERSION="
for /f "delims=" %%i in ('cargo metadata --no-deps --format-version 1 ^| python -c "import json,sys; print(next(p['version'] for p in json.load(sys.stdin)['packages'] if p['name']=='flux-ble-sniffer'))"') do set "VERSION=%%i"
if not defined VERSION (
    echo ERROR: Unable to read package version from Cargo.toml.
    goto :failed
)
cargo build --release || goto :failed
for /f "delims=" %%i in ('rustc --print sysroot') do set "SYSROOT=%%i"
for /f "tokens=2" %%i in ('rustc -vV ^| findstr /b "host:"') do set "HOST=%%i"
"%SYSROOT%\lib\rustlib\%HOST%\bin\llvm-objcopy.exe" -O binary target\thumbv7em-none-eabi\release\flux-ble-sniffer firmware.bin || goto :failed
set "DOWNLOADS=%USERPROFILE%\Downloads"
if not exist "%DOWNLOADS%\" mkdir "%DOWNLOADS%" || goto :failed
set "UF2_FILE=%DOWNLOADS%\Flux_BLE_Sniffer_%VERSION%.uf2"
python make_uf2.py firmware.bin "%UF2_FILE%" || goto :failed
echo.
echo Build complete: "%UF2_FILE%"

echo.
pause
exit /b 0

:failed
echo.
echo ERROR: Build failed.
pause
exit /b 1
