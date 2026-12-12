<p align="center"><img src="assets/icon.svg" width="96" height="96" alt="Icono de PNGTuber Lite"></p>

# PNGTuber Lite

[![Build](https://github.com/roldyoran/pngtuber-lite/actions/workflows/build.yml/badge.svg)](https://github.com/roldyoran/pngtuber-lite/actions/workflows/build.yml)

Ventana única estilo Veadotube Mini para un avatar PNGTuber: escenario
central con el avatar, barra de escena a la izquierda y panel de estado,
micrófono y sensibilidad a la derecha. Abre y cierra la boca con tu voz.
Sin IA, sin reconocimiento de voz y sin modelos: solo RMS, histéresis
y dos imágenes.

- Rust + GPUI (sin Electron, sin webview).
- Dos PNG (boca cerrada / boca abierta) con transparencia real por píxel.
- VAD por umbral en dBFS con tiempos de ataque/cierre para no parpadear.
- Selección de micrófono por identificador estable.
- Todo en una pantalla flotante al estilo Veadotube: la interfaz flota
  sobre el escenario y se puede ocultar para que OBS capture solo al
  personaje (clic derecho o botón **Ocultar interfaz**).
- Avatar arrastrable en el escenario y rueda para el tamaño; fondo
  transparente, chroma (verde/azul/magenta), color personalizado en
  hexadecimal o cuadros para previsualizar con transparencia.
- Ajustes con guardado automático, sin botón Guardar.

## Requisitos

- Windows 10 1903 o superior (x86_64).
- Un micrófono que exponga entrada por WASAPI.
- Dos PNG con transparencia. No se incluyen avatares de ejemplo.

## Instalación

Este repositorio **no se compila en local**: el único verificador es GitHub
Actions.

1. Haz push a `main` (o lanza el workflow `Build` a mano).
2. Abre la pestaña **Actions → Build → último run → Artifacts**.
3. Descarga `pngtuber-lite-windows-x86_64` y descomprime
   `pngtuber-lite.exe`.

> `cargo build --release` ya produce el binario final. El `.exe` usa el
> subsistema de Windows: al abrirlo **no** aparece una ventana de consola.

## Primer arranque

La app abre la ventana única: escenario en el centro, menú con todos los
ajustes a la izquierda y medidor de nivel a la derecha.

1. En el menú **Avatar**, elige el PNG de boca cerrada y el de boca abierta.
   El avatar del escenario cambia al ritmo de tu voz.
2. En **Micrófono** (grupo Audio o botón de micrófono abajo a la derecha,
   que abre la modal), elige el dispositivo (o deja el predeterminado del
   sistema) y comprueba que el estado diga *Escuchando*.
3. En **Sensibilidad**, habla y observa el medidor vertical: el rombo
   ámbar marca el nivel al que la boca se abre. Arrastrá el rombo, o usá
   −/+ y los presets, hasta que la etiqueta cambie entre `SILENCIO` y
   `HABLANDO` con tu voz normal, sin abrirse con ruido de fondo.
4. Arrastrá el avatar en el escenario para colocarlo y usá la rueda para su
   tamaño. Elegí el fondo: transparente (solo sale el personaje), verde,
   azul, magenta, personalizado (ingresá el color en hexadecimal) o cuadros.
5. Para transmitir, ocultá la interfaz (botón del ojo abajo a la izquierda,
   en **Aplicación**, o clic derecho en el escenario). En OBS solo aparecerá
   el personaje; clic derecho para traerla de vuelta.

Los cambios se guardan solos en `%APPDATA%\pngtuber-lite\settings.json`,
junto a una copia de los PNG en `avatars\`.

## Uso diario

- **Mover:** botón izquierdo sobre el avatar, dentro del escenario.
- **Tamaño:** rueda del ratón sobre el escenario.
- **Ocultar interfaz:** ojo abajo a la izquierda, en **Aplicación** o clic
  derecho en el escenario. Solo queda el personaje sobre fondo
  transparente: ideal para OBS. Clic derecho para mostrarla de nuevo.
- **Fondo:** en **Escena**: lista de fondos y campo hexadecimal (ingresá el
  color en hexadecimal, con o sin #, por ejemplo `#00B140` o `00B140`).
- **Rejilla:** interruptor en **Escena** para la guía de centrado.
- **Micrófono:** interruptor en **Audio**; el botón de micrófono abajo a la
  derecha abre la modal para elegir el dispositivo.
- **Sensibilidad:** arrastrando el rombo del medidor vertical, o con −/+ y
  los presets en **Audio**.
- **Ayuda OBS:** botón **?** en la cabecera del menú, con los pasos de
  captura.
- **Salir del todo:** botón **Salir de la app** en **Aplicación**.

## Captura en OBS

La ventana única está pensada para `Captura de ventana`:

1. En OBS, añade una fuente **Captura de ventana**.
2. Como método elige **Windows 10 (1903 y posteriores)** (WGC). El método
   automático usa BitBlt para esta clase de ventana y sale en negro.
3. En ventana elegí **PNGTuber Lite** y activá **Client Area** (recorta la
   barra de título: solo sale el área del escenario).
4. Ocultá la interfaz de la app: en OBS solo aparecerá el personaje.
5. Si usás fondo verde, azul, magenta o personalizado, agregá el filtro
   **Chroma Key** a la fuente y elegí el color correspondiente. Con fondo
   transparente no necesitás ningún filtro.
6. Recortá la fuente si querés encuadrar solo al personaje.

> Si con WGC quedara una línea de 1 px en el borde, activá **Client Area**
> en las propiedades de la fuente de OBS.

## Presupuesto

El objetivo del proyecto es medido, no supuesto. Límites del MVP en
`docs/benchmarks.md`: RAM privada ≤ 40 MB, working set ≤ 70 MB, CPU en reposo
≤ 1,5 % de un núcleo, CPU hablando ≤ 3 %, arranque < 400 ms y binario ≤ 16 MB.
El piso de GPUI en Windows (hilo de VSync) es conocido y se declara.

## Estructura

```text
src/
├── main.rs          arranque: abre la ventana única
├── app.rs           AppState + bomba de eventos de audio
├── window.rs        opciones y apertura de la ventana única
├── win32.rs         shim aislado: icono y ventana
├── shared/ui.rs     tokens y controles propios
└── features/
    ├── avatar/      carga, copia y decodificación de PNG
    ├── audio/       cpal, RMS y VAD puro con tests
    └── settings/    esquema v1, escritura atómica y vista única
```

## Documentación

- `docs/architecture.md`: módulos, hilos y fronteras.
- `docs/design-system.md`: tokens y reglas visuales.
- `docs/benchmarks.md`: cómo se mide y qué se midió.
- `docs/development.md`: CI, lockfile y convenciones.
- `odd/tasks/2026-11-25-pngtuber-lite-mvp.md`: plan ODD y evidencia.

## Licencia

MIT — ver [LICENSE](LICENSE). El binario no empaqueta fuentes ni iconos de terceros.
