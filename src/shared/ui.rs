//! Tokens y piezas visuales compartidas.
//!
//! La paleta replica las variables de **shadcn/ui en modo oscuro** y la
//! composición sigue a `gentle-shell-gpui`: cabecera fija, cuerpo con scroll,
//! secciones con título y descripción, cards y pie con la acción principal.
//! Ningún feature inventa colores, radios ni alturas: todo sale de aquí.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

// ── Tokens (shadcn/ui · dark) ─────────────────────────────────────────────

/// `--background`: fondo de la ventana.
pub fn window_bg() -> Rgba {
    rgba(0x09090bff)
}

/// `--card`: superficie de las tarjetas, apenas por encima del fondo.
pub fn card_bg() -> Rgba {
    rgba(0x0c0c0eff)
}

/// `--secondary` / `--muted`: pozos, filas y fondos de control.
pub fn muted_bg() -> Rgba {
    rgba(0x18181bff)
}

/// Casilla oscura del tablero de cuadros.
pub fn checker_dark() -> Rgba {
    rgba(0x0d0d0fff)
}

/// Casilla clara del tablero de cuadros.
pub fn checker_light() -> Rgba {
    rgba(0x1c1c20ff)
}

/// `--accent`: hover de filas y botones fantasma.
pub fn hover_bg() -> Rgba {
    rgba(0x27272aff)
}

/// Fondo de un control pulsado.
pub fn active_bg() -> Rgba {
    rgba(0x3f3f46ff)
}

/// `--border` / `--input`.
pub fn border() -> Rgba {
    rgba(0x27272aff)
}

/// Separadores internos, un paso por debajo del borde.
pub fn border_subtle() -> Rgba {
    rgba(0x1f1f23ff)
}

/// `--foreground`.
pub fn fg() -> Rgba {
    rgb(0xfafafa)
}

/// `--muted-foreground`.
pub fn muted() -> Rgba {
    rgb(0xa1a1aa)
}

/// Texto terciario y placeholders.
pub fn faint() -> Rgba {
    rgb(0x71717a)
}

/// `--primary`.
pub fn primary() -> Rgba {
    rgb(0xfafafa)
}

/// `--primary-foreground`.
pub fn primary_fg() -> Rgba {
    rgb(0x18181b)
}

pub fn primary_hover() -> Rgba {
    rgb(0xe4e4e7)
}

pub fn primary_active() -> Rgba {
    rgb(0xd4d4d8)
}

/// Estado activo del micrófono.
pub fn success() -> Rgba {
    rgb(0x34d399)
}

/// Umbral y avisos.
pub fn warning() -> Rgba {
    rgb(0xfbbf24)
}

/// Errores de lectura, nunca para decorar.
pub fn danger() -> Rgba {
    rgb(0xf87171)
}

/// `--destructive`.
pub fn destructive() -> Rgba {
    rgb(0x7f1d1d)
}

pub fn destructive_hover() -> Rgba {
    rgb(0x991b1b)
}

pub fn destructive_active() -> Rgba {
    rgb(0x450a0a)
}

// ── Piezas ───────────────────────────────────────────────────────────────

/// Sección: título, descripción y la card que la acompaña.
pub fn section(title: impl Into<SharedString>, description: impl Into<SharedString>) -> Div {
    div().flex().flex_col().gap_3().child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .px(px(2.))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg())
                    .child(title.into()),
            )
            .child(hint(description)),
    )
}

/// Tarjeta base, sin padding: las filas ponen el suyo.
pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .rounded_lg()
        .bg(card_bg())
        .border_1()
        .border_color(border())
        .overflow_hidden()
}

/// Cuerpo de card con aire uniforme.
pub fn card_body() -> Div {
    div().flex().flex_col().gap_4().p(px(16.))
}

/// Fila de lista o ajuste.
pub fn row() -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .h(px(52.))
        .px(px(12.))
        .rounded_md()
}

pub fn divider() -> Div {
    div().h(px(1.)).w_full().bg(border_subtle())
}

/// Tablero de transparencia: filas y columnas alternas, sin imágenes.
pub fn checkerboard(columns: usize, rows: usize) -> Div {
    let mut board = div().flex().flex_col().w_full().h_full();
    for row in 0..rows {
        let mut line = div().flex().flex_row().flex_1();
        for column in 0..columns {
            let color = if (row + column) % 2 == 0 {
                checker_dark()
            } else {
                checker_light()
            };
            line = line.child(div().flex_1().h_full().bg(color));
        }
        board = board.child(line);
    }
    board
}

/// Texto principal de un control.
pub fn label(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(fg()).child(text.into())
}

/// Texto de apoyo.
pub fn hint(text: impl Into<SharedString>) -> Div {
    div().text_xs().text_color(faint()).child(text.into())
}

/// Micro etiqueta en mayúsculas.
pub fn section_label(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(faint())
        .child(text.into().to_uppercase())
}

/// Base compartida por las variantes de botón, sin estados.
fn button_base(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.))
        .px(px(12.))
        .rounded_md()
        .cursor_pointer()
        .border_1()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

