# Interfaz flotante con ocultar UI, fondo transparente y color personalizado

- **Estado:** `checking` · pendiente push y CI
- **Fecha:** 2026-12-02
- **Origen:** pedido del humano con la captura de Veadotube Mini como referencia
- **Fase anterior:** ventana única estilo Veadotube Mini (mismo día)

## Qué pidió el humano

Que las configuraciones floten por encima del escenario (como Veadotube /
PNGTuber), que el fondo pueda ser totalmente transparente y que un botón
oculte la interfaz para que en OBS solo aparezca el personaje. Además:
poder elegir un color de fondo específico (como VTuber), no solo presets.

## Decisiones

- **D1 · Ventana transparente.** `window_background: Transparent`; la raíz
  ya no pinta `window_bg`. El fondo por defecto pasa a `Transparent`.
- **D2 · Todo flota.** Barra superior, barra izquierda, panel derecho y
  barra de nivel son tarjetas absolutas sobre el escenario a pantalla
  completa (`panel_float` 95 %). Se elimina el pie fijo; Salir vive en la
  sección **Interfaz** del panel.
- **D3 · Ocultar interfaz.** `show_ui` en la vista (sesión, no persistido):
  botón en la barra superior y en **Interfaz**, más clic derecho en el
  escenario para alternar. Oculta, solo quedan avatar y fondo.
- **D4 · Color personalizado.** `StageBackground::Custom` + `custom_r/g/b`
  en `StageSettings` (serde default verde). Tres steppers R/G/B (±8) con
  muestra; mover un canal aplica el fondo al instante. Ciclo del botón **B**:
  transparente → verde → azul → magenta → oscuro → cuadros → personalizado.
- **D5 · OBS.** Ventana `PNGTuber Lite` + `Client Area` + interfaz oculta:
  solo el personaje, sin filtros con fondo transparente; `Chroma Key` con
  verde/azul/magenta/personalizado.

## Evidencia

- Push a `main` → `fmt --check` en CI; `clippy -D warnings`, `test` y
  `build --release` si cambia `src/`.
- Prueba humana pendiente: importar PNGs, ocultar con clic derecho,
  capturar en OBS (transparente y chroma), color personalizado y guardado
  de `stage` en `settings.json`.
