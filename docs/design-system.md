# Sistema de diseño

Una sola ventana estilo Veadotube Mini, un solo tema oscuro y controles
propios. La paleta replica las variables de **shadcn/ui en modo oscuro**;
la composición sigue a `gentle-shell-gpui`. Todo sale de `src/shared/ui.rs`.

## Disposición (Veadotube Mini, paneles flotantes)

```text
┌──────────────────────────────────────────────────────────────┐
│ · P PNGTuber Lite · estado #1 · HABLANDO · [Ocultar] ·  (flota)
│ [M]                                                          │
│ [#]              E S C E N A R I O                           │ [Estado #1]
│ [B]   medidor ┃  avatar arrastrable          [Ocultar]       │ [Micrófono]
│ [C]                                                          │ [Sensib.]
│ [?]     dB · ━━━━━●━━━ · HABLANDO              (flota)       │ [Escena]
│                                                              │ [Interfaz]
└──────────────────────────────────────────────────────────────┘
```

- Todo flota sobre el escenario a pantalla completa: barra superior,
  barra izquierda, panel derecho y barra de nivel. Clic derecho alterna.
- Con la interfaz oculta solo quedan el avatar y el fondo: es lo que
  captura OBS (transparente real o chroma + `Chroma Key`).
```

- Barra izquierda flotante: mismo vidrio que el panel (`settings_rail`,
  radio 14). Botones `settings_rail_button` de 56 px (icono Tabler 18 px +
  etiqueta): MIC, REJILLA, fondo (muestra el actual y rota), CENTRAR
  y AYUDA.
- Escenario a pantalla completa: fondo transparente, chroma, color
  personalizado en hexadecimal (se ingresa en hexadecimal, por ejemplo
  `#00B140`), oscuro o cuadros; rejilla opcional. El avatar se
  arrastra con el botón izquierdo y la rueda ajusta la escala.
- Panel derecho flotante: Avatar, Audio, Escena y Aplicación (variante B ·
  Áreas). Audio junta Micrófono y Sensibilidad con sub-rótulos; cada grupo
  muestra su resumen en la cabecera y se pliega sin perder controles.
- Barra superior flotante: mismo vidrio que el panel (`settings_topbar`,
  radio 14). Marca `settings_brand`, chips de estado y
  `settings_ghost_button` con `eye-off` para ocultar la interfaz.
- Con la interfaz oculta (botón o clic derecho) solo quedan el avatar y
  el fondo: transparente real sin filtros, o chroma + `Chroma Key`.

## Tokens

| Token | Valor | Uso |
| --- | --- | --- |
| `window_bg` | `#09090b` | fondo de la ventana (`--background`) |
| `card_bg` | `#0c0c0e` | tarjetas y fondos de botón secundario |
| `muted_bg` | `#18181b` | filas, pozos, controles segmentados |
| `checker_dark` | `#0d0d0f` | casilla oscura del tablero de cuadros |
| `checker_light` | `#1c1c20` | casilla clara del tablero de cuadros |
| `hover_bg` | `#27272a` | hover de filas y botones |
| `active_bg` | `#3f3f46` | control pulsado |
| `border` | `#27272a` | bordes de tarjetas y controles |
| `border_subtle` | `#1f1f23` | separadores internos |
| `fg` | `#fafafa` | texto principal (`--foreground`) |
| `muted` | `#a1a1aa` | texto secundario (`--muted-foreground`) |
| `faint` | `#71717a` | pistas, escalas y placeholders |
| `primary` | `#fafafa` | botón principal y switch encendido |
| `primary_fg` | `#18181b` | texto sobre el botón principal |
| `success` | `#34d399` | micrófono escuchando / boca abierta |
| `warning` | `#fbbf24` | umbral del VAD y avisos |
| `danger` | `#f87171` | errores |
| `destructive` | `#7f1d1d` | salir de la aplicación |
| `chroma_green` | `#00b140` | fondo para `Chroma Key` |
| `chroma_blue` | `#0044ff` | alternativa si el avatar es verde |
| `chroma_magenta` | `#ff2fd6` | alternativa si la escena es azul |
| `stage_dark` | `#131316` | escenario neutro sin chroma |
| `panel_float` | `#0c0c0e` 95 % | paneles flotantes sobre el escenario |
| `grid_line` | `#ffffff` 14 % | líneas de la rejilla del escenario |

