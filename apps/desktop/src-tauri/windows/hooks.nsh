; Before Netwend's files go: Put back the proxy settings, WARP, and the DNS
; servers, which nothing could do once the program is gone. Windows asks for an
; administrator before the DNS servers change; an update leaves them alone. A
; Netwend that is still open sees that its route has stopped; the uninstaller
; closes it right after this.
!macro NSIS_HOOK_PREUNINSTALL
  Push $0
  StrCpy $0 0
  ${If} $UpdateMode = 1
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --undo'
  ${Else}
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --undo --dns' $0
    ${If} $0 <> 0
    ${AndIf} $PassiveMode <> 1
      MessageBox MB_OK|MB_ICONEXCLAMATION "The DNS servers that Netwend set are still in place. To change them, open Windows Settings, Network & internet, and edit the DNS servers of your connection." /SD IDOK
    ${EndIf}
  ${EndIf}
  Pop $0
!macroend
