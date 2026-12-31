!macro NSIS_HOOK_PREINSTALL
  ExecWait 'taskkill /F /IM StorageXD.exe /T'
  ExecWait 'taskkill /F /IM HybridBrain.exe /T'
  ExecWait 'taskkill /F /IM Hybrid9e1Desktop.exe /T'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  CreateDirectory "$SMPROGRAMS\StorageXD"
  CreateShortCut "$SMPROGRAMS\StorageXD\StorageXD.lnk" "$INSTDIR\StorageXD.exe"
  CreateShortCut "$DESKTOP\StorageXD.lnk" "$INSTDIR\StorageXD.exe"
  CopyFiles "$INSTDIR\StorageXD.exe" "$INSTDIR\HybridBrain.exe"
  CreateShortCut "$SMPROGRAMS\StorageXD\HybridBrain.lnk" "$INSTDIR\HybridBrain.exe" "--companion"
  WriteRegStr HKCU "Software\StorageXD" "InstallDir" "$INSTDIR"
  System::Call 'kernel32::SetEnvironmentVariableW(t "STORAGEXD_INSTALL_DIR", t "$INSTDIR")'
  ExecWait 'powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$root=$env:STORAGEXD_INSTALL_DIR; $files=@(@{path=StorageXD.exe;sha256=(Get-FileHash -LiteralPath (Join-Path $root StorageXD.exe) -Algorithm SHA256).Hash.ToLower()},@{path=HybridBrain.exe;sha256=(Get-FileHash -LiteralPath (Join-Path $root HybridBrain.exe) -Algorithm SHA256).Hash.ToLower()}); @{version=1;files=$files}|ConvertTo-Json -Depth 3|Set-Content -LiteralPath (Join-Path $root integrity-manifest.json) -Encoding UTF8"'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ExecWait 'taskkill /F /IM StorageXD.exe /T'
  ExecWait 'taskkill /F /IM HybridBrain.exe /T'
  ExecWait 'taskkill /F /IM Hybrid9e1Desktop.exe /T'
  DeleteRegValue HKCU "Software\Microsoft\Windows NT\CurrentVersion\Winlogon" "Shell"
  ExecWait 'explorer.exe'
!macroend
