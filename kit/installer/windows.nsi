; The Windows installer of decker Write, decker Stage, decker Talk and the `decker` command.
; Made by windows.mjs: `makensis -DVERSION=.. -DSTAGING=.. -DOUT=.. -DICON=.. windows.nsi`.
; NSIS documentation: https://nsis.sourceforge.io/Docs/
;
; Compiled (syntax checked) with makensis; never run: see docs/dev/building.md, "First test on Windows".
;
; What it does, in plain words:
;  - installs for the current person only (no administrator needed) into
;    %LOCALAPPDATA%\Programs\decker, which it owns completely: the uninstaller deletes the
;    whole folder, so the folder is not a choice;
;  - puts the files of ${STAGING} there: the four programs, `python\decker`, the notices;
;  - makes a Start menu entry for each app (its icon is the one inside the program);
;  - adds the install folder to the person's PATH, so `decker` works in a terminal;
;  - makes `.dkw` files (documents) open in decker Write and `.dks` files (presentations)
;    in decker Stage when double-clicked, with the app's icon, and adds decker Talk to the
;    "Open with" list of `.dks`; a document may still be a folder, so the right-click menu of
;    folders gets "Open folder with decker Write" and "... Stage" (not Talk: a folder of
;    notes is not told from a presentation, and Talk is reached through "Open with");
;  - lists itself in "Apps & features" with an uninstaller.
; It never touches the person's config (%APPDATA%\decker) or their documents.
; It needs WebView2 (the web view the apps draw their windows with). Windows 11 and an
; updated Windows 10 have it; this installer checks and says so if not, and downloads nothing.

Unicode true
!include "LogicLib.nsh"

Name "decker ${VERSION}"
OutFile "${OUT}"
Icon "${ICON}"
UninstallIcon "${ICON}"
InstallDir "$LOCALAPPDATA\Programs\decker"
InstallDirRegKey HKCU "Software\decker" "InstallDir"
; Per person, so no "run as administrator" question.
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "decker"
VIAddVersionKey "FileDescription" "decker installer"
VIAddVersionKey "FileVersion" "${VERSION}.0"
VIAddVersionKey "LegalCopyright" "MIT OR Apache-2.0"

; The pages: the progress of the installation, nothing to choose. For the uninstaller:
; a confirmation, then the progress.
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

; The key of the Uninstall list ("Apps & features").
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\decker"
; The identifier Microsoft gives the WebView2 runtime; its `pv` value is the version.
!define WEBVIEW2 "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

; The name of each folder verb in the right-click menu: registry key, then its text, program.
!macro FolderVerb key text program
  WriteRegStr HKCU "Software\Classes\Directory\shell\${key}" "" "${text}"
  WriteRegStr HKCU "Software\Classes\Directory\shell\${key}" "Icon" "$INSTDIR\${program}"
  ; "%1" is the folder that was clicked: the app receives it as its first argument.
  WriteRegStr HKCU "Software\Classes\Directory\shell\${key}\command" "" '"$INSTDIR\${program}" "%1"'
!macroend

; Makes a file ending `ext` open with `program`: the ending names a "ProgID" (a kind of file),
; which carries its description, its icon and the command run on a double-click. "%1" is the
; file; the apps receive it as their first argument. All under HKCU\Software\Classes, so no
; administrator is needed. `OpenWithProgids` adds the program to the "Open with" list.
!macro FileKind ext progid text program
  WriteRegStr HKCU "Software\Classes\${ext}" "" "${progid}"
  WriteRegStr HKCU "Software\Classes\${ext}\OpenWithProgids" "${progid}" ""
  WriteRegStr HKCU "Software\Classes\${progid}" "" "${text}"
  WriteRegStr HKCU "Software\Classes\${progid}\DefaultIcon" "" "$INSTDIR\${program},0"
  WriteRegStr HKCU "Software\Classes\${progid}\shell\open\command" "" '"$INSTDIR\${program}" "%1"'
!macroend

; Tells whether WebView2 is installed (for this person or the whole machine) and, if not,
; lets the person stop. In a silent install (/S) it only goes on.
Function CheckWebView2
  ReadRegStr $0 HKLM "${WEBVIEW2}" "pv"
  ReadRegStr $1 HKCU "${WEBVIEW2}" "pv"
  ${If} $0 == ""
  ${AndIf} $1 == ""
  ${AndIfNot} ${Silent}
    MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "WebView2 was not found on this computer. The decker apps need it to show their windows.$\n$\nInstall the Evergreen runtime from https://developer.microsoft.com/microsoft-edge/webview2/ (it is free).$\n$\nOK installs decker anyway; Cancel stops." IDOK +2
    Abort
  ${EndIf}
