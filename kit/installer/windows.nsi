; The Windows installer of decker: decker Write, decker Stage, decker Talk, decker Library and
; the `decker` command, all one program.
; Made by windows.mjs: `makensis -DVERSION=.. -DSTAGING=.. -DOUT=.. -DICON=.. -DLANGUAGES=.. windows.nsi`.
; NSIS documentation: https://nsis.sourceforge.io/Docs/
;
; Run by CI at each push. See docs/dev/installer.md, "First test on Windows".
;
; What it does, in plain words:
;  - installs for the current person only (no administrator needed) into
;    %LOCALAPPDATA%\Programs\decker, which it owns completely: the uninstaller deletes the
;    whole folder, so the folder is not a choice;
;  - puts the files of ${STAGING} there: `deckerw.exe`, which is every app and every command;
;    `decker.exe`, the small one a terminal starts; the icons; `python\decker_kit`; the notices;
;  - gives `deckerw.exe` a name for each app (`decker-write.exe`...): the same file on the disk;
;  - makes a Start menu entry for each app, with its icon, and two for decker Library:
;    "decker Bibliography" and "decker Notations";
;  - adds the install folder to the person's PATH, so `decker` works in a terminal;
;  - makes `.dkw` files (documents) open in decker Write and `.dks` files (presentations)
;    in decker Stage when double-clicked, with the app's icon; a document may still be a folder, so
;    the right-click menu of folders gets "Open folder with decker Write" and "... Stage" (not Talk:
;    a folder of notes is not told from a presentation, and Talk is reached through "Open with");
;  - offers, under "Open with" only, decker Talk for `.dks`, decker Stage for `.dkl` (layouts), and
;    decker Library for `.bib` and `.toml`: the program that opens these files on a double-click
;    stays as it is;
;  - lists itself in "Apps & features" with an uninstaller.
; It never touches the person's config (%APPDATA%\decker) or their documents.
; It needs WebView2 (the web view the apps draw their windows with). Windows 11 and an
; updated Windows 10 have it; this installer checks and says so if not, and downloads nothing.

Unicode true
!include "LogicLib.nsh"

; The languages of the installer: English first, which is for those it does not have, and the
; translations of decker's interface, in the file windows.mjs writes from them (docs/dev/translating.md).
; Windows' own language chooses.
LoadLanguageFile "${NSISDIR}\Contrib\Language files\English.nlf"
LangString DOCUMENT ${LANG_ENGLISH} "decker document"
LangString PRESENTATION ${LANG_ENGLISH} "decker presentation"
LangString LAYOUTS ${LANG_ENGLISH} "decker layouts"
LangString BIBLIOGRAPHY ${LANG_ENGLISH} "Bibliography"
LangString NOTATIONS ${LANG_ENGLISH} "Notations"
LangString OPEN_IN_WRITE ${LANG_ENGLISH} "Open folder with decker Write"
LangString OPEN_IN_STAGE ${LANG_ENGLISH} "Open folder with decker Stage"
LangString NO_WEBVIEW ${LANG_ENGLISH} "WebView2 is missing. The decker apps need it to open.$\n$\nInstall the Evergreen runtime from https://developer.microsoft.com/microsoft-edge/webview2/ (it is free).$\n$\nClick OK to install decker anyway, or Cancel to stop."
LangString RUNNING ${LANG_ENGLISH} "decker is running. Close its windows, then click Retry."
LangString STILL_RUNNING ${LANG_ENGLISH} "decker is running."
!include "${LANGUAGES}"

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

; The program: every app and every command. `decker.exe` is only for terminals.
!define PROGRAM "$INSTDIR\deckerw.exe"

; Gives the program one more name, `decker-<word>.exe`, for an app. Windows tells apps apart by the
; file of the program: the buttons of the taskbar, the list "Open with" (which shows a program once,
; whatever it is started with). Two names of one file (a "hard link") are two programs for it and
; take no room. Where the disk has no such links, a copy.
!macro NameFor word
  Delete "$INSTDIR\decker-${word}.exe"
  System::Call 'Kernel32::CreateHardLinkW(w "$INSTDIR\decker-${word}.exe", w "${PROGRAM}", p 0) i.r0'
  ${If} $0 == 0
    CopyFiles /SILENT "${PROGRAM}" "$INSTDIR\decker-${word}.exe"
  ${EndIf}
