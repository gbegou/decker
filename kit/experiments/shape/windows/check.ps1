# What a real Windows says of the stand-ins. Every line that starts with SHAPE is an answer; it never
# stops at the first bad one, so that one run answers everything.
#   check.ps1 <folder of decker.exe and deckerw.exe>
param([string]$programs)
$programs = (Resolve-Path $programs).Path
$decker = "$programs\decker.exe"
$folder = Join-Path $env:TEMP "shape-check"
New-Item -ItemType Directory -Force $folder | Out-Null
[Console]::OutputEncoding = [Text.Encoding]::UTF8
function Answer($what, $value) { Write-Output "SHAPE $what = $value" }

# 1. A command from a shell: its output, its errors, its exit code, its input.
Answer "captured" (& $decker say a "b c")
$errors = & $decker fail 2>&1
Answer "exit code (3)" $LASTEXITCODE
Answer "errors" "$errors"
Answer "input" ("one line" | & $decker echo)
Answer "from cmd" (cmd /c "`"$decker`" say x && echo after")
Answer "identity" (& $decker identity)

# 2. In a real console, with nothing redirected: what is on the screen after the command, and
# whether the prompt waited for it.
$script = @"
`$raw = `$Host.UI.RawUI
& '$decker' say unredirected
& '$decker' fail
Write-Host 'the shell goes on'
`$area = New-Object System.Management.Automation.Host.Rectangle 0, 0, 100, 12
`$cells = `$raw.GetBufferContents(`$area)
`$lines = 0..12 | ForEach-Object { `$row = `$_; -join (0..99 | ForEach-Object { `$cells[`$row, `$_].Character }) }
(`$lines | ForEach-Object { `$_.TrimEnd() } | Where-Object { `$_ }) -join ' | ' | Set-Content -Encoding UTF8 '$folder\console.txt'
"@
Set-Content "$folder\console.ps1" $script
Start-Process conhost.exe -ArgumentList "powershell -NoProfile -ExecutionPolicy Bypass -File `"$folder\console.ps1`"" -Wait
for ($i = 0; $i -lt 40 -and -not (Test-Path "$folder\console.txt"); $i++) { Start-Sleep -Milliseconds 500 }
Answer "on a console" (Get-Content "$folder\console.txt" -ErrorAction SilentlyContinue)

# 3. The little program is killed (as an assistant's program does with `decker mcp`): the big one
# goes too, and what that one started stays.
$mark = "$folder\mark"
Remove-Item "$mark.*" -ErrorAction SilentlyContinue
$started = Start-Process $decker -ArgumentList "stay", $mark -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 3
Answer "running before" (@(Get-Process deckerw -ErrorAction SilentlyContinue).Count)
Stop-Process -Id $started.Id -Force
Start-Sleep -Seconds 1
Answer "running after (1: the one to outlive)" (@(Get-Process deckerw -ErrorAction SilentlyContinue).Count)
Start-Sleep -Seconds 6
Answer "outlived (True)" (Test-Path "$mark.outlived")

# 4. What going through two programs costs.
foreach ($name in "decker.exe", "deckerw.exe") {
  & "$programs\$name" say x | Out-Null
  $times = 1..15 | ForEach-Object { (Measure-Command { & "$programs\$name" say x | Out-Null }).TotalMilliseconds } | Sort-Object
  Answer "median ms, $name" ([math]::Round($times[7], 1))
}

# 5. The identity of the Start-menu entries.
$setup = Join-Path $PSScriptRoot "shape-setup.exe"
if (Test-Path $setup) {
  Start-Process $setup -ArgumentList "/S" -Wait
  $menu = (New-Object -ComObject Shell.Application).Namespace("$env:APPDATA\Microsoft\Windows\Start Menu\Programs")
  foreach ($name in "shape Write.lnk", "shape Stage.lnk") {
    Answer "entry $name" ($menu.ParseName($name).ExtendedProperty("System.AppUserModel.ID"))
  }
  Answer "entries the Start menu knows" ((Get-StartApps | Where-Object Name -like "shape*" | ForEach-Object { "$($_.Name): $($_.AppID)" }) -join "; ")
} else { Answer "installer" "was not made" }

# 6. "Open with", when several apps are one program: does the system list each? Two ways to say it:
# a name under Applications whose command has a word, and a kind of file (ProgID).
Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
[ComImport, Guid("F04061AC-1659-4a3f-A954-775AA57FC083"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IAssocHandler {
  [PreserveSig] int GetName([MarshalAs(UnmanagedType.LPWStr)] out string name);
  [PreserveSig] int GetUIName([MarshalAs(UnmanagedType.LPWStr)] out string name);
  [PreserveSig] int GetIconLocation([MarshalAs(UnmanagedType.LPWStr)] out string path, out int index);
  [PreserveSig] int IsRecommended();
}
[ComImport, Guid("973810ae-9599-4b88-9e4d-6ee98c9552da"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IEnumAssocHandlers {
  [PreserveSig] int Next(int count, [MarshalAs(UnmanagedType.LPArray, SizeParamIndex = 0)] [Out] IAssocHandler[] found, out int fetched);
}
public static class Handlers {
  [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
  static extern void SHAssocEnumHandlers(string ending, int filter, out IEnumAssocHandlers handlers);
  [DllImport("shell32.dll")] public static extern void SHChangeNotify(int what, int flags, IntPtr one, IntPtr two);
  public static string[] Of(string ending) {
    IEnumAssocHandlers all; SHAssocEnumHandlers(ending, 0, out all);
    var said = new List<string>(); var one = new IAssocHandler[1]; int got;
    while (all.Next(1, one, out got) == 0 && got == 1) {
      string name, shown, icon; int index;
      one[0].GetName(out name); one[0].GetUIName(out shown); one[0].GetIconLocation(out icon, out index);
      said.Add(shown + " <" + name + "> icon " + icon + " recommended " + (one[0].IsRecommended() == 0));
    }
    return said.ToArray();
  }
}
"@
$classes = "HKCU:\Software\Classes"
function Put($key, $name, $value) { New-Item -Force $key | Out-Null; Set-ItemProperty $key $name $value }
function PutMore($key, $name, $value) { if (-not (Test-Path $key)) { New-Item -Force $key | Out-Null }; Set-ItemProperty $key $name $value }
$big = "$programs\deckerw.exe"
# `.shp1`: the owner is a kind of file; the second app is a name under Applications.
PutMore "$classes\.shp1" "(default)" "shape.stage"
PutMore "$classes\.shp1\OpenWithProgids" "shape.stage" ""
PutMore "$classes\shape.stage" "(default)" "shape presentation"
PutMore "$classes\shape.stage\Application" "ApplicationName" "shape Stage"
PutMore "$classes\shape.stage\shell\open\command" "(default)" "`"$big`" stage `"%1`""
PutMore "$classes\Applications\shape-talk.exe" "FriendlyAppName" "shape Talk"
PutMore "$classes\Applications\shape-talk.exe\shell\open\command" "(default)" "`"$big`" talk `"%1`""
PutMore "$classes\Applications\shape-talk.exe\SupportedTypes" ".shp1" ""
PutMore "$classes\.shp1\OpenWithList\shape-talk.exe" "(default)" ""
# `.shp2`: both are kinds of files.
PutMore "$classes\.shp2" "(default)" "shape.stage"
PutMore "$classes\.shp2\OpenWithProgids" "shape.stage" ""
PutMore "$classes\.shp2\OpenWithProgids" "shape.talk" ""
PutMore "$classes\shape.talk" "(default)" "shape presentation"
PutMore "$classes\shape.talk\Application" "ApplicationName" "shape Talk"
PutMore "$classes\shape.talk\shell\open\command" "(default)" "`"$big`" talk `"%1`""
# `.shp3`: two real program files, the second a hard link to the first (no room on the disk).
cmd /c mklink /H "$programs\shape-talk3.exe" "$big" | Out-Null
PutMore "$classes\.shp3" "(default)" "shape.stage"
PutMore "$classes\.shp3\OpenWithProgids" "shape.stage" ""
PutMore "$classes\Applications\shape-talk3.exe" "FriendlyAppName" "shape Talk 3"
PutMore "$classes\Applications\shape-talk3.exe\shell\open\command" "(default)" "`"$programs\shape-talk3.exe`" `"%1`""
PutMore "$classes\.shp3\OpenWithList\shape-talk3.exe" "(default)" ""
# `.shp4`: only offered, as decker Library for `.bib`: nothing is the owner.
PutMore "$classes\.shp4\OpenWithList\shape-talk.exe" "(default)" ""
PutMore "$classes\.shp5\OpenWithProgids" "shape.talk" ""
[Handlers]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
foreach ($ending in ".shp1", ".shp2", ".shp3", ".shp4", ".shp5") {
  try { [Handlers]::Of($ending) | Where-Object { $_ -match "shape|decker" } | ForEach-Object { Answer "open with $ending" $_ } }
  catch { Answer "open with $ending" "failed: $_" }
}
exit 0
