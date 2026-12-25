// Real mouse and keyboard for the smoke tests: input that goes through the system, as a
// person's does, rather than through WebDriver.
//
// WebDriver hands keys straight to the page inside the web view. That skips a step a person
// goes through: the system gives the keys to the window that has the keyboard focus, and
// inside the app's window that must be the web view, not the window around it. On Windows
// (WebView2) the two can differ, for instance after a dialog of the system closed: then a
// person's keys reach nothing, while WebDriver's still work. The tests use this file to type
// and click the way a person does, so that such a fault shows.
//
// Linux: `xdotool` (package xdotool), on the X screen of the test (Xvfb in CI).
// Windows: PowerShell with the Windows Forms `SendKeys` and two functions of user32.
// Other systems: not available (`available` is false), the tests skip these steps.

import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

/** Whether this system's real input can be driven here. */
export const available = process.platform === "linux" || process.platform === "win32";

/** Runs a PowerShell script and stops the test if it fails. */
function powershell(script) {
  const done = spawnSync("powershell", ["-NoProfile", "-NonInteractive", "-Command", script], { encoding: "utf8" });
  if (done.status !== 0) throw new Error(`PowerShell failed: ${done.stderr || done.error}`);
  return done.stdout;
}

/** Runs xdotool and stops the test if it fails. */
function xdotool(...args) {
  // xdotool reads its text in the locale's encoding: UTF-8, for accents.
  const done = spawnSync("xdotool", args, { encoding: "utf8", env: { ...process.env, LC_ALL: "C.UTF-8" } });
  if (done.error) throw new Error("xdotool is needed for real input: install the package xdotool");
  if (done.status !== 0) throw new Error(`xdotool ${args.join(" ")} failed: ${done.stderr}`);
  return done.stdout;
}

/** A text as PowerShell reads it between single quotes (a quote is written twice). */
const quoted = (text) => `'${String(text).replaceAll("'", "''")}'`;

/**
 * The C# bits of user32 that PowerShell cannot call by itself: move the pointer, press and
 * release the left button.
 */
const USER32 = `
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Pointer {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
  public static void Click(int x, int y) {
    SetCursorPos(x, y);
    mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero);
    mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero);
  }
}
"@
`;

/** Clicks the left button at a point of the screen, in pixels from its top left corner. */
export function click(x, y) {
  const [left, top] = [Math.round(x), Math.round(y)];
  if (process.platform === "win32") powershell(`${USER32}\n[Pointer]::Click(${left}, ${top})`);
  else xdotool("mousemove", String(left), String(top), "click", "1");
}

/**
 * Types a text with the keyboard, into whatever has the keyboard focus. On Windows the
 * text goes through the clipboard-free `SendKeys`, whose special characters are escaped.
 */
export function type(text) {
  if (process.platform === "win32") {
    // `+ ^ % ~ ( ) { } [ ]` mean something to SendKeys: each is written in braces.
    const keys = text.replace(/[+^%~(){}[\]]/g, (special) => `{${special}}`);
    powershell(`Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait(${quoted(keys)})`);
  } else {
    xdotool("type", "--delay", "40", text);
  }
}

/** Presses a key by name: "Enter", "Escape". */
export function press(key) {
  if (process.platform === "win32") {
    powershell(`Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait('{${key.toUpperCase()}}')`);
  } else {
    xdotool("key", key === "Enter" ? "Return" : key);
  }
}

/** Asks the window whose title holds a text to close, as the button of its title bar does. */
export function closeWindow(title) {
  if (process.platform === "win32") {
    powershell(`Get-Process -Name 'decker*' | Where-Object { $_.MainWindowTitle -like '*${title}*' } | ForEach-Object { $_.CloseMainWindow() }`);
    return;
  }
  const done = spawnSync("python3", [fileURLToPath(new URL("close_window.py", import.meta.url)), title], { encoding: "utf8" });
  if (done.status !== 0) throw new Error(`the window could not be asked to close: ${done.stderr}`);
}

/** Presses Control with a letter: "s" saves. (Not for a Mac, whose shortcuts use Command.) */
export function shortcut(letter) {
  if (process.platform === "win32") {
    powershell(`Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait('^${letter}')`);
  } else {
    xdotool("key", `ctrl+${letter}`);
  }
}

/**
 * Replaces what the field that has the keyboard holds with a text: selects all of it, puts
 * the text on the system's clipboard and pastes it with Control+V. This is how the tests
 * fill in the name box of a file dialog: a path with accents goes in whole, on any keyboard
 * layout, where typing it key by key loses letters. Linux needs `xclip` for the clipboard.
 */
export function paste(text) {
  if (process.platform === "win32") {
    powershell(`Set-Clipboard -Value ${quoted(text)}; Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait('^a^v')`);
  } else {
    // xclip stays behind to serve the clipboard: its output is not waited for.
    const copied = spawnSync("xclip", ["-selection", "clipboard"], { input: text, stdio: ["pipe", "ignore", "ignore"] });
    if (copied.error) throw new Error("xclip is needed to paste in dialogs: install the package xclip");
    xdotool("key", "ctrl+a", "ctrl+v");
  }
}

/** The text on the clipboard, read as any other program does; empty when there is none. */
export function clipboard() {
  if (process.platform === "win32") {
    return powershell("[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-Clipboard -Raw");
  }
  return spawnSync("xclip", ["-selection", "clipboard", "-o"], { encoding: "utf8", maxBuffer: 1 << 26 }).stdout ?? "";
}