## Piezas

- `section(title, description)`: título de sección + descripción; la card va
  debajo con `gap_3`.
- `card()`: superficie `card_bg`, borde `1px`, radio `lg`, `overflow_hidden`.
  Las filas ponen su padding; `card_body()` añade `p(16)` y `gap_4`.
- `rail_button(id, glyph, label, active)`: botón de la barra izquierda,
  glifo ASCII en negrita + etiqueta tenue; el activo lleva fondo y borde.
- `vertical_meter(fill, threshold, speaking)`: medidor vertical de 10 px con
  relleno, umbral ámbar y color de éxito al hablar.
- `stage_grid(columns, rows)`: líneas verticales y horizontales sobre el
  escenario, debajo del avatar.
- `row()`: 52 px, padding horizontal 12, radio `md`.
- `label()` / `hint()` / `section_label()`: 14 px principal, 12 px tenue,
  12 px mayúsculas.
- `button()`: secundario (fondo oscuro + borde). `ghost_button()`: acciones
  discretas. `destructive_button()`: salir. `icon_button()`: cuadrado de 32 px.
- `switch(on)`: 36×20, knob de 16, animación de estado con color.
- `list_row(selected)`: fila de micrófono con `radio()` y hover.
- `segmented()` / `segment()`: presets de sensibilidad y fondos de escena.
- `meter(fill, threshold, speaking)`: barra de 12 px con relleno, umbral ámbar
  y color de éxito al hablar.
- `notice(message, color)`: aviso con tinte, descartable desde la vista.
- `checkerboard(columns, rows)`: fondo de cuadros para el modo Cuadros.

## Panel de ajustes (V1 Zinc)

Cuatro grupos desplegables: Avatar, Audio, Escena y Aplicación. Audio
contiene dos sub-bloques (Micrófono y Sensibilidad). Se conserva toda la
funcionalidad; solo cambia la composición. La barra superior, la barra
izquierda, el escenario y la ayuda de OBS siguen con los tokens globales
de arriba.

Los desplegables son estado de UI (`groups: [bool; 4]` en `SettingsView`):
no se persisten en `settings.json`. En el primer arranque se abre Avatar;
cuando ya hay dos PNG, se abre Audio. El clic va solo en la cabecera,
nunca en el cuerpo.

### Tokens del panel

| Token | Valor | Uso |
| --- | --- | --- |
| `settings_panel` | `#09090b` 95 % | fondo del panel |
| `settings_panel_border` | `#ffffff` 10 % | borde del panel |
| `settings_card` | `#ffffff` 4 % | tarjetas/grupos |
| `settings_card_border` | `#ffffff` 9 % | borde de tarjetas |
| `settings_line` | `#ffffff` 7 % | separadores |
| `settings_text` | `#fafafa` | texto principal |
| `settings_muted` | `#a1a1aa` | texto secundario |
| `settings_faint` | `#71717a` | pistas y resúmenes |
| `settings_accent` | `#fafafa` | botón principal y switch encendido |
| `settings_accent_ink` | `#18181b` | texto sobre el acento |
| `settings_ghost` | `#ffffff` 4 % | fondos fantasma |
| `settings_well` | `#ffffff` 4 % | pozos (miniaturas, hexadecimal) |
| `settings_selected` | `#ffffff` 8 % | fila elegida y pista del medidor |
| `settings_hover` | `#ffffff` 5 % | hover de cabeceras |
| `settings_tile` | `#ffffff` 6 % | pastilla de icono |
| `settings_tile_border` | `#ffffff` 12 % | borde de pastilla |
| `settings_danger_bg` | `#f87171` 5 % | zona roja |
| `settings_danger_border` | `#f87171` 28 % | borde de zona roja |

Semánticos reutilizados: `success()`, `warning()` y `danger()`.

### Piezas del panel