/// Botón secundario: fondo oscuro y borde.
pub fn button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_base(id, text)
        .bg(card_bg())
        .border_color(border())
        .text_color(fg())
        .hover(|style| style.bg(hover_bg()).border_color(hover_bg()))
        .active(|style| style.bg(active_bg()).border_color(active_bg()))
}

/// Botón principal: claro sobre oscuro, como el `default` de shadcn.
pub fn primary_button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_base(id, text)
        .bg(primary())
        .border_color(primary())
        .text_color(primary_fg())
        .hover(|style| style.bg(primary_hover()).border_color(primary_hover()))
        .active(|style| style.bg(primary_active()).border_color(primary_active()))
}

/// Botón fantasma para acciones discretas.
pub fn ghost_button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.))
        .px(px(10.))
        .rounded_md()
        .cursor_pointer()
        .text_xs()
        .text_color(muted())
        .hover(|style| style.bg(hover_bg()).text_color(fg()))
        .active(|style| style.bg(active_bg()).text_color(fg()))
        .child(text.into())
}

/// Botón de icono cuadrado (cerrar, pasos −/+).
pub fn icon_button(id: impl Into<ElementId>, icon: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(32.))
        .h(px(32.))
        .rounded_md()
        .cursor_pointer()
        .text_lg()
        .text_color(muted())
        .hover(|style| style.bg(hover_bg()).text_color(fg()))
        .active(|style| style.bg(active_bg()).text_color(fg()))
        .child(icon.into())
}

/// Botón destructivo sólido.
pub fn destructive_button(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    button_base(id, text)
        .bg(destructive())
        .border_color(destructive())
        .text_color(fg())
        .hover(|style| {
            style
                .bg(destructive_hover())
                .border_color(destructive_hover())
        })
        .active(|style| {
            style
                .bg(destructive_active())
                .border_color(destructive_active())
        })
}

/// Botón inactivo mientras falta un requisito (por ejemplo, un PNG).
pub fn disabled_button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_base(id, text)
        .bg(muted_bg())
        .border_color(border())
        .text_color(faint())
        .cursor_not_allowed()
}

/// Switch de 36×20 con knob de 16.
pub fn switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .w(px(36.))
        .h(px(20.))
        .p(px(2.))
        .rounded_full()
        .cursor_pointer()
        .bg(if on { primary() } else { muted_bg() })
        .border_1()
        .border_color(if on { primary() } else { border() })
        .hover(|style| {
            if on {
                style.bg(primary_hover()).border_color(primary_hover())
            } else {
                style.bg(hover_bg()).border_color(active_bg())
            }
        })
        .active(|style| {
            if on {
                style.bg(primary_active()).border_color(primary_active())
            } else {
                style.bg(active_bg())
            }
        })
        .when(on, |element| element.child(div().flex_1()))
        .child(div().w(px(16.)).h(px(16.)).rounded_full().bg(if on {
            primary_fg()
        } else {
            muted()
        }))
}

/// Fila seleccionable de una lista (micrófonos).
pub fn list_row(id: impl Into<ElementId>, is_selected: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .h(px(40.))
        .px(px(10.))
        .rounded_md()
        .cursor_pointer()
        .bg(if is_selected {
            muted_bg()
        } else {
            rgba(0x00000000)
        })
        .when(!is_selected, |element| {
            element.hover(|style| style.bg(muted_bg()))
        })
        .active(|style| style.bg(active_bg()))
}

/// Radio de 16 px: borde y punto interior cuando está elegido.
pub fn radio(is_selected: bool) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(16.))
        .h(px(16.))
        .rounded_full()
        .border_1()
        .border_color(if is_selected { primary() } else { border() })
        .when(is_selected, |element| {
            element.child(div().w(px(8.)).h(px(8.)).rounded_full().bg(primary()))
        })
}

/// Chip de estado: color al 14 % de fondo y texto del mismo tono.
pub fn chip(text: impl Into<SharedString>, color: Rgba) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(22.))
        .px(px(8.))
        .rounded_full()
        .bg(color.opacity(0.14))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(text.into())
}

/// Valor numérico compacto.
pub fn value_badge(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.))
        .px(px(10.))
        .rounded_md()
        .bg(muted_bg())
        .border_1()
        .border_color(border())
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg())
        .child(text.into())
}

/// Contenedor del control segmentado.
pub fn segmented() -> Div {
    div()
        .flex()
        .flex_row()
        .gap(px(2.))
        .p(px(2.))
        .rounded_md()
        .bg(muted_bg())
        .border_1()
        .border_color(border())
}

/// Segmento de un control segmentado.
pub fn segment(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    is_selected: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .h(px(28.))
        .rounded_md()
        .cursor_pointer()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .bg(if is_selected {
            card_bg()
        } else {
            rgba(0x00000000)
        })
        .text_color(if is_selected { fg() } else { muted() })
        .border_1()
        .border_color(if is_selected {
            border()
        } else {
            rgba(0x00000000)
        })
        .when(!is_selected, |element| {
            element.hover(|style| style.bg(hover_bg()).text_color(fg()))
        })
        .active(|style| style.bg(active_bg()))
        .child(text.into())
}

