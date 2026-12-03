# Sensibilidad arrastrable + color con GPUI Kit

- **Estado:** `checking` · pendiente push y CI
- **Fecha:** 2026-12-02
- **Origen:** captura del humano + pedido directo
- **Fase anterior:** [`2026-12-02-color-profesional.md`](2026-12-02-color-profesional.md)

## Qué reportó el humano

1. La rayita amarilla del umbral se veía rota (flotando sobre la barra) y,
   sobre todo, no se podía colocar donde se quisiera: el umbral debe
   ponerse a mano, con comodidad, sin perder nada de lo que había.
2. El botón **Elegir…** (selector nativo `ChooseColorW`) tiraba un error:
   mejor usar un componente de GPUI Kit.

## Decisiones

- **D1 · Deslizador del kit.** `component::slider::Slider` con estado
  `SliderState` (0–100, paso 1) y thumb ámbar (`text_color`). Arrastrar o
  clicar la barra persiste la sensibilidad igual que antes. Se mantienen
  medidor, lectura exacta en dB, −/+, presets Baja/Media/Alta y chip de
  estado. Fuera la tira de 24 segmentos (la reemplaza el deslizador).
- **D2 · Medidor con tick integrado.** Reescrito `ui::meter`: la pista
  recorta el relleno y la rayita va como hermana a caballo de la pista
  (margen negativo), para que nunca flote ni se recorte. Actualizado el
  texto de ayuda (la barra lateral ya no existe).
- **D3 · Color con el kit.** `component::color_picker::ColorSelect` con
  colores destacados de chroma. Paletas, hexadecimal y deslizadores
  incluidos; se aplica al fondo al instante. Fuera muestra propia,
  insignia hex, botón **Elegir…**, canales R/G/B, `win32::pick_color`,
  `AppState::pick_custom_color` y el feature `Win32_UI_Controls_Dialogs`.
- **D4 · Sincronización con guardas.** Los estados del kit viven en la
  vista y se sincronizan en `render` solo cuando difieren (sin bucles):
  presets/−/+ empujan al deslizador; el fondo personalizado empuja al
  selector.
- **D5 · Tema oscuro del kit.** `main` activa `ThemeMode::Dark` tras
  `gpui_kit::init` para que deslizador y selector combinen. Sin `assets`:
  el campo de color no usa iconos, solo texto y muestras.
- **D6 · `Cargo.toml`.** `gpui-kit` suma `features = ["component"]`;
  `Cargo.lock` regenerado con `cargo metadata` (red disponible).

## Evidencia

- Push a `main` → `fmt --check` en CI; `clippy -D warnings`, `test` y
  `build --release` si cambia `src/`.
- Prueba humana pendiente: arrastrar el punto amarillo, abrir el selector
  de color, confirmar que el fondo cambia y persiste (`stage.custom_*`).