- `settings_group_header(id, icon, title, summary, dot, open)`: cabecera de
  52 px con pastilla de 28 px, icono de 16 px, título `text_sm` semibold,
  resumen `text_xs` con `truncate()`, punto opcional de 5 px y chevron de
  14 px (`chevron-up` abierto, `chevron-down` cerrado).
- `settings_group_body()`: cuerpo con `p(9)`, `gap_2` y separador superior.
- `settings_sub_label(icon, text)`: rótulo de sub-bloque con icono de 12 px.
- `settings_switch(id, on)`: 36×20, knob de 16; encendido `settings_accent()`
  con knob `settings_accent_ink()`, apagado `rgba(0xffffff1a)`.
- `settings_device_row(id, selected)` + `settings_radio(selected)` +
  `settings_check(color)`: fila de 36 px para micrófonos; el tile de fondo
  (`background_tile` en `view.rs`) la reutiliza con muestra de 14 px.
- `settings_meter(fill, threshold, speaking)`: pista tenue, relleno claro
  (o `success()` al hablar) y umbral ámbar de 2 px con punto de 6 px.
- `settings_button()` / `settings_ghost_button()` / `settings_icon_button()`
  / `settings_danger_button()`: acciones del panel, con icono Tabler opcional.
- `settings_segmented()` / `settings_segment()`: presets Baja/Media/Alta.
- `settings_value_badge()` / `settings_divider()` / `settings_label()` /
  `settings_hint()` / `settings_panel_label()`: apoyo del panel.

Radios del panel: 18 px (panel), 12 px (grupo), 8–10 px (tiles y controles).
El vidrio se logra con tarjetas translúcidas y bordes, sin sombras.

### Barras flotantes (V1 Zinc)

La barra superior y la izquierda usan el mismo vidrio que el panel:
`settings_panel()` + `settings_panel_border()`, radio 14.

- `settings_topbar()`: fila con marca `settings_brand()` (pastilla 24 px,
  radio 8), chips de estado y `settings_ghost_button` con `eye-off`.
- `settings_rail()`: columna de 72 px con botones `settings_rail_button`
  de 56 px (icono Tabler 18 px + etiqueta `text_xs`): `microphone`,
  `grid-3x3`, `palette`, `crosshair` y `help`. El activo lleva fondo
  `settings_selected()` y borde; el resto, hover tenue.
- Diálogo de ayuda: tarjeta de 360 px con el vidrio del panel (radio 18),
  cabecera con tile `help.svg` y cierre con `x.svg`, 4 pasos numerados
  con `settings_step_number` (pastilla 24 px, radio 8) y botón
  `Entendido` que la cierra.

## Reglas

1. Ningún feature escribe `rgb`/`rgba` directamente: usa un token. Las
   únicas excepciones son los velos translúcidos sobre el escenario
   (`rgba(0x00000088)` y `rgba(0x000000aa)`), que no son colores de tema.
2. Radios: `md` (botones, filas, segmentos), `lg` (tarjetas), `full` (switch,
   radio, medidor). No se inventan otros.
3. Alturas: 32 px (botón), 40 px (fila de micrófono y miniatura), 52 px (fila
   de ajuste), 56 px (cabecera). El panel usa `p(16)`.
4. Texto: `text_sm` para contenido, `text_xs` para apoyo, `text_lg` solo para
   la lectura de dB.
5. Separación: `gap_2` dentro de un control, `gap_3` dentro de una card,
   `gap_6` entre secciones.
6. Todo control clicable tiene `cursor_pointer`, `hover` y `active`. El estado
   seleccionado no depende solo del color: usa radio, chip o texto.
7. El escenario es transparente por píxel (`Transparent`) o un chroma
   sólido a elegir (verde, azul, magenta o personalizado en hexadecimal). La
   rejilla y los medidores flotan por encima solo con la interfaz visible.
8. El panel derecho flota con su propio scroll; el escenario ocupa toda
   el área cliente. Ninguna sección puede quedar cortada.
9. Cerrar la ventana sale de toda la app: `on_window_should_close` llama a
   `cx.quit()`. **Salir de la app** hace lo mismo.
10. No hay animaciones de entrada. Los medidores son el único movimiento y
    solo corren mientras la ventana existe.