!macroend

; An entry in the right-click menu of folders: its registry key, its text, the word of the app.
!macro FolderVerb key text word
  WriteRegStr HKCU "Software\Classes\Directory\shell\${key}" "" "${text}"
  WriteRegStr HKCU "Software\Classes\Directory\shell\${key}" "Icon" "$INSTDIR\${word}.ico"
  ; "%1" is the folder that was clicked: the app receives it as its first argument.
  WriteRegStr HKCU "Software\Classes\Directory\shell\${key}\command" "" '"$INSTDIR\decker-${word}.exe" "%1"'
!macroend

; Offers an app for the files ending in `ext`, under "Open with". The ending names a "ProgID" (a kind
; of file as one app sees it), which has the description and the icon of the file, the command that
; opens it ("%1" is the file) and the name of the app: without it Windows would show the one written
; in the program, the same for all. All under HKCU\Software\Classes, so no administrator is needed.
!macro OfferFor ext progid text picture word name
  WriteRegStr HKCU "Software\Classes\${ext}\OpenWithProgids" "${progid}" ""
  WriteRegStr HKCU "Software\Classes\${progid}" "" "${text}"
  WriteRegStr HKCU "Software\Classes\${progid}\DefaultIcon" "" "$INSTDIR\${picture}"
  WriteRegStr HKCU "Software\Classes\${progid}\Application" "ApplicationName" "${name}"
  WriteRegStr HKCU "Software\Classes\${progid}\Application" "ApplicationIcon" "$INSTDIR\${picture}"
  WriteRegStr HKCU "Software\Classes\${progid}\shell\open\command" "" '"$INSTDIR\decker-${word}.exe" "%1"'
!macroend

; As above, and the app is also the one of a double-click.
!macro OpenWith ext progid text picture word name
  !insertmacro OfferFor "${ext}" "${progid}" "${text}" "${picture}" "${word}" "${name}"
  WriteRegStr HKCU "Software\Classes\${ext}" "" "${progid}"
!macroend

; Takes an offer back. Other programs write under the same ending: only what is decker's goes.
!macro WithdrawFor ext progid
  DeleteRegKey HKCU "Software\Classes\${progid}"
  DeleteRegValue HKCU "Software\Classes\${ext}\OpenWithProgids" "${progid}"
  DeleteRegKey /ifempty HKCU "Software\Classes\${ext}\OpenWithProgids"
  DeleteRegKey /ifempty HKCU "Software\Classes\${ext}"
!macroend

; Tells whether WebView2 is installed (for this person or the whole machine) and, if not,
; lets the person stop. In a silent install (/S) it only goes on.
Function CheckWebView2
  ReadRegStr $0 HKLM "${WEBVIEW2}" "pv"
  ReadRegStr $1 HKCU "${WEBVIEW2}" "pv"
  ${If} $0 == ""
  ${AndIf} $1 == ""
  ${AndIfNot} ${Silent}
    MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "$(NO_WEBVIEW)" IDOK +2
    Abort
  ${EndIf}
FunctionEnd

; Takes away the programs and the Python package of an earlier version. An app that runs holds the
; program: it must be closed first.
Function LeaveEarlier
  ${DoWhile} ${FileExists} "${PROGRAM}"
    ClearErrors
    Delete "${PROGRAM}"
    ${If} ${Errors}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(RUNNING)" /SD IDCANCEL IDRETRY +2
      Abort "$(STILL_RUNNING)"
    ${EndIf}
  ${Loop}
  Delete "$INSTDIR\decker*.exe"
  RMDir /r "$INSTDIR\python"
  Delete "$INSTDIR\python-runtime.zip"
FunctionEnd

