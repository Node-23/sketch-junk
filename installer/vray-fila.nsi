Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "0.0.0"
!endif

Name "V-Ray Fila de Render"
OutFile "..\dist\Instalador-VRayFila.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\VRayFila"
InstallDirRegKey HKCU "Software\VRayFila" "InstallDir"
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1046 "ProductName" "V-Ray Fila de Render"
VIAddVersionKey /LANG=1046 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1046 "FileDescription" "Instalador do V-Ray Fila de Render"

; Atualização automática: o programa chama o instalador com /S e fecha.
; Esperamos um instante para o .exe ser liberado e reabrimos o programa no fim.
Function .onInit
  ${If} ${Silent}
    Sleep 2500
  ${EndIf}
FunctionEnd

Function .onInstSuccess
  ${If} ${Silent}
    Exec '"$INSTDIR\vray-fila.exe"'
  ${EndIf}
FunctionEnd

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\vray-fila.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o V-Ray Fila de Render"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

Section "Instalar"
  SetOutPath "$INSTDIR"
  File "..\target\x86_64-pc-windows-gnu\release\vray-fila.exe"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"

  CreateDirectory "$SMPROGRAMS\V-Ray Fila de Render"
  CreateShortcut "$SMPROGRAMS\V-Ray Fila de Render\V-Ray Fila de Render.lnk" "$INSTDIR\vray-fila.exe"
  CreateShortcut "$SMPROGRAMS\V-Ray Fila de Render\Desinstalar.lnk" "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$DESKTOP\V-Ray Fila de Render.lnk" "$INSTDIR\vray-fila.exe"

  WriteRegStr HKCU "Software\VRayFila" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\VRayFila" "DisplayName" "V-Ray Fila de Render"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\VRayFila" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\VRayFila" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\VRayFila" "DisplayIcon" "$INSTDIR\vray-fila.exe"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\VRayFila" "NoModify" 1
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\vray-fila.exe"
  Delete "$INSTDIR\vray-fila.json"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\V-Ray Fila de Render\V-Ray Fila de Render.lnk"
  Delete "$SMPROGRAMS\V-Ray Fila de Render\Desinstalar.lnk"
  RMDir "$SMPROGRAMS\V-Ray Fila de Render"
  Delete "$DESKTOP\V-Ray Fila de Render.lnk"
  DeleteRegKey HKCU "Software\VRayFila"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\VRayFila"
SectionEnd
