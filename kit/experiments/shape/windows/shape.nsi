; Makes a Start-menu entry with an identity (AppUserModelID) of its own, without a plug-in: through
; the COM interfaces of the shell, which NSIS calls with its System plug-in.
Unicode true
!include "LogicLib.nsh"
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"
Name "shape"
OutFile "shape-setup.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\shape"
Page instfiles

; Gives the entry `shortcut` the identity `id`.
!macro Identity shortcut id
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
    ${If} $1 P<> 0
      ${IPersistFile::Load} $1 '("${shortcut}", ${STGM_READWRITE})'
      ${IUnknown::QueryInterface} $0 '("${IID_IPropertyStore}",.r2)'
      ${If} $2 P<> 0
        System::Call 'Oleaut32::SysAllocString(w "${id}") p.r3'
        System::Call '*${SYSSTRUCT_PROPERTYKEY}(${PKEY_AppUserModel_ID})p.r4'
        System::Call '*${SYSSTRUCT_PROPVARIANT}(${VT_BSTR},,&i4 $3)p.r5'
        ${IPropertyStore::SetValue} $2 '($4,$5)'
        System::Call 'Oleaut32::SysFreeString(p r3)'
        System::Free $4
        System::Free $5
        ${IPropertyStore::Commit} $2 ""
        ${IUnknown::Release} $2 ""
        ${IPersistFile::Save} $1 '("${shortcut}",1)'
      ${EndIf}
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
!macroend

Section
  SetOutPath "$INSTDIR"
  File "${PROGRAMS}\decker.exe"
  File "${PROGRAMS}\deckerw.exe"
  CreateShortCut "$SMPROGRAMS\shape Write.lnk" "$INSTDIR\deckerw.exe" "write"
  CreateShortCut "$SMPROGRAMS\shape Stage.lnk" "$INSTDIR\deckerw.exe" "stage"
  ; Two entries of one identity, as the two libraries of one program would have.
  CreateShortCut "$SMPROGRAMS\shape Twin1.lnk" "$INSTDIR\deckerw.exe" "library bibliography"
  CreateShortCut "$SMPROGRAMS\shape Twin2.lnk" "$INSTDIR\deckerw.exe" "library notations"
  !insertmacro Identity "$SMPROGRAMS\shape Twin1.lnk" "org.decker.library"
  !insertmacro Identity "$SMPROGRAMS\shape Twin2.lnk" "org.decker.library"
  !insertmacro Identity "$SMPROGRAMS\shape Write.lnk" "org.decker.write"
  !insertmacro Identity "$SMPROGRAMS\shape Stage.lnk" "org.decker.stage"
SectionEnd
