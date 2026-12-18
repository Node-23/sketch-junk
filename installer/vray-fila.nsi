Unicode true
!include "MUI2.nsh"

Name "V-Ray Fila de Render"
OutFile "..\dist\Instalador-VRayFila.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\VRayFila"
InstallDirRegKey HKCU "Software\VRayFila" "InstallDir"
SetCompressor /SOLID lzma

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