FunctionEnd

Section "decker"
  Call CheckWebView2
  SetOutPath "$INSTDIR"
  ; Everything in the staging folder, with its sub-folders (`python\decker`).
  File /r "${STAGING}\*.*"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; One Start menu entry per app.
  CreateShortCut "$SMPROGRAMS\decker Write.lnk" "$INSTDIR\decker-write.exe"
  CreateShortCut "$SMPROGRAMS\decker Stage.lnk" "$INSTDIR\decker-stage.exe"
  CreateShortCut "$SMPROGRAMS\decker Talk.lnk" "$INSTDIR\decker-talk.exe"

  ; Double-click a document or a presentation file.
  !insertmacro FileKind ".dkw" "decker.write.document" "decker document" "decker-write.exe"
  !insertmacro FileKind ".dks" "decker.stage.presentation" "decker presentation" "decker-stage.exe"
  ; Talk is offered under "Open with" for presentations, as a program with its own command.
  WriteRegStr HKCU "Software\Classes\Applications\decker-talk.exe\shell\open\command" "" '"$INSTDIR\decker-talk.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\Applications\decker-talk.exe\SupportedTypes" ".dks" ""
  WriteRegStr HKCU "Software\Classes\.dks\OpenWithList\decker-talk.exe" "" ""

  ; Right-click a folder: open it with Write or Stage.
  !insertmacro FolderVerb "decker.write" "Open folder with decker Write" "decker-write.exe"
  !insertmacro FolderVerb "decker.stage" "Open folder with decker Stage" "decker-stage.exe"
  ; Tell Explorer the associations changed, so icons show without signing out.
  System::Call 'Shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  ; Add the install folder to the PATH of this person. The folder is handed to PowerShell
  ; in an environment variable, so a name with quotes in it cannot break the command.
  ; (`$$` is how NSIS writes a literal `$`.) Setting the variable through .NET also tells
  ; Windows, so new terminals see it. One side effect: entries like %USERPROFILE%\bin in
  ; the person's PATH are saved as the folder they stand for.
  System::Call 'Kernel32::SetEnvironmentVariable(t "DECKER_DIR", t "$INSTDIR")'
  nsExec::ExecToLog `powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$d=$$env:DECKER_DIR; $$p=[Environment]::GetEnvironmentVariable('Path','User'); if(-not $$p){$$p=''}; $$l=@($$p -split ';' | Where-Object {$$_ -ne ''}); if($$l -notcontains $$d){[Environment]::SetEnvironmentVariable('Path',(($$l + $$d) -join ';'),'User')}"`
  Pop $0

  ; The entry of "Apps & features".
  WriteRegStr HKCU "Software\decker" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "decker"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "The decker authors"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\decker-write.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0
SectionEnd

; Undoes everything the section above did, nothing more.
Section "Uninstall"
  Delete "$SMPROGRAMS\decker Write.lnk"
  Delete "$SMPROGRAMS\decker Stage.lnk"
  Delete "$SMPROGRAMS\decker Talk.lnk"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\decker.write"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\decker.stage"
  DeleteRegKey HKCU "Software\Classes\.dkw"
  DeleteRegKey HKCU "Software\Classes\.dks"
  DeleteRegKey HKCU "Software\Classes\decker.write.document"
  DeleteRegKey HKCU "Software\Classes\decker.stage.presentation"
  DeleteRegKey HKCU "Software\Classes\Applications\decker-talk.exe"

  ; Take the install folder out of the PATH again.
  System::Call 'Kernel32::SetEnvironmentVariable(t "DECKER_DIR", t "$INSTDIR")'
  nsExec::ExecToLog `powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$d=$$env:DECKER_DIR; $$p=[Environment]::GetEnvironmentVariable('Path','User'); if($$p){$$l=@($$p -split ';' | Where-Object {$$_ -ne '' -and $$_ -ne $$d}); [Environment]::SetEnvironmentVariable('Path',($$l -join ';'),'User')}"`
  Pop $0

  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "Software\decker"
  ; The install folder is the installer's own (see the top): all of it goes.
  RMDir /r "$INSTDIR"
SectionEnd
