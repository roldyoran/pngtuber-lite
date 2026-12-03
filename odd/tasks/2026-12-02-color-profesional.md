# Selector de color profesional y ajustes sin redundancias

- **Estado:** `checking` · pendiente push y CI
- **Fecha:** 2026-12-02
- **Origen:** pedido del humano probando el programa
- **Fase anterior:** [`2026-12-02-interfaz-flotante.md`](2026-12-02-interfaz-flotante.md)

## Qué pidió el humano

1. Quitar las barras de nivel del escenario (inferior y lateral): solo
   queda la de la sección Sensibilidad.
2. Poner el umbral a mano con el audio a la vista, además de los ±5.
3. Ensanchar la sección de fondo (Transparente/Personalizado se rompía).
4. Al elegir color personalizado, ingresarlo en hexadecimal o con un
   selector de color profesional.
5. Profesionalizar los ajustes sin redundancias.

## Decisiones

- **D1 · Escenario limpio.** Fuera `stage_chrome` (barra inferior y medidor
  vertical). La interfaz visible ahora es: barra superior, barra izquierda,
  panel derecho y ayuda. El medidor vive solo en Sensibilidad.
- **D2 · Umbral manual.** Barra de 24 segmentos bajo el medidor (−20 dB a
  −60 dB): cada clic fija la sensibilidad por posición; el segmento ámbar
  marca el umbral. Convive con −/+, presets y lectura exacta del umbral.
- **D3 · Fondos en lista.** Los 7 fondos pasan de segmentados a filas con
  radio, muestra y chip ACTIVO (como los micrófonos): nada se rompe por
  ancho. Panel derecho de 304 a 320 px.
- **D4 · Color profesional.** `win32::pick_color` abre el selector nativo
  de Windows (`ChooseColorW`, bloqueante como el diálogo de archivos;
  `None` fuera de Windows). Botón **Elegir…** + insignia hexadecimal
  `#RRGGBB` en vivo + canales R/G/B. Requiere feature `Win32_UI_Dialogs`.
- **D5 · Sin redundancias.** Fuera el botón **Ayuda OBS** de Sensibilidad
  (duplicaba la **?** de la barra): la ayuda vive en la barra y el overlay.

## Evidencia

- Push a `main` → `fmt --check` en CI; `clippy -D warnings`, `test` y
  `build --release` si cambia `src/`.
- Prueba humana pendiente: slider manual mirando el medidor, selector
  nativo de color, hex visible y captura en OBS.
