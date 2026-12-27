; Hooks personalizados del instalador NSIS de FLAXX.
;
; NSIS_HOOK_PREFINISHPAGE se inserta justo antes de crear la pagina final
; del instalador, por lo que aqui se pueden (re)definir las variables
; MUI_FINISHPAGE_* de dicha pagina.

!macro NSIS_HOOK_PREFINISHPAGE
  ; Se conserva el mensaje de finalizacion por defecto y se anade,
  ; de forma sutil, la firma del autor en una linea aparte.
  !ifdef MUI_FINISHPAGE_TEXT
    !undef MUI_FINISHPAGE_TEXT
  !endif
  !define MUI_FINISHPAGE_TEXT "$(MUI_TEXT_FINISH_INFO_TEXT)$\r$\n$\r$\nCode by Adexcool155"
!macroend
