# Qué hace Microsoft PC Manager

Observado el 30 de diciembre de 2026 en la versión 3.23.5 (interfaz visible y manifiesto del paquete) y en sus páginas públicas: la [web oficial](https://pcmanager.microsoft.com/en-us) y sus [condiciones de uso](https://pcmanager.microsoft.com/en-us/termsofservice), que describen las funciones. No se ha pulsado ninguna acción ni se ha leído su código.

Las columnas «Administrador» y «Se puede deshacer» dicen lo que exige **Windows** para hacer eso mismo. Microsoft no documenta ninguna de las dos cosas. PC Manager instala un servicio que arranca con Windows, y por eso puede hacer cambios de sistema sin preguntar cada vez.

| Función | Qué toca del sistema | Administrador | Se puede deshacer |
|---|---|---|---|
| **Inicio** | | | |
| Uso de memoria y archivos temporales | Solo lectura | No | No cambia nada |
| Boost | Borra temporales y reduce la memoria de los procesos | No para lo del usuario; sí para otros procesos | Los temporales, no. La memoria se vuelve a llenar sola |
| Smart boost | Lo mismo, automático, con mucha memoria en uso o 1 GB de temporales | Igual | No |
| Health check | Reúne temporales, programas de inicio y avisos; borra o desactiva lo elegido | Según el elemento | Los archivos, no. El inicio, sí |
| **Almacenamiento** | | | |
| Uso y análisis del disco | Solo lectura; reparte el espacio por tipo | No; sin él, algunas carpetas no se pueden leer | No cambia nada |
| Deep cleanup | Borra temporales, cachés de Windows, navegadores y apps, y la Papelera | Sí para las carpetas de Windows | No |
| Archivos grandes | Busca por tamaño y borra lo elegido | No en las carpetas del usuario | Solo si van a la Papelera |
| Archivos duplicados | Compara el contenido y borra las copias elegidas | No en las carpetas del usuario | Solo si van a la Papelera |
| Archivos descargados | Lista la carpeta Descargas y borra lo elegido | No | Solo si van a la Papelera |
| Storage Sense | Abre los ajustes de Windows | No | Sí, en Windows |
| **Apps** | | | |
| Procesos | Lista las apps abiertas y las cierra | No para las del usuario; sí para las elevadas | No: se pierde lo no guardado |
| Inicio | Activa y desactiva programas (`Run`, carpetas de inicio y tareas de apps empaquetadas) | No para los del usuario; sí para los de todo el PC | Sí |
| Deep uninstall | Ejecuta el desinstalador de la app y borra restos de archivos y registro | Casi siempre | No |
| Microsoft Store | Abre la tienda | No | No aplica |
| **Protección** | | | |
| Virus y amenazas | Pide un análisis a Seguridad de Windows | No para el rápido | La cuarentena, desde Windows |
| Windows Update | Muestra el estado y lleva a las actualizaciones | Sí para instalar | Algunas, desde Windows |
| Ventanas emergentes | Vigila las ventanas de las apps elegidas y cierra las que parecen anuncios | No, salvo apps elevadas | Sí: se quita la regla |
| Reparar la barra de tareas | Devuelve su aspecto original y quita extensiones | No para lo del usuario | A mano |
| Restaurar apps predeterminadas | Lleva a cambiar qué app abre archivos y enlaces; recomienda Edge | No | Sí, en Windows |
| Red | Prueba de velocidad y diagnóstico; usa Internet | No para medir; sí para reparar | No cambia nada al medir |
| Controladores | Cuenta y lista los de terceros | No para verlos | No cambia nada |
| **Barra de herramientas y extras** | | | |
| Barra flotante | Memoria, red y atajos, siempre encima | No | Sí: se oculta |
| Accesos a herramientas | Abre captura, grabadora, subtítulos, Bloc de notas, calculadora y webs | No | No aplica |
| Circle to Act, selección de texto | Lee la pantalla o el texto elegido; usa servicios en línea | No | No aplica |
| Agentes (vista previa) | Crea un entorno aislado para agentes de IA | Sin comprobar | Sin comprobar |
| **Ajustes y avisos** | | | |
| Arrancar con Windows | Tarea de inicio de la app | No | Sí |
| Tema e idioma | Ajustes propios | No | Sí |
| Avisos | Descargas, documentos descargados y restos al desinstalar | No | Sí: se desactivan |
| Tiempo de uso de apps | Registra qué apps se usan y cuánto | No | Se desactiva |
| Widget | Panel de widgets de Windows | No | Sí |

El paquete ocupa 207 MB, usa .NET y WebView2, e incluye un servicio y tres controladores.

## En qué se aparta RustyManager

Hace lo mismo, con sus propias palabras, iconos y código. Cambia esto:

- **No recomienda Edge.** La tarjeta del navegador enseña el que hay y abre la Configuración de Windows.
- **El impulso explica lo que hace** la primera vez: la memoria que se recupera vuelve a usarse cuando hace falta.
- **Lo automático empieza desactivado**: impulso automático, avisos, barra del escritorio, cierre de ventanas emergentes y arranque con Windows.
- **Sin la pestaña de agentes de IA**, que en PC Manager está en pruebas.
- **El texto de las capturas se lee en el PC**, con el reconocimiento que trae Windows. Solo sale a Internet si se pide buscarlo o traducirlo.
- **Sin servicio ni controladores propios.** Se pide permiso de administrador solo para la acción que lo necesita.
