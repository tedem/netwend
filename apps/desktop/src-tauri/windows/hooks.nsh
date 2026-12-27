; Before Netwend's files go: put back the proxy settings and WARP, which
; nothing could do once the program is gone. A Netwend that is still open sees
; that its route has stopped; the uninstaller closes it right after this.
!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --undo'
!macroend
