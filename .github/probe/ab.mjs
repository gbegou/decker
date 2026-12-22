// Temporary: does what a person types reach the file, with no WebDriver at all?
// For an installed decker-write (argument 1): opens a folder, types with and without a
// click in the page, saves with Control+S, and prints what the file holds.
import { spawn, spawnSync } from "node:child_process";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import * as desktop from "../../kit/apps/ui/smoke/desktop.mjs";

const program = process.argv[2];
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const WINDOW = `
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  public struct R { public int L, T, X, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
}
"@
$h = (Get-Process -Id PID).MainWindowHandle
[W]::keybd_event(0x12,0,0,[UIntPtr]::Zero); [W]::keybd_event(0x12,0,2,[UIntPtr]::Zero)
[void][W]::SetForegroundWindow($h)
$r = New-Object W+R; [void][W]::GetWindowRect($h, [ref]$r)
"$($r.L) $($r.T) $($r.X) $($r.B) $([W]::GetForegroundWindow() -eq $h)"
`;
for (const clicks of [false, true]) {
  const folder = await mkdtemp(join(tmpdir(), "ab-"));
  const file = join(folder, "document.md");
  await writeFile(file, "# Title\n\nSome words here.\n");
  const app = spawn(program, [folder], { stdio: "ignore" });
  await wait(12000);
  const out = spawnSync("powershell", ["-NoProfile", "-Command", WINDOW.replace("PID", app.pid)], { encoding: "utf8" });
  const [l, t, r, b, front] = out.stdout.trim().split(" ");
  await wait(500);
  if (clicks) {
    desktop.click((+l + +r) / 2, (+t + +b) / 2);
    await wait(500);
  }
  desktop.type("ZQZ");
  await wait(1500);
  desktop.shortcut("s");
  await wait(2500);
  const text = await readFile(file, "utf8");
  console.log(`AB ${clicks ? "click" : "no click"}: window ${l},${t},${r},${b} front=${front}; typed ${text.includes("ZQZ") ? "REACHED" : "LOST"}: ${JSON.stringify(text)}`);
  spawnSync("taskkill", ["/PID", String(app.pid), "/T", "/F"], { stdio: "ignore" });
  await wait(1500);
}
