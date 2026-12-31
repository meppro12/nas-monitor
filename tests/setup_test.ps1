# Installs the built setup on this Windows machine, starts the app, and removes it again.
# For a test machine: it stops when NAS Monitor is installed already.
$ErrorActionPreference = 'Stop'
$setup = (Get-ChildItem src-tauri/target/release/bundle/nsis/*.exe | Select-Object -First 1).FullName
$version = (Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
$dir = Join-Path $env:LOCALAPPDATA 'NAS Monitor'
$exe = Join-Path $dir 'nas-monitor.exe'
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\NAS Monitor'
function Check($ok, $what) { if ($ok) { "  OK $what" } else { throw "FAIL $what" } }

if (Test-Path $exe) { throw 'NAS Monitor is installed on this machine: the test does not touch it.' }
$p = Start-Process $setup -ArgumentList '/S' -Wait -PassThru
Check ($p.ExitCode -eq 0) "setup ends without a fault ($($p.ExitCode))"
Check (Test-Path $exe) 'the program is there'
Check ((Get-ItemProperty $entry).DisplayVersion -eq $version) "Windows lists version $version"

$app = Start-Process $exe -PassThru
Start-Sleep 20
$app.Refresh()
Check (-not $app.HasExited) 'the app still runs after 20 seconds'
Check ($app.MainWindowHandle -ne 0) 'it has a window'
Check (@(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count -gt 0) 'the page engine runs'
Stop-Process -Id $app.Id -Force
Start-Sleep 3

$p = Start-Process $setup -ArgumentList '/S' -Wait -PassThru
Check ($p.ExitCode -eq 0) 'installing over it works'
Start-Process (Join-Path $dir 'uninstall.exe') -ArgumentList '/S' -Wait
for ($i = 0; $i -lt 30 -and (Test-Path $exe); $i++) { Start-Sleep 1 }
Check (-not (Test-Path $exe)) 'removing it takes the program away'
Check (-not (Test-Path $entry)) 'and the entry in Windows'
'RESULT ok'
