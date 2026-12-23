# Checks the `decker` command of an installation in a terminal of Windows: what a small program that
# hands over to another must not lose (kit/crates/decker-terminal). Run by CI.
#   verify-terminal.ps1 <path of decker.exe>
param([string]$decker)
$ErrorActionPreference = "Stop"
$folder = Join-Path $env:TEMP "decker-terminal-check"
New-Item -ItemType Directory -Force $folder | Out-Null
Remove-Item "$folder\*" -Force

# 1. On a real console, nothing redirected: what the command writes is on the screen, and the
# prompt waited for it.
$script = @"
& '$decker' --version
Write-Host "code `$LASTEXITCODE"
& '$decker' info no-such-document
Write-Host "code `$LASTEXITCODE"
Write-Host 'the shell goes on'
`$area = New-Object System.Management.Automation.Host.Rectangle 0, 0, 100, 15
`$cells = `$Host.UI.RawUI.GetBufferContents(`$area)
`$lines = 0..15 | ForEach-Object { `$row = `$_; -join (0..99 | ForEach-Object { `$cells[`$row, `$_].Character }) }
(`$lines | ForEach-Object { `$_.TrimEnd() } | Where-Object { `$_ }) -join ' | ' | Set-Content -Encoding UTF8 '$folder\writing.txt'
Move-Item '$folder\writing.txt' '$folder\console.txt'
"@
Set-Content "$folder\console.ps1" $script
Start-Process conhost.exe -ArgumentList "powershell -NoProfile -ExecutionPolicy Bypass -File `"$folder\console.ps1`""
for ($i = 0; $i -lt 60 -and -not (Test-Path "$folder\console.txt"); $i++) { Start-Sleep -Milliseconds 500 }
$screen = Get-Content "$folder\console.txt" -ErrorAction SilentlyContinue
Write-Output "on a console: $screen"
if ($screen -notmatch "^decker \d[\d.]* \| code 0 \| .*decker: .*\| code 1 \| the shell goes on") { throw "a console does not show what the command says, in order" }

# 2. Ended by force, as an assistant's program does with `decker mcp`: the command ends too.
$start = New-Object System.Diagnostics.ProcessStartInfo $decker, "mcp"
$start.UseShellExecute = $false
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$small = [System.Diagnostics.Process]::Start($start)
Start-Sleep -Seconds 3
$running = @(Get-CimInstance Win32_Process -Filter "ParentProcessId = $($small.Id)" | Where-Object Name -eq "deckerw.exe")
if ($running.Count -ne 1) { throw "decker mcp does not run ($($running.Count) programs)" }
$small.Kill()
Start-Sleep -Seconds 2
if (Get-Process -Id $running[0].ProcessId -ErrorAction SilentlyContinue) { throw "decker mcp still runs after decker.exe was ended" }
Write-Output "ended by force: the command ended too"