/**
 * How many windows that may be a dialog are on the screen: on Windows the visible windows
 * of the dialog class (`#32770`, the class of the open and save boxes); on Linux every
 * visible window. A dialog has opened when the count grew (see `dialogShown`).
 */
export function windowCount() {
  if (process.platform === "win32") return Number.parseInt(powershell(`${DIALOGS}\n[Dialogs]::Count()`).trim(), 10);
  return xdotool("search", "--onlyvisible", "--name", "").split("\n").filter(Boolean).length;
}

/** Whether a dialog opened since `windowCount` gave `before`. */
export function dialogShown(before) {
  return windowCount() > before;
}

/**
 * Gives the keyboard to the dialog on the screen (Windows), so that the keys sent next go to
 * it. Windows lets a program bring a window to the front only just after a key was pressed:
 * Alt is pressed and released first. Not when the dialog has the keyboard already: Alt would
 * put it in its menu, and the next key would only leave the menu. On Linux the dialog of GTK
 * takes the keyboard by itself.
 */
export function focusDialog() {
  if (process.platform === "win32") powershell(`${DIALOGS}\n[Dialogs]::Focus()`);
}

/** What has the keyboard and how many dialogs show, in words, to read a failure (Windows only). */
export function foreground() {
  if (process.platform !== "win32") return "not asked on this system";
  return powershell(`${DIALOGS}\n"'$([Dialogs]::Front())' has the keyboard, $([Dialogs]::Count()) dialogs"`).trim();
}

/** The functions of user32 that find the visible dialogs and bring one to the front. */
const DIALOGS = `
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Dialogs {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  static IntPtr Next(IntPtr after) {
    IntPtr found = after;
    while ((found = FindWindowEx(IntPtr.Zero, found, "#32770", null)) != IntPtr.Zero) {
      if (IsWindowVisible(found)) return found;
    }
    return IntPtr.Zero;
  }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, System.Text.StringBuilder text, int size);
  public static string Front() {
    var text = new System.Text.StringBuilder(200);
    GetWindowText(GetForegroundWindow(), text, 200);
    return text.ToString();
  }
  public static int Count() {
    int count = 0;
    for (IntPtr found = Next(IntPtr.Zero); found != IntPtr.Zero; found = Next(found)) count++;
    return count;
  }
  public static void Focus() {
    IntPtr found = Next(IntPtr.Zero);
    if (found == IntPtr.Zero || GetForegroundWindow() == found) return;
    keybd_event(0x12, 0, 0, UIntPtr.Zero);
    keybd_event(0x12, 0, 2, UIntPtr.Zero);
    SetForegroundWindow(found);
  }
}
"@
`;

/**
 * Saves a picture of the whole screen, every window, as PNG: what a person would see. Linux
 * uses ImageMagick's `import`; Windows the .NET drawing of the screen. Says so when it
 * cannot, without stopping the test: the picture only helps to read a failure.
 */
export function screenshot(path) {
  const taken =
    process.platform === "win32"
      ? spawnSync("powershell", ["-NoProfile", "-NonInteractive", "-Command", SCREEN.replace("PATH", quoted(path))], { encoding: "utf8" })
      : spawnSync("import", ["-window", "root", path], { encoding: "utf8" });
  if (taken.status !== 0) console.log(`no picture of the screen: ${taken.stderr || taken.error}`);
}

/** The PowerShell that copies the screen into a PNG file (PATH is replaced by the file). */
const SCREEN = `
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$area = [System.Windows.Forms.SystemInformation]::VirtualScreen
$picture = New-Object System.Drawing.Bitmap $area.Width, $area.Height
$drawing = [System.Drawing.Graphics]::FromImage($picture)
$drawing.CopyFromScreen($area.Left, $area.Top, 0, 0, $picture.Size)
$picture.Save(PATH, [System.Drawing.Imaging.ImageFormat]::Png)
`;

/**
 * Opens a file the way a double-click in the file manager does: with the program the system
 * associates with its ending (Windows only: the installer writes the associations there).
 */
export function openWithSystem(path) {
  powershell(`Start-Process -FilePath ${quoted(path)}`);
}

/** The names of the processes of the apps once installed on Windows: `decker-write`... */
const PROGRAM = "decker-*";

/** The titles of the windows of the apps that run, one for each process, Windows only. */
export function titles() {
  const script = `Get-Process -Name ${quoted(PROGRAM)} -ErrorAction SilentlyContinue | ForEach-Object { $_.MainWindowTitle }`;
  return powershell(`[Console]::OutputEncoding = [Text.Encoding]::UTF8; ${script}`).split(/\r?\n/).filter(Boolean);
}

/**
 * Whether a window whose title holds this text is on the screen: the title of the system's
 * window, not of the page (WebDriver gives that one).
 */
export function windowTitled(text) {
  if (process.platform === "win32") return titles().some((title) => title.includes(text));
  // Each window is asked: `search` looks at the older of a window's two names, which has no
  // room for a dash or an accent. A window that went meanwhile gives nothing.
  const windows = xdotool("search", "--onlyvisible", "--name", "").split("\n").filter(Boolean);
  const name = (window) => spawnSync("xdotool", ["getwindowname", window], { encoding: "utf8" }).stdout ?? "";
  return windows.some((window) => name(window).includes(text));
}

/** Ends every app that runs, Windows only. */
export function stopAll() {
  powershell(`Stop-Process -Name ${quoted(PROGRAM)} -Force -ErrorAction SilentlyContinue`);
}
