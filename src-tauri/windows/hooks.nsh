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

; NSIS_HOOK_POSTUNINSTALL se ejecuta al final de la desinstalacion.
; Borra todos los datos de usuario para no dejar rastro: base de datos,
; dependencias descargadas (yt-dlp, ffmpeg, deno), cache de miniaturas, datos
; de WebView2 y la carpeta alternativa de dependencias. Se omite durante una
; actualizacion ($UpdateMode = 1) para no borrar la biblioteca ni las
; dependencias al cambiar de version.
;
; PROTECCION DE DATOS DEL USUARIO: solo se eliminan carpetas PROPIAS de la
; aplicacion (bajo %APPDATA%, %LOCALAPPDATA% y %USERPROFILE%\.flaxx). Nunca se
; toca la musica, los videos ni ningun archivo personal del usuario, cuya
; ubicacion no depende de esta aplicacion.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    SetShellVarContext current
    RmDir /r "$APPDATA\${BUNDLEID}"
    RmDir /r "$LOCALAPPDATA\${BUNDLEID}"
    RmDir /r "$PROFILE\.flaxx"
  ${EndIf}
!macroend
