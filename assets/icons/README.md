# Iconos del panel de ajustes

19 SVG outline de [Tabler Icons](https://tabler.io/icons) (licencia MIT),
24×24, `stroke="currentColor"`, sin relleno.

- `photo.svg`, `photo-plus.svg`
- `microphone.svg`, `wave-sine.svg`
- `palette.svg`, `grid-3x3.svg`, `layout-sidebar.svg`
- `refresh.svg`, `check.svg`, `minus.svg`, `plus.svg`
- `crosshair.svg`, `eye-off.svg`, `power.svg`, `color-picker.svg`
- `chevron-down.svg`, `chevron-up.svg`, `help.svg` (`question-mark`), `x.svg`

GPUI los tiñe con `text_color`: el trazo usa `currentColor`, así que el
color lo pone el estilo y no el archivo. Se cargan embebidos con
`src/assets.rs` (`include_bytes!`), sin `gpui-kit-assets` ni crates nuevas.
