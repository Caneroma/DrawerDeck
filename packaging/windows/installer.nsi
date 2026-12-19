; Per-user installer for Deck Host (no administrator rights).
; Built by scripts/build-desktop.sh inside a Debian 12 container with the nsis package:
;   makensis -DVERSION=0.1.0 -DSTAGE_EXE=/out/DeckHost.exe -DOUT_FILE=/out/DeckHost-Setup.exe \
;            -DICON_FILE=/pkg/icons/deck-host.ico installer.nsi
; Silent install with defaults: DeckHost-Setup.exe /S
; The user's data directory (%LOCALAPPDATA%\deck) is never removed by the uninstaller.

Unicode true

!ifndef VERSION
  !define VERSION "0.1.0"
!endif
!ifndef STAGE_EXE
  !error "STAGE_EXE must name the built DeckHost.exe"
!endif
!ifndef OUT_FILE
  !error "OUT_FILE must name the installer output path"
!endif
!ifndef ICON_FILE
  !error "ICON_FILE must name deck-host.ico"
!endif

!define APP_NAME "Deck Host"
!define APP_EXE "DeckHost.exe"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\DeckHost"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define RUN_VALUE "Deck Host"
!define START_MENU_DIR "$SMPROGRAMS\Deck Host"

!include "MUI2.nsh"

Name "${APP_NAME}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\Deck Host"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Deck Host"
VIAddVersionKey "FileDescription" "Deck Host installer"
VIAddVersionKey "FileVersion" "${VERSION}.0"

!define MUI_ICON "${ICON_FILE}"
!define MUI_UNICON "${ICON_FILE}"
!define MUI_ABORTWARNING

!define MUI_WELCOMEPAGE_TITLE "Install Deck Host"
!define MUI_WELCOMEPAGE_TEXT "This installs Deck Host for your Windows account only. Administrator rights are not needed.$\r$\n$\r$\nClick Next to continue."
!define MUI_FINISHPAGE_TITLE "Deck Host is installed"
!define MUI_FINISHPAGE_TEXT "Deck Host is in your Start Menu. Your pairing data and settings stay in your user profile, in the deck folder, when you uninstall."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Run Deck Host"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Function .onInit
    SetShellVarContext current
FunctionEnd

Function un.onInit
    SetShellVarContext current
FunctionEnd

Section "Deck Host" SecMain
    SectionIn RO
    SetOutPath "$INSTDIR"
    SetOverwrite on
    File "/oname=${APP_EXE}" "${STAGE_EXE}"
    WriteUninstaller "$INSTDIR\Uninstall.exe"

    CreateDirectory "${START_MENU_DIR}"
    CreateShortCut "${START_MENU_DIR}\Deck Host.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0

    ; Start-at-login is decided on every install: reinstalling without the box clears it.
    DeleteRegValue HKCU "${RUN_KEY}" "${RUN_VALUE}"

    WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
    WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "Deck"
    WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
    WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section /o "Start Deck Host when I sign in" SecStartAtLogin
    WriteRegStr HKCU "${RUN_KEY}" "${RUN_VALUE}" '"$INSTDIR\${APP_EXE}" --minimized'
SectionEnd

LangString DESC_SecMain ${LANG_ENGLISH} "The Deck Host program, a Start Menu shortcut and an uninstaller."
LangString DESC_SecStartAtLogin ${LANG_ENGLISH} "Starts Deck Host in the background when you sign in to Windows. Unchecked by default."

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
    !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} $(DESC_SecMain)
    !insertmacro MUI_DESCRIPTION_TEXT ${SecStartAtLogin} $(DESC_SecStartAtLogin)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
    SetShellVarContext current

    Delete "$INSTDIR\${APP_EXE}"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"

    Delete "${START_MENU_DIR}\Deck Host.lnk"
    RMDir "${START_MENU_DIR}"

    DeleteRegValue HKCU "${RUN_KEY}" "${RUN_VALUE}"
    DeleteRegKey HKCU "${UNINST_KEY}"

    ; %LOCALAPPDATA%\deck (identity, devices, config, cache) is kept on purpose.
SectionEnd
