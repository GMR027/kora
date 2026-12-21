# Kora 0.3.1

- **Escuchar en Android corregido**: las frases de Supertonic se reproducen en
  cadena sin detenerse tras la primera palabra ni saltarse capítulos.
- El entorno de ONNX Runtime se reutiliza al recargar el modelo, evitando el
  error «only one environment is allowed per process».
- Detener y reanudar, o avanzar de capítulo automáticamente, ya no deja la
  siguiente lectura sin audio.
- En modo paginado el lector gira la página para seguir la frase resaltada.
- Se corrige la carrera que podía perder el último fragmento de una sección.
- APK Android `arm64` con `versionCode` 14. Los paquetes de Linux se actualizan
  con los mismos cambios.