Section "decker"
  Call CheckWebView2
  Call LeaveEarlier
  SetOutPath "$INSTDIR"
  ; Everything in the staging folder, with its sub-folders (`python\decker_kit`).
  File /r "${STAGING}\*.*"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  !insertmacro NameFor "write"
  !insertmacro NameFor "stage"
  !insertmacro NameFor "talk"
  !insertmacro NameFor "library"

  ; decker Library has two entries: the word it is started with says which library to show.
  CreateShortCut "$SMPROGRAMS\decker Write.lnk" "$INSTDIR\decker-write.exe" "" "$INSTDIR\write.ico"
  CreateShortCut "$SMPROGRAMS\decker Stage.lnk" "$INSTDIR\decker-stage.exe" "" "$INSTDIR\stage.ico"
  CreateShortCut "$SMPROGRAMS\decker Talk.lnk" "$INSTDIR\decker-talk.exe" "" "$INSTDIR\talk.ico"
  CreateShortCut "$SMPROGRAMS\decker Bibliography.lnk" "$INSTDIR\decker-library.exe" "bibliography" "$INSTDIR\bibliography.ico"
  CreateShortCut "$SMPROGRAMS\decker Notations.lnk" "$INSTDIR\decker-library.exe" "notations" "$INSTDIR\notations.ico"

  ; Double-click a document or a presentation file.
  !insertmacro OpenWith ".dkw" "decker.write.document" "$(DOCUMENT)" "write.ico" "write" "decker Write"
  !insertmacro OpenWith ".dks" "decker.stage.presentation" "$(PRESENTATION)" "stage.ico" "stage" "decker Stage"
  ; Only offered: the default value of the ending is not written, so the program the person uses for
  ; these files keeps them.
  !insertmacro OfferFor ".dks" "decker.talk.presentation" "$(PRESENTATION)" "talk.ico" "talk" "decker Talk"
  !insertmacro OfferFor ".dkl" "decker.stage.layouts" "$(LAYOUTS)" "stage.ico" "stage" "decker Stage"
  !insertmacro OfferFor ".bib" "decker.library.bibliography" "$(BIBLIOGRAPHY)" "bibliography.ico" "library" "decker Library"
  !insertmacro OfferFor ".toml" "decker.library.notations" "$(NOTATIONS)" "notations.ico" "library" "decker Library"

  ; Right-click a folder: open it with Write or Stage.
  !insertmacro FolderVerb "decker.write" "$(OPEN_IN_WRITE)" "write"
  !insertmacro FolderVerb "decker.stage" "$(OPEN_IN_STAGE)" "stage"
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
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\write.ico"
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
  Delete "$SMPROGRAMS\decker Bibliography.lnk"
  Delete "$SMPROGRAMS\decker Notations.lnk"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\decker.write"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\decker.stage"
  ; The endings `.dkw` and `.dks` are decker's own.
  DeleteRegKey HKCU "Software\Classes\.dkw"
  DeleteRegKey HKCU "Software\Classes\.dks"
  DeleteRegKey HKCU "Software\Classes\decker.write.document"
  DeleteRegKey HKCU "Software\Classes\decker.stage.presentation"
  DeleteRegKey HKCU "Software\Classes\decker.talk.presentation"
  !insertmacro WithdrawFor ".dkl" "decker.stage.layouts"
  !insertmacro WithdrawFor ".bib" "decker.library.bibliography"
  !insertmacro WithdrawFor ".toml" "decker.library.notations"

  ; Take the install folder out of the PATH again.
  System::Call 'Kernel32::SetEnvironmentVariable(t "DECKER_DIR", t "$INSTDIR")'
  nsExec::ExecToLog `powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$d=$$env:DECKER_DIR; $$p=[Environment]::GetEnvironmentVariable('Path','User'); if($$p){$$l=@($$p -split ';' | Where-Object {$$_ -ne '' -and $$_ -ne $$d}); [Environment]::SetEnvironmentVariable('Path',($$l -join ';'),'User')}"`
  Pop $0

  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "Software\decker"
  ; The install folder is the installer's own (see the top): all of it goes.
  RMDir /r "$INSTDIR"
SectionEnd