/// Medidor de nivel con el umbral dibujado sobre la barra: la pista
/// recorta el relleno y la rayita va como hermana, a caballo de la
/// pista, para que nunca quede flotando ni recortada.
pub fn meter(fill: f32, threshold: f32, speaking: bool) -> Div {
    div()
        .relative()
        .w_full()
        .h(px(14.))
        .child(
            div()
                .absolute()
                .inset(px(0.))
                .my(px(3.))
                .rounded_full()
                .bg(muted_bg())
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(0.))
                        .bottom(px(0.))
                        .w(relative(fill.clamp(0., 1.)))
                        .rounded_full()
                        .bg(if speaking { success() } else { primary() }),
                ),
        )
        .child(
            div()
                .absolute()
                .top(px(0.))
                .bottom(px(0.))
                .w(px(3.))
                .ml(px(-1.5))
                .left(relative(threshold.clamp(0., 1.)))
                .rounded_full()
                .bg(warning()),
        )
}

/// Punto de estado.
pub fn status_dot(color: Rgba) -> Div {
    div().w(px(6.)).h(px(6.)).rounded_full().bg(color)
}

/// Fondo de chroma verde, pensado para `Chroma Key` en OBS.
pub fn chroma_green() -> Rgba {
    rgba(0x00b140ff)
}

/// Fondo de chroma azul, alternativa para ropa o pelo verde.
pub fn chroma_blue() -> Rgba {
    rgba(0x0044ffff)
}

/// Fondo de chroma magenta, alternativa para escenas azules.
pub fn chroma_magenta() -> Rgba {
    rgba(0xff2fd6ff)
}

/// Escenario oscuro neutro para previsualizar sin chroma.
pub fn stage_dark() -> Rgba {
    rgba(0x131316ff)
}

/// Panel flotante sobre el escenario: tarjeta casi opaca para que la
/// interfaz se lea sobre cualquier fondo, incluso transparente.
pub fn panel_float() -> Rgba {
    rgba(0x0c0c0ef2)
}

/// Línea de la rejilla del escenario, blanca al 14 %.
pub fn grid_line() -> Rgba {
    rgba(0xffffff24)
}

/// Botón de la barra lateral izquierda (icono + etiqueta).
///
/// `glyph` es una letra o símbolo ASCII para no depender de fuentes
/// de iconos; `active` lo resalta como en Veadotube Mini.
pub fn rail_button(
    id: impl Into<ElementId>,
    glyph: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(2.))
        .w(px(56.))
        .py(px(7.))
        .rounded_md()
        .cursor_pointer()
        .bg(if active { hover_bg() } else { rgba(0x00000000) })
        .border_1()
        .border_color(if active { border() } else { rgba(0x00000000) })
        .hover(|style| style.bg(hover_bg()))
        .active(|style| style.bg(active_bg()))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(if active { fg() } else { muted() })
                .child(glyph.into()),
        )
        .child(
            div()
                .text_xs()
                .text_color(if active { fg() } else { faint() })
                .child(label.into()),
        )
}

/// Medidor vertical de nivel con la marca del umbral.
///
/// `fill` y `threshold` van en 0..=1; `speaking` cambia el color del relleno.
pub fn vertical_meter(fill: f32, threshold: f32, speaking: bool) -> Div {
    let fill = fill.clamp(0., 1.);
    div()
        .relative()
        .w(px(10.))
        .h_full()
        .rounded_full()
        .bg(rgba(0x00000066))
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .bottom(px(0.))
                .h(relative(fill))
                .bg(if speaking { success() } else { chroma_green() }),
        )
        .child(
            div()
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .bottom(relative(threshold.clamp(0., 1.)))
                .h(px(2.))
                .bg(warning()),
        )
}

/// Rejilla del escenario: líneas verticales y horizontales.
///
/// `columns` y `rows` son el número de celdas; las líneas se dibujan
/// encima del fondo sin capturar el ratón del avatar.
pub fn stage_grid(columns: usize, rows: usize) -> Div {
    let mut grid = div().absolute().top(px(0.)).left(px(0.)).w_full().h_full();
    for index in 1..columns {
        grid = grid.child(
            div()
                .absolute()
                .top(px(0.))
                .bottom(px(0.))
                .left(relative(index as f32 / columns as f32))
                .w(px(1.))
                .bg(grid_line()),
        );
    }
    for index in 1..rows {
        grid = grid.child(
            div()
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .top(relative(index as f32 / rows as f32))
                .h(px(1.))
                .bg(grid_line()),
        );
    }
    grid
}

/// Bloque de aviso descartable.
#[allow(dead_code)]
pub fn notice(message: impl Into<SharedString>, color: Rgba) -> Div {
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap_3()
        .p(px(12.))
        .bg(color.opacity(0.08))
        .border_t_1()
        .border_color(color.opacity(0.22))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(color)
                .child(message.into()),
        )
}
