# SynthDir84

Un explorador de archivos como los que salían en las películas de los 80 y 90:
los directorios son edificios de neón, cada archivo es una ventana iluminada y
buscar algo consiste en ir volando hasta ello. Solo por los jajas.

![Una ciudad de prueba en SynthDir84, con las carpetas iluminadas bajo el sol de la paleta Miami](docs/ciudad.png)

**Explorar es de solo lectura.** SynthDir84 no borra, mueve ni renombra tus archivos.
Al abrirlos fuera, te los muestra la aplicación que tengas asociada. Si usas
`--guion`, las órdenes `foto` y `musica` sí escriben en la ruta de salida indicada
y pueden sobrescribirla.

## Plugin para Omarchy

Probado en Omarchy 4.6.1 con Hyprland, XWayland y OpenGL. Para compilar hacen
falta Rust con Cargo, un enlazador, `pkgconf` y `alsa-lib`. Si te faltan, puedes
instalarlos con `omarchy pkg add rust base-devel pkgconf alsa-lib`. Para vídeos y
música instala también `ffmpeg`.

```bash
omarchy plugin add https://github.com/IAnMove/SynthDir84.git --enable
```

Al activar el plugin, Omarchy añade **SynthDir84** al buscador y a la lista de
aplicaciones. Pulsa **Super + Espacio** y escribe `synth` o `explorador`.
También puedes pinchar en la **carpeta de neón con un sol** de la barra. El clic
izquierdo abre tu carpeta personal en 3D y el derecho la abre en
[modo anónimo](#grabar-la-pantalla-sin-contar-quién-eres).
Ambos accesos siguen el idioma de Omarchy, con español e inglés disponibles.
Folio y los atajos que ya uses se mantienen. Pulsa **Esc** para soltar el ratón,
**F11** para ver la ciudad a pantalla completa y **Ctrl+Q** para salir.

El primer clic descarga las dependencias de Cargo que falten y compila en segundo
plano. Puede tardar unos minutos. Al volver a abrirlo, Cargo reutiliza lo compilado
y recoge los cambios de las actualizaciones. Si hay un error de compilación,
consulta `${XDG_CACHE_HOME:-$HOME/.cache}/synthdir84/build.log`.

| Acción | Comando |
|---|---|
| Actualizar | `omarchy plugin update io.github.ianmove.synthdir84` |
| Ocultar el botón de la barra | `omarchy plugin disable io.github.ianmove.synthdir84` |
| Volver a mostrar el botón | `omarchy plugin enable io.github.ianmove.synthdir84` |

El acceso del buscador se guarda en
`${XDG_DATA_HOME:-$HOME/.local/share}/applications/synthdir84.desktop`.
Se mantiene si ocultas el botón. Para desinstalar ambos, quita primero el
acceso del buscador y después el plugin.

```bash
bash ~/.config/omarchy/plugins/io.github.ianmove.synthdir84/desktop.sh --remove
omarchy plugin remove io.github.ianmove.synthdir84
```

Al quitar el plugin se conserva la caché de
compilación en `${XDG_CACHE_HOME:-$HOME/.cache}/synthdir84/`.

## Ejecutarlo sin Omarchy

```
cargo run --release --locked              # tu carpeta personal
cargo run --release --locked -- /usr      # cualquier otra
```

El resultado es un único ejecutable (`target/release/synthdir84`) sin archivos sueltos.

## Grabar la pantalla sin contar quién eres

```
synthdir84 --anonimo
```

Tu nombre de usuario sale como un alias al azar, distinto cada vez, en todos los
textos del programa: rutas, edificios, búsquedas, enlaces y el contenido que se
ve de los archivos. Se averigua al arrancar, no está escrito en ningún sitio.
Solo tapa ese nombre: el resto de carpetas y archivos se ven como se llaman, y
las fotos y los vídeos, tal cual. Las aplicaciones externas no heredan el alias.

## Fotos, vídeos y música

Enter sobre una foto, un vídeo o una canción despliega una pantalla gigante en plena calle.
Con doble clic, o con un clic en la pantalla ya abierta, se abre fuera, en tu
programa de siempre.

| | |
|---|---|
| Espacio / Enter | pausa |
| ← → | saltar 10 segundos (con Mayús, un minuto); en fotos, la anterior o la siguiente |
| ↑ ↓ | anterior o siguiente del mismo edificio |
| V | acabado: VHS, 8 bits o limpio; en canciones, el visualizador: barras, onda o estrellas |
| M | quitar el sonido |
| O | abrir fuera |
| Esc / Retroceso / botón VOLVER | apagar la pantalla |

Las canciones se ven: la pantalla dibuja lo que suena, con su carátula (o un
casete), y los edificios laten al ritmo.

Las fotos (PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, TGA) no necesitan nada. Para los
vídeos, el audio y otros formatos hace falta tener [ffmpeg](https://ffmpeg.org) instalado;
sin él, se abren fuera.

## Idiomas

Sale en el idioma del sistema (en inglés, si no lo tenemos). Para elegirlo:

```
synthdir84 --lang en
synthdir84 --lang es
```

Para añadir otro no hace falta programar:

1. Copia `lang/en.txt` con el código de tu idioma: `lang/fr.txt`, `lang/pt-BR.txt`…
2. Traduce lo que hay a la derecha de cada `=`.
3. Pruébalo sin compilar con `synthdir84 --lang lang/fr.txt`. La terminal avisa de lo
   que falte o no quepa; lo que falte sale en inglés.

Al compilar, todos los archivos de `lang/` se incluyen solos. La letra del programa solo
tiene alfabeto latino: ni cirílico, ni griego, ni ideogramas.

Las opciones valen siempre en español y en inglés (`--anonimo` o `--anonymous`).

## Banda sonora

La música no está grabada: la compone y la toca un sintetizador incluido. Hay un
estilo por dimensión y cada directorio tiene siempre su propia pieza, que
reacciona al volar y se hunde al caer en el agujero negro.

## Qué estás viendo

- **Edificio central**: el directorio actual. Sus ventanas son sus archivos.
- **Edificios de alrededor**: los subdirectorios, más altos cuanto más contienen.
- **Color y dibujo de la ventana**: el tipo de archivo (código verde, imágenes
  rosas, audio naranja, carpetas moradas...). En el directorio actual, lo
  modificado hace poco brilla más.
- **Dimensiones**: cada directorio tiene su tono, su cielo y su suelo, siempre
  los mismos y nunca los de su padre. Se entra por un portal.
- **Agujero negro**: el directorio padre (`..`). La raíz no tiene.
- **Edificio rojo**: sin permiso. **Blanquecino**: enlace simbólico.

## Controles

Al entrar, el programa coge el ratón: moverlo es mirar y la mirilla del centro es lo que
se pulsa. **Esc lo suelta** y un clic en la ciudad lo vuelve a coger. Se suelta solo al
cambiar de ventana y al ver un vídeo. Con `--raton-libre` no lo coge nunca, y se mira
arrastrando.

| | |
|---|---|
| Clic | volar hasta lo que marca la mirilla |
| Otro clic / Enter | entrar en el directorio, ver la foto o el vídeo, escuchar la canción, abrir el archivo |
| Doble clic | abrir el archivo fuera |
| Clic derecho, Retroceso, botón VOLVER o clic en el agujero negro | subir al directorio padre |
| Tab / Ctrl+F | buscar en todo lo que cuelga de aquí y volar hasta el resultado |
| Flechas | ventana o edificio de al lado |
| W A S D, Q E | pilotar a mano (Mayús: turbo) |
| Ratón / rueda | mirar alrededor / empujón |
| Esc | soltar el ratón |
| R | vista panorámica |
| H | mostrar archivos ocultos |
| M, o el botón de abajo a la derecha | quitar todo el sonido |
| Mayús+M / N / + - | solo la música / otra pieza / volumen |
| T / C | cambiar de paleta / quitar el efecto de tubo |
| O | abrir en el explorador normal (cobarde) |
| F1, F5, F11, Ctrl+Q | ayuda, recargar, pantalla completa, salir |

Opciones de arranque: `synthdir84 --help`.

## Compilar en cada sistema

Hace falta [Rust](https://rustup.rs) y una gráfica con OpenGL.

- **Linux**: `cargo build --release --locked` con X11 o XWayland. Para el sonido hace falta el paquete de desarrollo de
  ALSA: `libasound2-dev` en Debian y Ubuntu, `alsa-lib-devel` en Fedora.
- **Windows**: `cargo build --release` con las Build Tools de Visual Studio.
  Por encima de `C:\` está la ciudad de las unidades de disco.
- **macOS**: `cargo build --release` con las herramientas de Xcode.

Probado de verdad solo en Linux. En Windows y macOS el código pasa
`cargo check`, pero nadie lo ha ejecutado todavía.

## Por dentro

| | |
|---|---|
| `escaner.rs` | lectura del disco en hilos aparte |
| `plano.rs` | urbanismo: dónde va y cuánto mide cada torre |
| `vuelo.rs` | camino por las calles (Dijkstra) y piloto automático |
| `ciudad.rs` | un directorio hecho ciudad: apuntar, miradores, choques |
| `render.rs`, `letras.rs`, `shaders/` | dibujo; las ventanas son un shader, no geometría |
| `idioma.rs`, `lang/` | textos en cada idioma |
| `visor.rs` | visualizadores de música |
| `cine.rs`, `cinta.rs` | la pantalla gigante / de dónde salen los fotogramas |
| `sinte.rs`, `sonido.rs` | compositor y sintetizador / mezcla y reloj de los vídeos |
| `tema.rs` | paletas y dimensiones |
| `app.rs`, `hud.rs` | controles, saltos entre ciudades, interfaz |
| `guion.rs` | manejo automático para pruebas y capturas |

## Pruebas

`cargo test --locked` comprueba, entre otras cosas, que el piloto automático no
atraviesa ningún edificio y que los enlaces en bucle no cuelgan el rastreo.
Para la prueba adicional de sincronización usa un vídeo con sonido de al menos
diez segundos y una tarjeta de sonido disponible. La prueba pone el volumen a cero.

```bash
VIDEO=/ruta/al/video.mp4 cargo test --release --locked -- --ignored --nocapture sincronia
```

En Omarchy, `bash tests/omarchy.sh` valida el manifiesto y simula los clics en
Quickshell sin tocar la barra. `omarchy agent look plugin .` muestra una vista
previa con el tema actual.

## Licencias

Código de SynthDir84 y plugin de Omarchy bajo [licencia MIT](LICENSE).

Fuente: [VT323](https://fonts.google.com/specimen/VT323), de Peter Hull, con licencia
SIL OFL (`assets/VT323-OFL.txt`).
