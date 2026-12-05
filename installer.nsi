; Omni Manager - NSIS installer script
; Built by CI:  makensis -DSRCBIN=dist\omni-manager.exe -DOUTNAME=dist\Omni-Manager-<ver>-x64-setup.exe -DAPPVERSION=<ver> installer.nsi

!ifndef APPNAME
  !define APPNAME "Omni Manager"
!endif
!ifndef EXENAME
  !define EXENAME "omni-manager.exe"
!endif
!ifndef SRCBIN
  !define SRCBIN "dist\omni-manager.exe"
!endif
!ifndef OUTNAME
  !define OUTNAME "Omni-Manager-setup.exe"
!endif
!ifndef PUBLISHER
  !define PUBLISHER "Omni Manager"
!endif
!ifndef UNINSTKEY
  !define UNINSTKEY "OmniManager"
!endif

!ifdef APPVERSION
  !define IVVERSION "${APPVERSION}.0"
!else
  !define IVVERSION "0.1.0.0"
!endif

Unicode true
Name "${APPNAME}"
OutFile "${OUTNAME}"
InstallDir "$PROGRAMFILES64\${APPNAME}"
RequestExecutionLevel admin
SetCompressor /SOLID lzma

VIProductVersion "${IVVERSION}"
VIAddVersionKey /LANG=1033 "ProductName" "${APPNAME}"
VIAddVersionKey /LANG=1033 "CompanyName" "${PUBLISHER}"
VIAddVersionKey /LANG=1033 "FileDescription" "${APPNAME} installer"
VIAddVersionKey /LANG=1033 "FileVersion" "${IVVERSION}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${IVVERSION}"

Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "Install ${APPNAME}"
  SetOutPath "$INSTDIR"
  File /oname=${EXENAME} "${SRCBIN}"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateShortcut "$SMPROGRAMS\${APPNAME}.lnk" "$INSTDIR\${EXENAME}"
  CreateShortcut "$DESKTOP\${APPNAME}.lnk" "$INSTDIR\${EXENAME}"

  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTKEY}" "DisplayName" "${APPNAME}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTKEY}" "DisplayVersion" "${IVVERSION}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTKEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTKEY}" "DisplayIcon" "$INSTDIR\${EXENAME}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTKEY}" "UninstallString" "$INSTDIR\uninstall.exe"
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTKEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\${APPNAME}.lnk"
  Delete "$DESKTOP\${APPNAME}.lnk"
  Delete "$INSTDIR\${EXENAME}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTKEY}"
SectionEnd
