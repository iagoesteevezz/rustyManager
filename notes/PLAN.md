# Plan

Un solo `.exe` para Windows 11 que cubre lo útil de [PC Manager](PC-MANAGER.md) gastando mucho menos.

## Arquitectura

- **Vive en el área de notificación.** Un proceso pequeño (`--tray`) tiene el icono y lo que se haya activado. No dibuja nada ni hace sondeos; solo el impulso automático mira la memoria una vez por minuto.
- **Cada ventana es el mismo `.exe` en otro proceso**: el panel junto al reloj (`--panel`), los archivos (`--files`), la captura (`--capture`) y la barra del escritorio (`--toolbar`). Al cerrarla se va toda su memoria.
- **Nada trabaja sin que se vea.** Los datos en vivo se leen con la ventana visible y solo los de la página abierta. Minimizada, la ventana suelta también los recursos gráficos.
- **Lo lento va a un hilo que termina al acabar.** La ventana nunca se bloquea.
- **La lógica no sabe dónde está el PC real.** Las carpetas y el registro le llegan como parámetro. Las rutas reales no existen en las compilaciones de prueba, así que ninguna prueba puede tocarlas.
- **Sin administrador.** Solo se pide para la acción que lo exige, en un proceso aparte que hace eso y termina.
- **Sin telemetría.** Solo usan Internet las pruebas de red, los enlaces, buscar o traducir un texto y buscar versiones nuevas, cuando se pulsan. Si se activa, las versiones se buscan una vez al día. Dependencias: `windows` y `serde_json`.

| Archivo | Qué hace |
|---|---|
| `src/ui/` | Interfaz con Direct2D, de ToysRust: controles, temas, Mica, teclado y lectores de pantalla |
| `src/overview.rs` | Procesador, memoria y discos |
| `src/clean.rs` | Analizar y limpiar, con una lista cerrada de lugares |
| `src/procs.rs` | Procesos: listar, agrupar, proteger y cerrar |
| `src/startup.rs` | Programas de inicio |
| `src/pages/` | Lo que se ve |
| `src/tray.rs`, `src/background.rs` | El icono y lo que trabaja sin ventana |
| `src/boost.rs` | El impulso |
| `src/files.rs` | Qué ocupa el disco, archivos grandes, duplicados y descargados |
| `src/uninstall.rs` | Desinstalar apps y sus restos |
| `src/protect.rs`, `src/restore.rs` | Antivirus, actualizaciones, red, controladores y barra de tareas |
| `src/capture.rs`, `src/toolbar.rs` | Capturas, su texto y la barra del escritorio |
| `src/update.rs`, `src/http.rs` | Versiones nuevas desde GitHub y peticiones a Internet |
| `src/settings.rs`, `src/lang.rs` | Ajustes e idiomas |

De ToysRust (MIT, del mismo autor) se copian la interfaz, la escritura atómica de ajustes, el sistema de idiomas y la compilación. Se queda fuera todo lo de PowerToys.

## Reglas de seguridad

1. **Limpiar**: primero se analiza. Solo se borran los archivos de ese análisis que se marquen y confirmen; en Limpieza no hay nada marcado de antemano.
2. Antes de borrar cada archivo se comprueba que sigue siendo el mismo, que está donde debe y que nadie lo usa. No se siguen enlaces ni puntos de reanálisis.
3. **Procesos**: nunca se ofrece cerrar los de Windows, los de otros usuarios ni los servicios. Justo antes de cerrar se comprueba que es el mismo proceso.
4. **Inicio**: no se borra ninguna entrada. Se usa la misma marca que el Administrador de tareas, y por eso siempre se puede volver a activar, también desde Windows.

## Decisiones

- Interfaz en inglés al empezar, como ToysRust; se cambia en Configuración.
- El icono es el cohete del impulso, dibujado para RustyManager ([logo.svg](../assets/logo.svg)).
- El tamaño de lo borrado es la suma de los archivos, no una promesa de velocidad.
- Todo lo que trabaja por su cuenta empieza desactivado.
