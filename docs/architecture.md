# Arquitectura

Monolito modular por features, con fronteras explícitas entre estado, sistema
operativo y vista. Es la misma forma de `gentle-shell-gpui`, reducida a lo que
este producto necesita.

La app es **una sola ventana transparente** estilo Veadotube Mini: escenario
con el avatar a pantalla completa del área cliente, paneles de
configuración flotando por encima y botón para ocultar la interfaz. Con
la interfaz oculta, en OBS solo sale el personaje.

## Componentes

```mermaid
flowchart TD
    Main["main: arranque y composición"] --> Window["window: opciones y apertura única"]
    Main --> App["app: AppState global"]
    Window --> Settings["features/settings: esquema y vista única"]
    Settings --> Stage["escenario: fondo, rejilla y avatar arrastrable"]

    App --> Audio["features/audio: hilo dueño, RMS, VAD"]
    App --> Settings
    Settings --> State["AppState (observado)"]
    Settings --> UI["shared/ui: tokens"]
    Settings --> Native["win32: icono y selector de color"]
```

| Pieza | Responsabilidad | No hace |
| --- | --- | --- |
| `src/main.rs` | `application().run`, rutas, ajustes y apertura de la ventana única. | lógica de producto |
| `src/app.rs` | `AppState`: ajustes, boca, estado de audio, handle de la ventana y escena; bomba canal → `notify` | dibujar ni decidir VAD |
| `src/window.rs` | `WindowOptions` de la ventana única (`PNGTuber Lite`, fondo transparente) y apertura | controles |
| `src/win32.rs` | `unsafe` aislado: traer al frente, selector de color e icono de ventana (`set_window_icon` con `WM_SETICON`) | reglas de negocio |
| `features/avatar` | validar/copiar PNG y decodificar una vez; las texturas las comparten escenario y miniaturas | conocer el audio ni GPUI |
| `features/audio` | enumerar dispositivos, hilo dueño, stream cpal, VAD, eventos | tocar GPUI |
| `features/settings` | esquema v1, rutas de datos, escritura atómica y la vista única (barras y paneles flotantes + escenario + ocultar interfaz) | abrir más ventanas |
| `shared/ui` | tokens y piezas visuales | conocer features |

## Hilos

```text
Hilo principal (GPUI)
  ventana única (escenario + barras + panel)
        ▲
        │ async-channel (solo cambios de boca / estado)
        │
Tarea GPUI ── recv().await ── AppState::on_audio_event → notify
        ▲
        │ async-channel acotado (8)
        │
Hilo dueño de audio ── dormido en recv_blocking
        │  Apply(config)
        ▼
Stream WASAPI (cpal) ── callback: RMS → VAD → try_send solo al cambiar
        │
        └─ AtomicU32 con el último dBFS (solo lo leen los medidores)
```

- El callback de captura no asigna, no bloquea y no consulta el reloj.
- El hilo dueño reconcilia la configuración: apaga, enciende, cambia de
  dispositivo o solo actualiza la sensibilidad (atómica, sin reconstruir).
- En silencio no se notifica a la UI. Hablando hay una notificación por
  transición, no un frame por buffer.
- Un cambio de boca produce **una** notificación; la vista observa `AppState`.
- Los medidores de nivel no usan el canal: leen un `AtomicU32` cada 45 ms
  mientras la ventana existe. La boca y las miniaturas comparten las
  texturas ya decodificadas de `AppState`; no se duplica el stream ni se
  vuelve a decodificar.
- El avatar se arrastra dentro del escenario con `on_mouse_down/move/up` de
  GPUI (sin `SetWindowPos` ni bucle modal): el desplazamiento vive en
  `StageSettings` y se persiste al soltar el botón, no en cada píxel. La
  rueda ajusta la escala y persiste por paso, como los steppers.
- Clic derecho en el escenario (o botón **Ocultar interfaz**) alterna
  `show_ui`: oculta, solo quedan el avatar y el fondo. Es estado de sesión,
  no se persiste: siempre arranca visible.
- La ventana tiene título único (`PNGTuber Lite`) para distinguirla en OBS
  y recibe el icono con `win32::set_window_icon`.
- El icono del `.exe` y sus metadatos son un recurso PE: `build.rs` compila
  `assets/icon.ico` con `winresource` (`rc.exe` del Windows SDK). La versión
  que muestra la cabecera sale de `CARGO_PKG_VERSION`.
- Cerrar la ventana sale de toda la app: `on_window_should_close` llama a
  `cx.quit()`. El botón **Salir de la app** hace lo mismo; minimizar y
  maximizar siguen siendo nativos.

## Flujo de datos

```mermaid
flowchart LR
    Mic["Micrófono"] --> RMS["RMS → dBFS"]
    RMS --> VAD["Vad (ataque 40 ms / cierre 250 ms)"]
    VAD -->|cambio| Chan["async-channel"]
    Chan --> App["AppState.mouth_open"]
    App -->|notify| Stage["escenario: img(cerrado|abierto) + medidores"]
    App -->|notify| Panel["miniaturas + estado HABLANDO/SILENCIO"]
```

La posición del avatar en el escenario (`offset_x/y`) y su escala se
persisten en `settings.json` dentro de `stage`, junto al fondo y la rejilla.

## Persistencia

```text
%APPDATA%\pngtuber-lite\
├── settings.json      esquema v1 (+ `stage` con valores por defecto)
└── avatars\
    ├── closed.png
    └── open.png
```

- JSON corrupto o `schema_version != 1` → valores por defecto.
- Escritura en `settings.json.tmp` + `fs::rename` (en Windows reemplaza).
- Los PNG se copian al directorio de datos para no depender del original.

## Reglas de dependencia

1. `vad.rs` y `settings/mod.rs` no dependen de GPUI ni de cpal.
2. `stream.rs` depende de cpal, nunca de GPUI.
3. Las vistas dependen de `AppState` y `shared`; nunca al revés.
4. `shared` no conoce ningún feature.
5. `unsafe` solo en `win32.rs` (plataforma) y aislado por función.
6. Los tipos se quedan privados salvo que crucen una frontera real.

## Decisión sobre GPUI

GPUI en Windows mantiene un hilo de VSync que invalida las ventanas visibles en
cada refresco. Eso fija un piso de CPU (~1,2 % de un núcleo medido en el
proyecto base de 1000×700). Se acepta en el MVP. Con una sola ventana el coste
es el de esa ventana; no hay segunda superficie transparente que invalidar.
