<!-- Written by docs/readme/make.js -->
<p align="center">
  <a href="../../README.md">English</a> ·
  <b>Español</b> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.it.md">Italiano</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.uk.md">Українська</a>
</p>

<a href="https://rustymanager.iagoestevez.com/?lang=es"><img alt="RustyManager" src="../../docs/site/share.jpg" width="100%"></a>

<h1 align="center">Tu PC, a punto con 2,1&nbsp;MB.</h1>

<p align="center"><b>Una alternativa a Microsoft PC Manager, escrita en Rust para gastar una mínima parte de la memoria.</b></p>

<p align="center">Limpia el disco, libera memoria, gestiona las apps y vigila el arranque y la protección. El resto del tiempo espera junto al reloj.</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><h3>2,1 MB</h3>de memoria mientras espera<br><sub>PC Manager: 241 MB</sub></td>
    <td align="center" width="33%"><h3>1</h3>proceso<br><sub>PC Manager: 3 procesos</sub></td>
    <td align="center" width="33%"><h3>1,9 MB</h3>en disco<br><sub>PC Manager: 207 MB</sub></td>
  </tr>
</table>

<p align="center"><sub>Medido a la vez en un mismo PC con Windows 11, sin ventanas abiertas y con lo automático de RustyManager desactivado. PC Manager 3.23.5.</sub></p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/rustyManager/releases/latest"><img alt="Última versión" src="https://img.shields.io/github/v/release/iagoesteevezz/rustyManager?label=%C3%9Altima%20versi%C3%B3n&labelColor=101a3d&color=f0581f"></a>
  <a href="https://github.com/iagoesteevezz/rustyManager/releases"><img alt="Descargas" src="https://img.shields.io/github/downloads/iagoesteevezz/rustyManager/total?label=Descargas&labelColor=101a3d&color=2348e8"></a>
  <img alt="Windows 11, x64 and ARM64" src="https://img.shields.io/badge/Windows%2011-x64%20%7C%20ARM64-2348e8?labelColor=101a3d">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-2348e8?labelColor=101a3d&logo=rust">
  <a href="../../LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-2348e8?labelColor=101a3d"></a>
</p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/rustyManager/releases/latest"><img alt="Descargar para Windows" src="https://img.shields.io/badge/Descargar%20para%20Windows-f0581f?style=for-the-badge"></a>
  <a href="https://rustymanager.iagoestevez.com/?lang=es"><img alt="rustymanager.iagoestevez.com" src="https://img.shields.io/badge/rustymanager.iagoestevez.com-2348e8?style=for-the-badge"></a>
  <br>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Patrocinar" src="https://img.shields.io/badge/Patrocinar-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Invítame a un café" src="https://img.shields.io/badge/Inv%C3%ADtame%20a%20un%20caf%C3%A9-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <a href="https://rustyard.store/apps/rustymanager/"><img alt="Listed on Rustyard" src="https://rustyard.store/badge.svg"></a>
</p>

<p align="center">
  <img alt="Inicio, Almacenamiento y Revisión del PC, con datos de ejemplo" src="../../docs/site/home-es.webp" width="32%">
  <img alt="" src="../../docs/site/storage-es.webp" width="32%">
  <img alt="" src="../../docs/site/health-es.webp" width="32%">
</p>
<p align="center"><sub>Inicio, Almacenamiento y Revisión del PC, con datos de ejemplo</sub></p>

## Qué hace

- **De un vistazo.** La memoria en uso y los temporales antiguos, y qué hacer con ellos.<br><sub>Revisión del PC · Impulso · Impulso automático · Tiempo en cada app</sub>
- **Almacenamiento.** Mira qué ocupa el disco y haz sitio.<br><sub>Limpieza a fondo · Qué ocupa el disco · Archivos grandes · Archivos duplicados · Archivos descargados</sub>
- **Aplicaciones.** Lo que está abierto, lo que arranca con Windows y lo que ya no usas.<br><sub>Procesos · Programas de inicio · Desinstalar apps · Los restos que dejan</sub>
- **Protección.** El estado de Windows y por qué no va Internet.<br><sub>Análisis antivirus · Windows Update · Revisar la conexión · Prueba de velocidad · Controladores · Ventanas emergentes · Barra de tareas</sub>
- **Herramientas.** Cosas pequeñas, siempre a mano.<br><sub>Capturar la pantalla · Leer texto de la pantalla · Barra en el escritorio · Útiles para el texto elegido · Tus propios enlaces</sub>

En nueve idiomas, claro y oscuro. Las versiones nuevas se buscan, se comprueban y se instalan desde Configuración.

## Mira primero. Decides tú.

- **Lo ves antes de que se borre.** La revisión y la limpieza a fondo enseñan qué se puede borrar y cuánto ocupa. Nada se va hasta que lo confirmas.
- **Tus archivos van a la Papelera.** Los archivos grandes, los duplicados y las descargas se pueden recuperar desde allí.
- **Los programas de inicio se desactivan, no se quitan.** Usa el mismo interruptor que el Administrador de tareas, así que puedes volver a activarlos desde cualquiera de los dos.
- **Windows no se toca.** Nunca ofrece cerrar los procesos de Windows, y solo pide administrador cuando una acción lo necesita.
- **La memoria, sin cuentos.** El impulso borra temporales antiguos y recupera la memoria que las apps no están usando. La vuelven a pedir cuando les hace falta, y RustyManager te lo explica la primera vez.

## Descargar

1. Descarga `RustyManager-…-x64.exe` de la última versión, o el `arm64` si tu PC tiene un procesador ARM.
2. Ábrelo. No hay nada que instalar ni pide administrador.
3. Para tenerlo ahí cada día, activa en Configuración que arranque con Windows. Las versiones nuevas también se instalan desde ahí.

> [!NOTE]
> Windows puede avisarte al ser una descarga nueva: **Más información › Ejecutar de todas formas**. Sin cuenta, sin anuncios y sin telemetría.

> [!IMPORTANT]
> **Descarga RustyManager solo desde las [versiones](https://github.com/iagoesteevezz/rustyManager/releases) de este repositorio.** GitHub muestra el SHA-256 de cada archivo a su lado.

GitHub compila cada versión a partir de este código. Para comprobar la tuya:

```sh
gh attestation verify RustyManager-0.3.0-x64.exe -R iagoesteevezz/rustyManager
```

**Para quitarlo:** desactiva el arranque con Windows en Configuración, haz clic derecho en su icono, elige Salir y borra el archivo. No queda nada en marcha. Lo que elegiste está en `%LOCALAPPDATA%\RustyManager`, y también puedes borrarlo.

¿Algo no funciona o tienes una idea? [Cuéntanoslo](https://github.com/iagoesteevezz/rustyManager/issues/new/choose) en el idioma que prefieras.

## Compilarlo

Rust con `stable-x86_64-pc-windows-gnullvm` y [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). En Git Bash:

```sh
. ./env.sh
cargo build --release --locked
cargo test --locked
```

---

[Cambios](../../CHANGELOG.md) · [MIT](../../LICENSE)

<sub>Licencia MIT. RustyManager es un proyecto independiente, sin relación con Microsoft. Windows y PC Manager son marcas de Microsoft. Las imágenes muestran datos de ejemplo.</sub>
