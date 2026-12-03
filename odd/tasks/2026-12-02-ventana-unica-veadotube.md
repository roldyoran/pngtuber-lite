# Ventana única estilo Veadotube Mini

- **Estado:** `checking` · pendiente push y CI
- **Fecha:** 2026-12-02
- **Origen:** pedido del humano con captura de Veadotube Mini
- **Fase anterior:** [`2026-11-27-profesionalizacion.md`](2026-11-27-profesionalizacion.md)

## Qué pidió el humano

Que `pngtuber-lite` sea de una sola pantalla, más parecida a Veadotube Mini
en interfaz y formas de uso: una ventana con el avatar al centro y barras
laterales, en vez de ajustes + overlay transparente separados.

## Decisiones

- **D1 · Una sola ventana.** Se eliminan la ventana de ajustes separada y el
  overlay transparente (`AvatarView`, `show_avatar_overlay`, `park_avatar`,
  `resize_avatar`, `set_bounds`, `set_width/height`). `window.rs` abre solo
  `PNGTuber Lite` (1120×700, mínima 900×600) y la X cierra toda la app.
- **D2 · Escenario = lo que sale en OBS.** Fondo verde (defecto), azul,
  magenta, oscuro o cuadros; rejilla opcional; medidor vertical con umbral
  a la izquierda y barra de nivel translúcida abajo. Con chroma se agrega
  un filtro `Chroma Key` en la fuente `Captura de ventana` (WGC).
- **D3 · Manipulación directa.** El avatar se arrastra con el botón
  izquierdo (desplazamiento en `StageSettings`, se persiste al soltar) y
  la rueda ajusta la escala (0.2–4.0, persiste por paso). Botón **C** /
  **Centrar avatar** restaura encuadre y tamaño.
- **D4 · Barras como Veadotube.** Izquierda: MIC, REJILLA, fondo (rota y
  muestra el actual), CENTRAR y AYUDA (overlay con los pasos de OBS).
  Derecha con scroll: Estado #1 (miniaturas + Elegir), Micrófono,
  Sensibilidad (medidor + presets) y Escena (fondos, rejilla, tamaño,
  siempre visible).
- **D5 · Esquema v1 compatible.** Se agrega `stage` con `#[serde(default)]`:
  los `settings.json` viejos cargan con escena por defecto. Se quitan los
  campos de geometría del overlay (`x/y/width/height`); serde ignora las
  claves viejas al leer.
- **D6 · Sin HWND manual.** El arrastre vive en GPUI (`on_mouse_move/up`,
  `persist` al soltar); `win32.rs` conserva solo topmost e icono.

## Referencia investigada

`veado.tube/docs/usage/mini` (v2.2): izquierda = ajustes del programa
(micrófono, sensibilidad con dos deslizadores, fondo, guardado `.veado`);
derecha = estados del avatar (4 imágenes por estado, efectos, atajos);
centro = avatar arrastrable sobre fondo chroma con rejilla.

## Evidencia

- Push a `main` → `fmt --check` en CI; `clippy -D warnings`, `test` y
  `build --release` si cambia `src/`.
- Prueba humana pendiente: importar 2 PNG, arrastrar, rueda, fondos,
  captura en OBS con Chroma Key y guardado de `stage` en `settings.json`.
