; The installer for Windows: makensis -DVERSION=0.1.0 -DDIR=<folder of the files> -DLIST=<files.nsh of make.sh> -DOUT=<setup.exe> packaging/registr.nsi
; For one user, without the rights of an administrator. It removes only the files it put: bases, settings and edtconv.exe stay.
; the installer itself: amd64-unicode, or x86-unicode for ARM64, as Windows 10 there runs only x86 programs of others
!ifndef STUB
  !define STUB amd64-unicode
!endif
Target ${STUB}
SetCompressor /SOLID lzma
!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh
!include "${LIST}"

Name "Registr"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Registr"
InstallDirRegKey HKCU "Software\Registr" "Dir"
SetDateSave off
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=0 "ProductName" "Registr"
VIAddVersionKey /LANG=0 "FileDescription" "Registr setup"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "LegalCopyright" "MIT OR Apache-2.0"

!define UN "Software\Microsoft\Windows\CurrentVersion\Uninstall\Registr"
!define MUI_ICON "icons/registr.ico"
!define MUI_UNICON "icons/registr.ico"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_NODESC
!define MUI_LANGDLL_ALLLANGUAGES
!define MUI_LANGDLL_REGISTRY_ROOT HKCU
!define MUI_LANGDLL_REGISTRY_KEY "Software\Registr"
!define MUI_LANGDLL_REGISTRY_VALUENAME "Language"
!define MUI_FINISHPAGE_RUN "$INSTDIR\registr-studio.exe"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "$(Stays)"
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "Uzbek"
!insertmacro MUI_RESERVEFILE_LANGDLL

; the units of sizes are spoiled in the Uzbek file of NSIS
LangString ^Byte ${LANG_UZBEK} "B"
LangString ^Kilo ${LANG_UZBEK} " K"
LangString ^Mega ${LANG_UZBEK} " M"
LangString ^Giga ${LANG_UZBEK} " G"
LangString Programs ${LANG_ENGLISH} "Registr"
LangString Programs ${LANG_RUSSIAN} "Registr"
LangString Programs ${LANG_UZBEK} "Registr"
LangString Desktop ${LANG_ENGLISH} "Shortcut on the desktop"
LangString Desktop ${LANG_RUSSIAN} "Ярлык на рабочем столе"
LangString Desktop ${LANG_UZBEK} "Iş stolida yorliq"
LangString Files ${LANG_ENGLISH} "“Open in Registr” for .cf files and folders"
LangString Files ${LANG_RUSSIAN} "«Открыть в Registr» для файлов .cf и папок"
LangString Files ${LANG_UZBEK} ".cf fayllar va papkalar uçun «Registr'da oçiş»"
LangString Open ${LANG_ENGLISH} "Open in Registr"
LangString Open ${LANG_RUSSIAN} "Открыть в Registr"
LangString Open ${LANG_UZBEK} "Registr'da oçiş"
LangString Kind ${LANG_ENGLISH} "Configuration"
LangString Kind ${LANG_RUSSIAN} "Конфигурация"
LangString Kind ${LANG_UZBEK} "Konfiguratsiya"
LangString Stays ${LANG_ENGLISH} "The program will be removed. Your bases, configurations and settings stay where they are."
LangString Stays ${LANG_RUSSIAN} "Программа будет удалена. Ваши базы, конфигурации и настройки останутся на своих местах."
LangString Stays ${LANG_UZBEK} "Dastur öçiriladi. Bazalaringiz, konfiguratsiyalar va sozlamalar öz joyida qoladi."

Section "$(Programs)" Main
  SectionIn RO
  !insertmacro PutFiles
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Registr.lnk" "$INSTDIR\registr-studio.exe"
  WriteRegStr HKCU "Software\Registr" "Dir" "$INSTDIR"
  WriteRegStr HKCU "${UN}" "DisplayName" "Registr"
  WriteRegStr HKCU "${UN}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UN}" "Publisher" "Registr contributors"
  WriteRegStr HKCU "${UN}" "URLInfoAbout" "https://github.com/adxamjon97/registr"
  WriteRegStr HKCU "${UN}" "DisplayIcon" "$INSTDIR\registr-studio.exe"
  WriteRegStr HKCU "${UN}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UN}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UN}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UN}" "NoModify" 1
  WriteRegDWORD HKCU "${UN}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UN}" "EstimatedSize" $0
SectionEnd
Section "$(Files)" Assoc
  ; one more line of "Open with"; a double click opens Registr only where no other program has taken .cf
  ReadRegStr $0 HKCR ".cf" ""
  ${If} $0 == ""
    WriteRegStr HKCU "Software\Classes\.cf" "" "Registr.Configuration"
  ${EndIf}
  WriteRegStr HKCU "Software\Classes\Registr.Configuration" "" "$(Kind)"
  WriteRegStr HKCU "Software\Classes\Registr.Configuration\DefaultIcon" "" "$INSTDIR\registr-studio.exe,0"
  WriteRegStr HKCU "Software\Classes\Registr.Configuration\shell\open\command" "" '"$INSTDIR\registr-studio.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\.cf\OpenWithProgids" "Registr.Configuration" ""
  WriteRegStr HKCU "Software\Classes\Directory\shell\Registr" "" "$(Open)"
  WriteRegStr HKCU "Software\Classes\Directory\shell\Registr" "Icon" "$INSTDIR\registr-studio.exe,0"
  WriteRegStr HKCU "Software\Classes\Directory\shell\Registr\command" "" '"$INSTDIR\registr-studio.exe" "%1"'
  ${RefreshShellIcons}
SectionEnd
Section /o "$(Desktop)" Link
  CreateShortcut "$DESKTOP\Registr.lnk" "$INSTDIR\registr-studio.exe"
SectionEnd
Section "Uninstall"
  !insertmacro RemoveFiles
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Registr.lnk"
  Delete "$DESKTOP\Registr.lnk"
  DeleteRegKey HKCU "Software\Classes\Registr.Configuration"
  DeleteRegValue HKCU "Software\Classes\.cf\OpenWithProgids" "Registr.Configuration"
  ReadRegStr $0 HKCU "Software\Classes\.cf" ""
  ${If} $0 == "Registr.Configuration"
    DeleteRegValue HKCU "Software\Classes\.cf" ""
  ${EndIf}
  DeleteRegKey /ifempty HKCU "Software\Classes\.cf\OpenWithProgids"
  DeleteRegKey /ifempty HKCU "Software\Classes\.cf"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\Registr"
  DeleteRegKey HKCU "${UN}"
  DeleteRegKey HKCU "Software\Registr"
  ${RefreshShellIcons}
SectionEnd
Function .onInit
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd
Function un.onInit
  !insertmacro MUI_UNGETLANGUAGE
FunctionEnd
