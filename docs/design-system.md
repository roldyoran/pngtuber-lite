# Sistema de diseño

Una sola ventana estilo Veadotube Mini, un solo tema oscuro y controles
propios. La paleta replica las variables de **shadcn/ui en modo oscuro**;
la composición sigue a `gentle-shell-gpui`. Todo sale de `src/shared/ui.rs`.

## Disposición (Veadotube Mini)

```text
┌──────────────────────────────────────────────────────────────┐
│ cabecera 56 px: marca · título · estado #1 · HABLANDO        │
├────┬───────────────────────────────────────────┬─────────────┤
│ b  │                                           │ panel 304 px│
│ a  │          ESCENARIO (fondo + rejilla)      │ scroll:     │
│ r  │                                           │ estado #1   │
│ r  │   medidor vertical · avatar arrastrable   │ micrófono   │
│ a  │                                           │ sensibilidad│
│ 64 │   barra inferior: dB · nivel · umbral     │ escena      │
│ px │                                           │             │
├────┴───────────────────────────────────────────┴─────────────┤
│ pie: pista OBS · error de guardado · Salir de la app        │
└──────────────────────────────────────────────────────────────┘
```

- Barra izquierda: botones `rail_button` de 48 px (glifo + etiqueta):
  MIC, REJILLA, fondo (muestra el actual y rota), CENTRAR y AYUDA.
- Escenario: fondo chroma u oscuro, rejilla opcional, medidor vertical
  con umbral a la izquierda y barra de nivel translúcida abajo. El avatar
  se arrastra con el botón izquierdo y la rueda ajusta la escala.
- Panel derecho: secciones Estado #1, Micrófono, Sensibilidad y Escena.
- Lo que se ve en el escenario es lo que sale en OBS: con fondo verde,
  azul o magenta se agrega un filtro `Chroma Key` en la fuente.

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
7. El escenario es opaco: el fondo lo pinta la vista (chroma u oscuro), no
   una ventana transparente. La rejilla y los medidores van debajo o a los
   bordes para no tapar el avatar.
8. El panel derecho hace scroll; el escenario nunca. Ninguna sección puede
   quedar cortada: con ventanas bajas, el panel desplaza y el escenario se
   encoge.
9. Cerrar la ventana sale de toda la app: `on_window_should_close` llama a
   `cx.quit()`. **Salir de la app** hace lo mismo.
10. No hay animaciones de entrada. Los medidores son el único movimiento y
    solo corren mientras la ventana existe.
