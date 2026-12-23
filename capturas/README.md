# Evidencia web de VXP

Las capturas históricas de `web/` se retiraron en la limpieza del 2026-12-18. No se conservan imágenes de versiones anteriores como evidencia de los cambios actuales.

## Nueva evidencia

`web/.gitkeep` mantiene la estructura del directorio. Captura solo las vistas que correspondan a una ejecución actual y documenta el comando o flujo que las generó. Una captura no demuestra por sí sola compilación, pruebas o accesibilidad.

No guardes contraseñas, tokens, bases SQLite, datos personales ni secretos en imágenes o registros. Los archivos temporales y grandes quedan fuera del repositorio; `artifacts/` y `.tmp/` están ignorados por Git.

Antes de cerrar una tarea, revisa que la evidencia saneada corresponda al diff actual y registra por separado los resultados `OK`, `FALLO` o `PENDIENTE` de cada prueba.
