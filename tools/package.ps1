$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force dist | Out-Null
cargo build --release -p lupard-service
dotnet build windows/Lupard.App/Lupard.App.csproj --configuration Release
Copy-Item target/release/lupard-service.exe dist/
Copy-Item windows/Lupard.App/bin/Release/net48/Lupard.exe dist/

# WinDivert 2.2.2, LGPL-3.0 option; separate replaceable DLL/SYS.
$url = "https://github.com/basil00/Divert/releases/download/v2.2.2/WinDivert-2.2.2-A.zip"
Invoke-WebRequest $url -OutFile windivert.zip
$hash = (Get-FileHash windivert.zip -Algorithm SHA256).Hash.ToLower()
if ($hash -ne "63cb41763bb4b20f600b6de04e991a9c2be73279e317d4d82f237b150c5f3f15") {
    throw "WinDivert archive hash mismatch: $hash"
}
Expand-Archive windivert.zip -DestinationPath windivert -Force
Copy-Item windivert/WinDivert-2.2.2-A/x64/WinDivert.dll dist/
Copy-Item windivert/WinDivert-2.2.2-A/x64/WinDivert64.sys dist/
Copy-Item licenses dist/licenses -Recurse -Force
Compress-Archive dist/* Lupard-portable.zip -Force

# Final installer (Inno Setup).
choco install innosetup -y --no-progress | Out-Null
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer/lupard.iss
if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed" }
