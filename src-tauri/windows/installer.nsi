; NAS Monitor: Windows setup and uninstaller.
; Custom NSIS template for tauri-bundler at tag tauri-cli-v2.13.0, per user only.
; Based on the standard template of that tag. The bundler writes the standard
; include files and English.nsh next to the rendered script.

Target {{installer_target}}
Unicode {{unicode}}
ManifestDPIAware true
ManifestDPIAwareness PerMonitorV2

!if "{{compression}}" == "none"
  SetCompress off
!else
  SetCompressor /SOLID "{{compression}}"
!endif

{{#if signed_plugins_path}}
!addplugindir "{{signed_plugins_path}}"
{{else}}
{{#each additional_plugins_paths}}
!addplugindir "{{this}}"
{{/each}}
{{/if}}

!include MUI2.nsh
!include FileFunc.nsh
!include x64.nsh
!include WinVer.nsh
!include WordFunc.nsh
!include nsDialogs.nsh
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"

!define MANUFACTURER "{{manufacturer}}"
!define PRODUCTNAME "{{product_name}}"
!define VERSION "{{version}}"
!define VERSIONWITHBUILD "{{version_with_build}}"
!define INSTALLMODE "{{install_mode}}"
!define INSTALLERICON "{{installer_icon}}"
!define SIDEBARIMAGE "{{sidebar_image}}"
!define HEADERIMAGE "{{header_image}}"
!define UNINSTALLERICON "{{uninstaller_icon}}"
!define UNINSTALLERHEADERIMAGE "{{uninstaller_header_image}}"
!define MAINBINARYNAME "{{main_binary_name}}"
!define MAINBINARYSRCPATH "{{main_binary_path}}"
!define BUNDLEID "{{bundle_id}}"
!define COPYRIGHT "{{copyright}}"
!define OUTFILE "{{out_file}}"
!define ARCH "{{arch}}"
!define ALLOWDOWNGRADES "{{allow_downgrades}}"
!define INSTALLWEBVIEW2MODE "{{install_webview2_mode}}"
!define WEBVIEW2INSTALLERARGS "{{webview2_installer_args}}"
!define WEBVIEW2BOOTSTRAPPERPATH "{{webview2_bootstrapper_path}}"
!define WEBVIEW2INSTALLERPATH "{{webview2_installer_path}}"
!define MINIMUMWEBVIEW2VERSION "{{minimum_webview2_version}}"
!define UNINSTALLERSIGNCOMMAND "{{uninstaller_sign_cmd}}"
!define ESTIMATEDSIZE "{{estimated_size}}"
!define HOMEPAGE "{{homepage}}"
!define STARTMENUFOLDER "{{start_menu_folder}}"

!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}"
!define MANUKEY "Software\${MANUFACTURER}"
!define MANUPRODUCTKEY "${MANUKEY}\${PRODUCTNAME}"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define APPROVEDKEY "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
!define EXE "${MAINBINARYNAME}.exe"
!define DATAROAMING "$APPDATA\${BUNDLEID}"
!define DATALOCAL "$LOCALAPPDATA\${BUNDLEID}"
!define LOGDIR "$LOCALAPPDATA\${BUNDLEID}\logs"
; keyring 3 windows-native, generic credential named "user.service"
!define KEYTARGET "nas-agent-key.NAS Monitor"
!define SMLINK "$SMPROGRAMS\${PRODUCTNAME}.lnk"
!define DTLINK "$DESKTOP\${PRODUCTNAME}.lnk"
; room kept free on top of two copies of the program, in KB
!define SPAREKB 51200

!if "${INSTALLMODE}" != "currentUser"
  !error "This template is for installMode currentUser only."
!endif
!if "${STARTMENUFOLDER}" != ""
  !error "This template does not handle startMenuFolder."
!endif

; The exact size and the version of the program being packed, read while compiling
!ifdef NSIS_WIN32_MAKENSIS
  !system 'for %A in ("${MAINBINARYSRCPATH}") do @echo !define MAINSIZE %~zA> mainsize.nsh'
!else
  ; no backslashes here: makensis on Linux turns them into slashes
  !system 'echo "!define MAINSIZE $(wc -c < "${MAINBINARYSRCPATH}" | tr -d " ")" > mainsize.nsh'
!endif
!include "${__FILEDIR__}\mainsize.nsh"
!getdllversion "${MAINBINARYSRCPATH}" SRCVER
!if "${SRCVER1}.${SRCVER2}.${SRCVER3}.${SRCVER4}" != "${VERSIONWITHBUILD}"
  !error "The program says version ${SRCVER1}.${SRCVER2}.${SRCVER3}.${SRCVER4}, the setup says ${VERSIONWITHBUILD}."
!endif

!include "console.nsh"
!include "context.nsh"
!include "shell.nsh"

Name "${PRODUCTNAME}"
BrandingText "${PRODUCTNAME} ${VERSION}"
OutFile "${OUTFILE}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\${PRODUCTNAME}"
ShowInstDetails show
ShowUninstDetails show

VIProductVersion "${VERSIONWITHBUILD}"
VIAddVersionKey "ProductName" "${PRODUCTNAME}"
VIAddVersionKey "FileDescription" "${PRODUCTNAME}"
VIAddVersionKey "LegalCopyright" "${COPYRIGHT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!if "${UNINSTALLERSIGNCOMMAND}" != ""
  !uninstfinalize '${UNINSTALLERSIGNCOMMAND}'
!endif

Var PassiveMode      ; /P
Var UpdateMode       ; /UPDATE
Var NoShortcutMode   ; /NS
Var LaunchArgs       ; /ARGS
Var CmdLineInstallDir

Var Existing         ; 1 when a NAS Monitor 4 or later is installed
Var ExistingVersion
Var Case             ; new, update, repair or older
Var WantDesktop
Var WantStartMenu
Var WantStartup
Var HadStartup
Var ChoicesShown     ; 1 when the person saw the choices page
Var WasRunning
Var SwapStarted
Var MadeFolder
Var OldDisplayVersion
Var Committed
Var LogFile
Var Reason
Var WelcomeText
Var ExistingVersionKind ; read by the standard English.nsh
Var PageDialog
Var BoxDesktop
Var BoxStartMenu
Var BoxStartup
Var ForgetKey
Var RemoveSettings
Var BoxForget
Var BoxSettings

; ------------------------------------------------------------ look
!if "${INSTALLERICON}" != ""
  !define MUI_ICON "${INSTALLERICON}"
!endif
!if "${UNINSTALLERICON}" != ""
  !define MUI_UNICON "${UNINSTALLERICON}"
!endif
!if "${SIDEBARIMAGE}" != ""
  !define MUI_WELCOMEFINISHPAGE_BITMAP "${SIDEBARIMAGE}"
!endif
!if "${HEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE
  !define MUI_HEADERIMAGE_BITMAP "${HEADERIMAGE}"
  !if "${UNINSTALLERHEADERIMAGE}" != ""
    !define MUI_HEADERIMAGE_UNBITMAP "${UNINSTALLERHEADERIMAGE}"
  !else
    !define MUI_HEADERIMAGE_UNBITMAP "${HEADERIMAGE}"
  !endif
!endif
; Switchboard: light neutral grey, copper for the progress bar
!define MUI_BGCOLOR "F3F5F4"
!define MUI_TEXTCOLOR "181B1B"
!define MUI_INSTFILESPAGE_COLORS "8F4F25 F3F5F4"
!define MUI_INSTFILESPAGE_PROGRESSBAR "colored"

; ------------------------------------------------------------ installer pages
!define MUI_WELCOMEPAGE_TITLE "${PRODUCTNAME} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "$WelcomeText"
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE WelcomeLeave
!insertmacro MUI_PAGE_WELCOME

!define MUI_PAGE_CUSTOMFUNCTION_PRE DirectoryPre
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE DirectoryLeave
!insertmacro MUI_PAGE_DIRECTORY

Page custom ChoicesPage ChoicesLeave

!define MUI_FINISHPAGE_NOAUTOCLOSE
!insertmacro MUI_PAGE_INSTFILES

!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Open ${PRODUCTNAME} now"
!define MUI_FINISHPAGE_RUN_FUNCTION RunMainBinary
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_FINISH

; ------------------------------------------------------------ uninstaller pages
UninstPage custom un.ChoicesPage un.ChoicesLeave
!insertmacro MUI_UNPAGE_INSTFILES

{{#each languages}}
!insertmacro MUI_LANGUAGE "{{this}}"
{{/each}}
{{#each language_files}}
  !include "{{this}}"
{{/each}}

; ------------------------------------------------------------ shared pieces
; One line in the log: time, step, result. Never a key or a password.
!macro LogFunctions un
Function ${un}WriteLog
  Exch $0
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  Push $7
  Push $8
  ${${un}GetTime} "" "L" $1 $2 $3 $4 $5 $6 $7
  ClearErrors
  FileOpen $8 "$LogFile" a
  ${IfNot} ${Errors}
    FileSeek $8 0 END
    FileWriteUTF16LE /BOM $8 "$3-$2-$1 $5:$6:$7  $0$\r$\n"
    FileClose $8
  ${EndIf}
  ClearErrors
  Pop $8
  Pop $7
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

; Stack: full path of a program. Leaves the number of running copies, or "unknown".
; Windows Restart Manager matches the exact file, so no other program is touched.
Function ${un}CountRunning
  Exch $9
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
  System::Call 'RSTRTMGR::RmStartSession(*i-1s, i0, w)i.s'
  Pop $0
  Pop $1
  ${If} $0 <> 0
    StrCpy $9 "unknown"
  ${Else}
    System::Call 'RSTRTMGR::RmRegisterResources(ir1, i1, *ws, i0, p0, i0, p0)i.r0' "$9"
    ${If} $0 <> 0
      StrCpy $9 "unknown"
    ${Else}
      System::Call 'RSTRTMGR::RmGetList(ir1, *i.r2, *i.r3, p0, *i.r4)i.r0'
      ${If} $0 = 0
        StrCpy $9 0
      ${ElseIf} $0 = 234
        StrCpy $9 $2
      ${Else}
        StrCpy $9 "unknown"
      ${EndIf}
    ${EndIf}
    System::Call 'RSTRTMGR::RmEndSession(ir1)'
  ${EndIf}
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
  Exch $9
FunctionEnd

; Stack: full path, then flags (0 ask to close, 1 force)
Function ${un}ShutdownFile
  Exch $8
  Exch
  Exch $9
  Push $0
  Push $1
  System::Call 'RSTRTMGR::RmStartSession(*i-1s, i0, w)i.s'
  Pop $0
  Pop $1
  ${If} $0 = 0
    System::Call 'RSTRTMGR::RmRegisterResources(ir1, i1, *ws, i0, p0, i0, p0)i.r0' "$9"
    ${If} $0 = 0
      System::Call 'RSTRTMGR::RmShutdown(ir1, ir8, p0)i.r0'
    ${EndIf}
    System::Call 'RSTRTMGR::RmEndSession(ir1)'
  ${EndIf}
  Pop $1
  Pop $0
  Pop $9
  Pop $8
FunctionEnd

; Stack: full path. Leaves "closed", "notrunning" or "failed".
Function ${un}CloseProgram
  Exch $7
  Push $0
  Push $1
  Push $7
  Call ${un}CountRunning
  Pop $0
  ${If} $0 == "0"
    StrCpy $7 "notrunning"
  ${Else}
    Push $7
    Push 0
    Call ${un}ShutdownFile
    StrCpy $1 0
    ${Do}
      Push $7
      Call ${un}CountRunning
      Pop $0
      ${If} $0 == "0"
        ${ExitDo}
      ${EndIf}
      Sleep 1000
      IntOp $1 $1 + 1
    ${LoopUntil} $1 >= 5
    ${If} $0 != "0"
      Push "Closing: the program stayed open, forcing it"
      Call ${un}WriteLog
      Push $7
      Push 1
      Call ${un}ShutdownFile
      Sleep 1000
      Push $7
      Call ${un}CountRunning
      Pop $0
    ${EndIf}
    ${If} $0 == "0"
      StrCpy $7 "closed"
    ${Else}
      StrCpy $7 "failed"
    ${EndIf}
  ${EndIf}
  Pop $1
  Pop $0
  Exch $7
FunctionEnd

Function ${un}OneSetupOnly
  System::Call 'kernel32::CreateMutex(p0, i0, t "${BUNDLEID}.setup")p.r0 ?e'
  Pop $1
  ${If} $1 = 183
    MessageBox MB_OK|MB_ICONEXCLAMATION "Another ${PRODUCTNAME} setup is already open. Close it first." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
FunctionEnd
!macroend

!insertmacro GetTime
!insertmacro un.GetTime
!insertmacro LogFunctions ""
!insertmacro LogFunctions "un."

!macro Log text
  Push "${text}"
  Call WriteLog
!macroend
!macro UnLog text
  Push "${text}"
  Call un.WriteLog
!macroend
; A named step: shown above the progress bar and written to the log
!macro Step text
  SetDetailsPrint both
  DetailPrint "${text}"
  SetDetailsPrint none
  !insertmacro Log "${text}"
!macroend
!macro UnStep text
  SetDetailsPrint both
  DetailPrint "${text}"
  SetDetailsPrint none
  !insertmacro UnLog "${text}"
!macroend

; ------------------------------------------------------------ installer start
!macro ReadFileVersion file out
  ClearErrors
  GetDLLVersion "${file}" $R0 $R1
  ${If} ${Errors}
    StrCpy ${out} ""
  ${Else}
    IntOp $R2 $R0 >> 16
    IntOp $R3 $R0 & 0xFFFF
    IntOp $R4 $R1 >> 16
    IntOp $R5 $R1 & 0xFFFF
    StrCpy ${out} "$R2.$R3.$R4.$R5"
  ${EndIf}
!macroend

Function .onInit
  ${GetOptions} $CMDLINE "/P" $R0
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $CMDLINE "/NS" $R0
  ${IfNot} ${Errors}
    StrCpy $NoShortcutMode 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $CMDLINE "/UPDATE" $R0
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}
  ClearErrors

  !insertmacro SetContext
  Call OneSetupOnly

  CreateDirectory "${LOGDIR}"
  StrCpy $LogFile "${LOGDIR}\setup.log"
  ; the command line is not logged: /ARGS could carry anything
  !insertmacro Log "---- Setup ${VERSION} started. Passive [$PassiveMode] update [$UpdateMode] no shortcuts [$NoShortcutMode]"

  ; Windows 10 or later, 64 bit
  ${IfNot} ${AtLeastWin10}
  ${OrIfNot} ${RunningX64}
    !insertmacro Log "Checking Windows: not Windows 10 or later, 64 bit. Stopped."
    MessageBox MB_OK|MB_ICONSTOP "${PRODUCTNAME} needs Windows 10 or later, 64 bit. Nothing was changed." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}

  ; A folder given with /D= replaces the default
  ${If} $INSTDIR != "$LOCALAPPDATA\${PRODUCTNAME}"
    StrCpy $CmdLineInstallDir $INSTDIR
  ${EndIf}

  ; Is there an installed version? The program file must really be there.
  StrCpy $Existing 0
  ReadRegStr $R6 HKCU "${MANUPRODUCTKEY}" ""
  ${If} $R6 != ""
  ${AndIf} ${FileExists} "$R6\${EXE}"
    StrCpy $Existing 1
  ${ElseIf} $R6 != ""
  ${AndIf} ${FileExists} "$R6\${EXE}.old"
    StrCpy $Existing 1
  ${ElseIf} ${FileExists} "$LOCALAPPDATA\${PRODUCTNAME}\${EXE}"
    StrCpy $R6 "$LOCALAPPDATA\${PRODUCTNAME}"
    StrCpy $Existing 1
  ${EndIf}

  ${If} $Existing = 1
    ; an installed copy stays where it is
    StrCpy $INSTDIR $R6
    ${If} $CmdLineInstallDir != ""
    ${AndIf} $CmdLineInstallDir != $R6
      !insertmacro Log "Folder from /D= not used: already installed in $R6"
    ${EndIf}
  ${ElseIf} $CmdLineInstallDir == ""
  ${AndIf} $R6 != ""
    StrCpy $INSTDIR $R6
  ${EndIf}

  StrCpy $Case "new"
  ${If} $Existing = 1
    !insertmacro ReadFileVersion "$INSTDIR\${EXE}" $ExistingVersion
    ${If} $ExistingVersion == ""
      StrCpy $Case "repair"
    ${Else}
      ${VersionCompare} "${VERSIONWITHBUILD}" "$ExistingVersion" $R7
      ${If} $R7 = 0
        StrCpy $Case "repair"
      ${ElseIf} $R7 = 1
        StrCpy $Case "update"
      ${Else}
        StrCpy $Case "older"
      ${EndIf}
    ${EndIf}
  ${EndIf}
  ; 4.3.0.0 reads better as 4.3.0
  StrCpy $R8 $ExistingVersion "" -2
  ${If} $R8 == ".0"
    StrCpy $ExistingVersion $ExistingVersion -2
  ${EndIf}
  !insertmacro Log "Case: $Case. Installed version: $ExistingVersion. Folder: $INSTDIR"

  !if "${ALLOWDOWNGRADES}" == "false"
    ${If} $Case == "older"
      !insertmacro Log "Older version refused: downgrades are off."
      !insertmacro WriteErrorToConsole "A newer ${PRODUCTNAME} is installed. Nothing was changed.$\n"
      MessageBox MB_OK|MB_ICONSTOP "A newer ${PRODUCTNAME} is installed. Nothing was changed." /SD IDOK
      SetErrorLevel 2
      Abort
    ${EndIf}
  !endif

  ; The choices as they are now. A new install gets both shortcuts.
  StrCpy $HadStartup 0
  ClearErrors
  ReadRegStr $R8 HKCU "${RUNKEY}" "${PRODUCTNAME}"
  ${IfNot} ${Errors}
    StrCpy $HadStartup 1
  ${EndIf}
  ClearErrors
  StrCpy $WantStartup $HadStartup
  StrCpy $WantDesktop 1
  StrCpy $WantStartMenu 1
  ${If} $Existing = 1
    ${IfNot} ${FileExists} "${DTLINK}"
      StrCpy $WantDesktop 0
    ${EndIf}
    ${IfNot} ${FileExists} "${SMLINK}"
      StrCpy $WantStartMenu 0
    ${EndIf}
  ${EndIf}
  StrCpy $ChoicesShown 0

  ${If} $Case == "new"
    StrCpy $WelcomeText "This installs ${PRODUCTNAME} ${VERSION} for you only.$\r$\n$\r$\nSetup checks the new program before it counts."
  ${ElseIf} $Case == "update"
    StrCpy $WelcomeText "${PRODUCTNAME} $ExistingVersion is installed. This updates it to ${VERSION}.$\r$\n$\r$\nYour folder, settings and agent key stay."
  ${ElseIf} $Case == "repair"
    StrCpy $WelcomeText "${PRODUCTNAME} ${VERSION} is already installed. This repairs it.$\r$\n$\r$\nYour folder, settings and agent key stay."
  ${Else}
    StrCpy $WelcomeText "This setup is older than what you have.$\r$\n$\r$\nInstalled: $ExistingVersion$\r$\nThis setup: ${VERSION}$\r$\n$\r$\nSetup will ask before it goes on."
  ${EndIf}
  StrCpy $ExistingVersionKind ""
FunctionEnd

Function WelcomeLeave
  ${If} $Case == "older"
    MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2 "Replace version $ExistingVersion with the older ${VERSION}?" /SD IDNO IDYES go
    !insertmacro Log "Older version: the person said no."
    Quit
    go:
    !insertmacro Log "Older version: the person said yes."
  ${EndIf}
FunctionEnd

; Stack: folder, parent. Leaves 1 when the folder is the parent or inside it.
Function IsInside
  Exch $1
  Exch
  Exch $0
  Push $2
  Push $3
  StrLen $2 $1
  StrCpy $3 $0 $2
  ${If} $3 == $1
    StrCpy $3 $0 1 $2
    ${If} $3 == ""
    ${OrIf} $3 == "\"
      StrCpy $0 1
    ${Else}
      StrCpy $0 0
    ${EndIf}
  ${Else}
    StrCpy $0 0
  ${EndIf}
  Pop $3
  Pop $2
  Exch
  Pop $1
  Exch $0
FunctionEnd

!macro RefuseInside parent
  Push $INSTDIR
  Push "${parent}"
  Call IsInside
  Pop $R0
  ${If} $R0 = 1
    StrCpy $Reason "Choose another folder: this one belongs to ${PRODUCTNAME} settings."
  ${EndIf}
!macroend

; Folder and free space. Sets $Reason when setup must not go on.
Function CheckFolder
  StrCpy $Reason ""
  !insertmacro RefuseInside "${DATAROAMING}"
  !insertmacro RefuseInside "${DATALOCAL}"
  !insertmacro RefuseInside "$APPDATA\${PRODUCTNAME}"
  ; never take over another program's uninstaller
  ${If} $Existing <> 1
  ${AndIf} ${FileExists} "$INSTDIR\uninstall.exe"
  ${AndIfNot} ${FileExists} "$INSTDIR\${EXE}"
    StrCpy $Reason "Choose an empty folder: this one has another program's uninstaller."
  ${EndIf}
  ${If} $Reason == ""
    ${GetRoot} "$INSTDIR" $R1
    ClearErrors
    ${DriveSpace} "$R1\" "/D=F /S=K" $R2
    ${If} ${Errors}
      !insertmacro Log "Free disk space: could not be read for $R1"
      ClearErrors
    ${Else}
      IntOp $R3 ${ESTIMATEDSIZE} * 2
      IntOp $R3 $R3 + ${SPAREKB}
      !insertmacro Log "Free disk space on $R1: $R2 KB, needed $R3 KB"
      ${If} $R2 L< $R3
        StrCpy $Reason "Not enough free space on $R1. Free some space and run setup again."
      ${EndIf}
    ${EndIf}
  ${EndIf}
FunctionEnd

Function DirectoryPre
  ${If} $PassiveMode = 1
  ${OrIf} $Existing = 1
    Abort
  ${EndIf}
FunctionEnd

Function DirectoryLeave
  Call CheckFolder
  ${If} $Reason != ""
    MessageBox MB_OK|MB_ICONEXCLAMATION "$Reason" /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

!macro Box var text y checked
  ${NSD_CreateCheckbox} 0 ${y} 100% 12u "${text}"
  Pop ${var}
  SetCtlColors ${var} "" transparent
  ${If} ${checked} = 1
    ${NSD_Check} ${var}
  ${EndIf}
!macroend

Function ChoicesPage
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "Choices" "Folder: $INSTDIR"
  nsDialogs::Create 1018
  Pop $PageDialog
  !insertmacro Box $BoxStartMenu "Start menu shortcut (Windows notices need it)" 0 $WantStartMenu
  !insertmacro Box $BoxDesktop "Desktop shortcut" 18u $WantDesktop
  !insertmacro Box $BoxStartup "Start with Windows, hidden beside the clock" 36u $WantStartup
  ${If} $NoShortcutMode = 1
    EnableWindow $BoxStartMenu 0
    EnableWindow $BoxDesktop 0
  ${EndIf}
  GetDlgItem $R0 $HWNDPARENT 1
  SendMessage $R0 ${WM_SETTEXT} 0 "STR:Install"
  nsDialogs::Show
FunctionEnd

Function ChoicesLeave
  ${NSD_GetState} $BoxStartMenu $WantStartMenu
  ${NSD_GetState} $BoxDesktop $WantDesktop
  ${NSD_GetState} $BoxStartup $WantStartup
  StrCpy $ChoicesShown 1
FunctionEnd

; ------------------------------------------------------------ safe swap
; Every file of the program goes through: .new beside, check, old to .old, new in place
!macro Recover rel
  ${IfNot} ${FileExists} "$INSTDIR\${rel}"
  ${AndIf} ${FileExists} "$INSTDIR\${rel}.old"
    Rename "$INSTDIR\${rel}.old" "$INSTDIR\${rel}"
    !insertmacro Log "Put back a file left by an interrupted setup: ${rel}"
  ${EndIf}
!macroend
!macro RemoveStaged rel
  Delete "$INSTDIR\${rel}.new"
!macroend
!macro ClearOld rel
  Delete "$INSTDIR\${rel}.old"
  ${If} ${FileExists} "$INSTDIR\${rel}.old"
    StrCpy $Reason "An old copy of ${rel} is in use. Restart Windows and run setup again. Nothing was changed."
  ${EndIf}
!macroend
!macro Swap rel
  ${If} $Reason == ""
    ClearErrors
    ${If} ${FileExists} "$INSTDIR\${rel}"
      Rename "$INSTDIR\${rel}" "$INSTDIR\${rel}.old"
    ${EndIf}
    ${IfNot} ${Errors}
      Rename "$INSTDIR\${rel}.new" "$INSTDIR\${rel}"
    ${EndIf}
    ${If} ${Errors}
      StrCpy $Reason "Windows would not replace ${rel}, so your old version was put back."
    ${EndIf}
  ${EndIf}
!macroend
; .old files here are from this run only (ClearOld ran first). On a new install a file is
; deleted only when its .new is gone, so only when setup itself put it there.
!macro Restore rel
  ${If} ${FileExists} "$INSTDIR\${rel}.old"
    Delete "$INSTDIR\${rel}"
    Rename "$INSTDIR\${rel}.old" "$INSTDIR\${rel}"
  ${ElseIf} $Existing <> 1
  ${AndIfNot} ${FileExists} "$INSTDIR\${rel}.new"
    Delete "$INSTDIR\${rel}"
  ${EndIf}
  Delete "$INSTDIR\${rel}.new"
!macroend

Function RemoveStagedFiles
  !insertmacro RemoveStaged "${EXE}"
  !insertmacro RemoveStaged "uninstall.exe"
  {{#each resources}}
  !insertmacro RemoveStaged "{{this.[1]}}"
  {{/each}}
  {{#each binaries}}
  !insertmacro RemoveStaged "{{this}}"
  {{/each}}
  ; only a folder this run made, and only when empty
  ${If} $MadeFolder = 1
    SetOutPath "$TEMP"
    RMDir "$INSTDIR"
  ${EndIf}
FunctionEnd

Function RestoreOldVersion
  !insertmacro Restore "${EXE}"
  !insertmacro Restore "uninstall.exe"
  {{#each resources}}
  !insertmacro Restore "{{this.[1]}}"
  {{/each}}
  {{#each binaries}}
  !insertmacro Restore "{{this}}"
  {{/each}}
  ; only a folder this run made, and only when empty
  ${If} $MadeFolder = 1
    SetOutPath "$TEMP"
    RMDir "$INSTDIR"
  ${EndIf}
FunctionEnd

; Stops the setup with one plain sentence. Call only with $Reason set.
Function Fail
  SetDetailsPrint both
  ${If} $SwapStarted = 1
  ${AndIf} $Committed <> 1
    Call RestoreOldVersion
    !insertmacro Log "Old files put back."
  ${Else}
    Call RemoveStagedFiles
  ${EndIf}
  !insertmacro Log "FAILED: $Reason"
  SetErrorLevel 2
  ${If} ${Silent}
    !insertmacro WriteErrorToConsole "$Reason$\n"
  ${Else}
    MessageBox MB_OK|MB_ICONSTOP "$Reason" /SD IDOK
  ${EndIf}
  Abort "$Reason"
FunctionEnd
!macro FailIfReason
  ${If} $Reason != ""
    Call Fail
  ${EndIf}
!macroend

; ------------------------------------------------------------ install
Section "-Checks"
  SetDetailsPrint none
  !insertmacro Step "Checking Windows"
  Call CheckFolder
  !insertmacro FailIfReason
  SetDetailsPrint both
SectionEnd

; The standard WebView2 handling, before any file of the app changes
!include "webview2.nsh"

Section "-Install"
  SetDetailsPrint none
  SetOverwrite try
  ${IfNot} ${FileExists} "$INSTDIR\*.*"
    StrCpy $MadeFolder 1
  ${EndIf}
  ClearErrors
  SetOutPath "$INSTDIR"
  ${If} ${Errors}
    StrCpy $Reason "Setup cannot create the folder $INSTDIR. Nothing was changed."
  ${EndIf}
  !insertmacro FailIfReason

  !insertmacro Recover "${EXE}"
  !insertmacro Recover "uninstall.exe"
  {{#each resources}}
  !insertmacro Recover "{{this.[1]}}"
  {{/each}}
  {{#each binaries}}
  !insertmacro Recover "{{this}}"
  {{/each}}

  !insertmacro Step "Copying the new version"
  ClearErrors
  File "/oname=${EXE}.new" "${MAINBINARYSRCPATH}"
  {{#each resources_dirs}}
  CreateDirectory "$INSTDIR\\{{this}}"
  {{/each}}
  {{#each resources}}
  File /a "/oname={{this.[1]}}.new" "{{no-escape @key}}"
  {{/each}}
  {{#each binaries}}
  File /a "/oname={{this}}.new" "{{no-escape @key}}"
  {{/each}}
  WriteUninstaller "$INSTDIR\uninstall.exe.new"
  ${If} ${Errors}
    StrCpy $Reason "The new files could not be copied, so nothing was changed."
  ${EndIf}
  !insertmacro FailIfReason

  !insertmacro Step "Checking the new program"
  ${IfNot} ${FileExists} "$INSTDIR\${EXE}.new"
  ${OrIfNot} ${FileExists} "$INSTDIR\uninstall.exe.new"
    StrCpy $Reason "A new file is missing (an antivirus may have taken it), so nothing was changed."
  ${EndIf}
  !insertmacro FailIfReason
  ClearErrors
  FileOpen $R0 "$INSTDIR\${EXE}.new" r
  FileSeek $R0 0 END $R1
  FileClose $R0
  ${If} ${Errors}
  ${OrIf} $R1 <> ${MAINSIZE}
    StrCpy $Reason "The new program has the wrong size, so nothing was changed."
  ${EndIf}
  !insertmacro FailIfReason
  !insertmacro ReadFileVersion "$INSTDIR\${EXE}.new" $R6
  ${If} $R6 != "${VERSIONWITHBUILD}"
    StrCpy $Reason "The new program says version $R6 and not ${VERSION}, so nothing was changed."
  ${EndIf}
  !insertmacro FailIfReason
  !insertmacro Log "New program checked: $R1 bytes, version $R6"

  !insertmacro Step "Closing NAS Monitor"
  Push "$INSTDIR\${EXE}"
  Call CloseProgram
  Pop $R0
  !insertmacro Log "Closing NAS Monitor: $R0"
  ${If} $R0 == "failed"
    StrCpy $Reason "NAS Monitor would not close. Quit it from its icon and run setup again."
  ${ElseIf} $R0 == "closed"
    StrCpy $WasRunning 1
  ${EndIf}
  !insertmacro FailIfReason

  !insertmacro Step "Keeping the old version"
  !insertmacro ClearOld "${EXE}"
  !insertmacro ClearOld "uninstall.exe"
  {{#each resources}}
  !insertmacro ClearOld "{{this.[1]}}"
  {{/each}}
  {{#each binaries}}
  !insertmacro ClearOld "{{this}}"
  {{/each}}
  !insertmacro FailIfReason

  !insertmacro Step "Putting the new version in place"
  StrCpy $SwapStarted 1
  !insertmacro Swap "${EXE}"
  !insertmacro Swap "uninstall.exe"
  {{#each resources}}
  !insertmacro Swap "{{this.[1]}}"
  {{/each}}
  {{#each binaries}}
  !insertmacro Swap "{{this}}"
  {{/each}}
  !insertmacro FailIfReason
  !insertmacro ReadFileVersion "$INSTDIR\${EXE}" $R6
  ${If} $R6 != "${VERSIONWITHBUILD}"
    StrCpy $Reason "The new program did not stay in place, so your old version was put back."
  ${EndIf}
  !insertmacro FailIfReason

  !insertmacro Step "Writing the Windows entry"
  ReadRegStr $OldDisplayVersion HKCU "${UNINSTKEY}" "DisplayVersion"
  ClearErrors
  WriteRegStr HKCU "${MANUPRODUCTKEY}" "" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "MainBinaryName" "${EXE}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${PRODUCTNAME}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$\"$INSTDIR\${EXE}$\""
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "${MANUFACTURER}"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" "1"
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" "1"
  IntFmt $R0 "0x%08X" ${ESTIMATEDSIZE}
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" "$R0"
  !if "${HOMEPAGE}" != ""
    WriteRegStr HKCU "${UNINSTKEY}" "URLInfoAbout" "${HOMEPAGE}"
    WriteRegStr HKCU "${UNINSTKEY}" "URLUpdateInfo" "${HOMEPAGE}"
    WriteRegStr HKCU "${UNINSTKEY}" "HelpLink" "${HOMEPAGE}"
  !endif
  ${If} ${Errors}
    StrCpy $Reason "Windows would not save the app entry, so setup was undone."
    ${If} $Existing = 1
      WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "$OldDisplayVersion"
    ${Else}
      DeleteRegKey HKCU "${UNINSTKEY}"
      DeleteRegValue HKCU "${MANUPRODUCTKEY}" ""
    ${EndIf}
    !insertmacro FailIfReason
  ${EndIf}
  ClearErrors
  DeleteRegValue HKCU "${UNINSTKEY}" "QuietUninstallString"
  ClearErrors
  StrCpy $Committed 1

  Call MakeShortcuts
  Call ApplyStartup

  !insertmacro Step "Finished"
  !insertmacro Log "OK: ${PRODUCTNAME} ${VERSION} is installed in $INSTDIR"
  SetDetailsPrint both
  ${If} $PassiveMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd

; ------------------------------------------------------------ shortcuts and startup
; want: the box.
!macro OneShortcut link want label
  StrCpy $R9 0
  ${If} ${FileExists} "${link}"
    !insertmacro IsShortcutTarget "${link}" "$INSTDIR\${EXE}"
    Pop $R9
  ${EndIf}
  StrCpy $R7 "keep"
  ${If} $NoShortcutMode <> 1
  ${AndIf} $UpdateMode <> 1
    ${If} $ChoicesShown = 1
      ${If} ${want} = 1
        StrCpy $R7 "make"
      ${Else}
        StrCpy $R7 "remove"
      ${EndIf}
    ${ElseIf} $Existing <> 1
      StrCpy $R7 "make"
    ${EndIf}
  ${EndIf}
  ; a shortcut that was there and was ours is refreshed
  ${If} $R7 == "keep"
    ${If} $R9 = 1
      StrCpy $R7 "make"
    ${EndIf}
  ${EndIf}
  ${If} $R7 == "make"
    ClearErrors
    CreateShortcut "${link}" "$INSTDIR\${EXE}"
    ${If} ${Errors}
      !insertmacro Log "WARNING: ${label} shortcut could not be made"
      ClearErrors
    ${Else}
      !insertmacro SetLnkAppUserModelId "${link}"
      !insertmacro Log "${label} shortcut: made"
    ${EndIf}
  ${ElseIf} $R7 == "remove"
    ${If} $R9 = 1
      !insertmacro UnpinShortcut "${link}"
      Delete "${link}"
      !insertmacro Log "${label} shortcut: removed"
    ${EndIf}
  ${EndIf}
!macroend

Function MakeShortcuts
  !insertmacro Step "Shortcuts"
  !insertmacro OneShortcut "${SMLINK}" $WantStartMenu "Start menu"
  !insertmacro OneShortcut "${DTLINK}" $WantDesktop "Desktop"
FunctionEnd

Function ApplyStartup
  ${If} $WantStartup = 1
    !insertmacro Step "Start with Windows"
    ; same name and argument as tauri-plugin-autostart
    WriteRegStr HKCU "${RUNKEY}" "${PRODUCTNAME}" "$\"$INSTDIR\${EXE}$\" --hidden"
    ; newly asked for: clear an old "disabled" mark from Task Manager
    ${If} $HadStartup <> 1
      DeleteRegValue HKCU "${APPROVEDKEY}" "${PRODUCTNAME}"
    ${EndIf}
  ${ElseIf} $ChoicesShown = 1
  ${AndIf} $HadStartup = 1
    DeleteRegValue HKCU "${RUNKEY}" "${PRODUCTNAME}"
    DeleteRegValue HKCU "${APPROVEDKEY}" "${PRODUCTNAME}"
    !insertmacro Log "Start with Windows: off"
  ${EndIf}
  ClearErrors
FunctionEnd

; ------------------------------------------------------------ installer end
Function RunMainBinary
  nsis_tauri_utils::RunAsUser "$INSTDIR\${EXE}" ""
FunctionEnd

Function .onInstSuccess
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    ClearErrors
    ${GetOptions} $CMDLINE "/R" $LaunchArgs
    ${IfNot} ${Errors}
      ClearErrors
      ${GetOptions} $CMDLINE "/ARGS" $LaunchArgs
      nsis_tauri_utils::RunAsUser "$INSTDIR\${EXE}" "$LaunchArgs"
    ${EndIf}
  ${EndIf}
FunctionEnd

; It was running before a failed setup: start the old one again
Function .onInstFailed
  !insertmacro Log "Setup stopped before the end."
  ${If} $WasRunning = 1
  ${AndIf} ${FileExists} "$INSTDIR\${EXE}"
    nsis_tauri_utils::RunAsUser "$INSTDIR\${EXE}" "--hidden"
    !insertmacro Log "Started the installed NAS Monitor again."
  ${EndIf}
FunctionEnd

Function SkipIfPassive
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
FunctionEnd

; ------------------------------------------------------------ uninstaller
Function un.onInit
  !insertmacro SetContext
  Call un.OneSetupOnly
  ${un.GetOptions} $CMDLINE "/P" $R0
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}
  ClearErrors
  ${un.GetOptions} $CMDLINE "/UPDATE" $R0
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}
  ClearErrors
  StrCpy $ForgetKey 0
  StrCpy $RemoveSettings 0
  ${un.GetOptions} $CMDLINE "/DELETEAPPDATA" $R0
  ${IfNot} ${Errors}
    StrCpy $RemoveSettings 1
  ${EndIf}
  ClearErrors
FunctionEnd

Function un.ChoicesPage
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "Uninstall ${PRODUCTNAME}" "$INSTDIR"
  nsDialogs::Create 1018
  Pop $PageDialog
  ${NSD_CreateLabel} 0 0 100% 24u "Removed: the program, its shortcuts, start with Windows and its entry in Windows."
  Pop $R0
  ${NSD_CreateLabel} 0 26u 100% 34u "Kept: your settings and agent key, unless you tick a box. Always kept: themes in Documents, saved reports, other files in the folder."
  Pop $R0
  !insertmacro Box $BoxForget "Also forget the agent key" 68u $ForgetKey
  !insertmacro Box $BoxSettings "Also remove my settings and setup logs" 86u $RemoveSettings
  GetDlgItem $R0 $HWNDPARENT 1
  SendMessage $R0 ${WM_SETTEXT} 0 "STR:Uninstall"
  nsDialogs::Show
FunctionEnd

Function un.ChoicesLeave
  ${NSD_GetState} $BoxForget $ForgetKey
  ${NSD_GetState} $BoxSettings $RemoveSettings
FunctionEnd

!macro UnFile rel
  Delete "$INSTDIR\${rel}"
  Delete "$INSTDIR\${rel}.old"
  Delete "$INSTDIR\${rel}.new"
!macroend

!macro UnShortcut link
  !insertmacro IsShortcutTarget "${link}" "$INSTDIR\${EXE}"
  Pop $R9
  ${If} $R9 = 1
    !insertmacro UnpinShortcut "${link}"
    Delete "${link}"
    !insertmacro UnLog "Removed shortcut ${link}"
  ${EndIf}
!macroend

Section "Uninstall"
  SetDetailsPrint none
  ${If} $RemoveSettings = 1
  ${AndIf} $UpdateMode <> 1
    ; the usual log folder is about to go
    StrCpy $LogFile "$TEMP\${PRODUCTNAME} uninstall.log"
  ${Else}
    CreateDirectory "${LOGDIR}"
    StrCpy $LogFile "${LOGDIR}\setup.log"
  ${EndIf}
  !insertmacro UnLog "---- Uninstall ${VERSION} from $INSTDIR. Flags: $CMDLINE"

  !insertmacro UnStep "Closing NAS Monitor"
  Push "$INSTDIR\${EXE}"
  Call un.CloseProgram
  Pop $R0
  !insertmacro UnLog "Closing NAS Monitor: $R0"
  StrCpy $Reason ""
  ${If} $R0 == "failed"
    StrCpy $Reason "NAS Monitor would not close. Quit it from its icon and try again. Nothing was removed."
  ${Else}
    ; the program first: if it cannot go, nothing else is touched
    Delete "$INSTDIR\${EXE}"
    ${If} ${FileExists} "$INSTDIR\${EXE}"
      StrCpy $Reason "The program file is locked. Restart Windows and try again. Nothing was removed."
    ${EndIf}
  ${EndIf}
  ${If} $Reason != ""
    !insertmacro UnLog "FAILED: $Reason"
    SetDetailsPrint both
    SetErrorLevel 2
    MessageBox MB_OK|MB_ICONSTOP "$Reason" /SD IDOK
    Abort "$Reason"
  ${EndIf}

  !insertmacro UnStep "Removing the program"
  !insertmacro UnFile "${EXE}"
  {{#each resources}}
  !insertmacro UnFile "{{this.[1]}}"
  {{/each}}
  {{#each binaries}}
  !insertmacro UnFile "{{this}}"
  {{/each}}
  !insertmacro UnFile "uninstall.exe"
  {{#each resources_ancestors}}
  RMDir "$INSTDIR\\{{this}}"
  {{/each}}
  ; only when empty
  SetOutPath "$TEMP"
  RMDir "$INSTDIR"

  ${If} $UpdateMode <> 1
    !insertmacro UnStep "Removing shortcuts and start with Windows"
    !insertmacro DeleteAppUserModelId
    !insertmacro UnShortcut "${SMLINK}"
    !insertmacro UnShortcut "${DTLINK}"
    DeleteRegValue HKCU "${RUNKEY}" "${PRODUCTNAME}"
    DeleteRegValue HKCU "${APPROVEDKEY}" "${PRODUCTNAME}"
  ${EndIf}

  DeleteRegKey HKCU "${UNINSTKEY}"

  ${If} $ForgetKey = 1
  ${AndIf} $UpdateMode <> 1
    !insertmacro UnStep "Forgetting the agent key"
    System::Call 'advapi32::CredDeleteW(w "${KEYTARGET}", i 1, i 0)i.r0 ?e'
    Pop $R1
    ${If} $0 <> 0
      !insertmacro UnLog "Agent key: forgotten"
    ${ElseIf} $R1 = 1168
      !insertmacro UnLog "Agent key: there was none"
    ${Else}
      !insertmacro UnLog "WARNING: agent key not removed, Windows error $R1"
      MessageBox MB_OK|MB_ICONEXCLAMATION "The agent key could not be removed. Remove it in Credential Manager: ${KEYTARGET}." /SD IDOK
    ${EndIf}
  ${Else}
    !insertmacro UnLog "Agent key: kept"
  ${EndIf}

  ${If} $RemoveSettings = 1
  ${AndIf} $UpdateMode <> 1
    !insertmacro UnStep "Removing settings"
    DeleteRegKey HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"
    ; these two folders are named after the app, never chosen by the person
    RMDir /r "${DATAROAMING}"
    RMDir /r "${DATALOCAL}"
    ${If} ${FileExists} "${DATALOCAL}\*.*"
      !insertmacro UnLog "WARNING: some settings files were in use and stay in ${DATALOCAL}"
    ${EndIf}
  ${Else}
    !insertmacro UnLog "Settings: kept in ${DATAROAMING} and ${DATALOCAL}"
  ${EndIf}

  !insertmacro UnStep "Finished"
  SetDetailsPrint both
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd
