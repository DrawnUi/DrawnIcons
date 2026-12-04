//! DrawnIcons: 1000 different icons drawn live with DrawnUI for Rust, or the user's own (File >
//! Open icons: SVGs, ZIPs of SVGs, icon fonts). Size, color, search, a pixel preview at 16, 24 and
//! 32 px, .ico and PNG export. One source for the desktop window and
//! the browser (icons.drawnui.net).
//!
//! The timing line at the top is measured, not estimated: from the page's start (the process's on
//! the desktop) to the first frame in which every icon in view is drawn, and the time it took to
//! parse all 1000 SVGs.

use std::cell::Cell;
use std::rc::Rc;

use drawnui::prelude::*;

mod app_menu;
mod clock;
mod icons;
mod pick;
mod save;
mod zip;

use icons::{Glyph, IconSet, PixelPreview};

/// A color from `0xRRGGBB`.
pub const fn hex(rgb: u32) -> Color {
    Color::new(0xFF00_0000 | rgb)
}

const PAGE: Color = hex(0x212529);
const CARD: Color = hex(0x2B3035);
const EDGE: Color = hex(0x373B3E);
const FIELD: Color = hex(0x1B1F24);
const ACCENT: Color = hex(0x0D6EFD);
const LINK: Color = hex(0x6EA8FE);
const MUTED: Color = hex(0xADB5BD);
const FAINT: Color = hex(0x6C757D);
const HOVER: Color = hex(0x343A40);

/// The light pixel-preview background.
const LIGHT_BACKGROUND: u32 = 0xF8F9FA;

/// The icon's color on a light background: as chosen, or dark ink when the chosen color is too
/// light to be seen there (white icons on the dark page).
fn ink_on_light(color: Color) -> Color {
    let luma = 0.299 * color.r() as f32 + 0.587 * color.g() as f32 + 0.114 * color.b() as f32;
    if luma > 190.0 { hex(0x212529) } else { color }
}

/// The icon file: 1000 distinct Lucide icons, `name<TAB>svg` per line (dev/make_pack.py).
const PACK: &str = "assets/icons/lucide.txt";
/// The side panel shows from this window width (points); narrower windows open it as a popup.
const WIDE: f32 = 820.0;
/// Padding around an icon in its tile.
const TILE_PAD: f32 = 14.0;
/// Shows the timing line under the title (see `timing_text`). The icons are timed either way; a
/// failed icon file is reported even when this is off.
const SHOW_TIMING: bool = false;

/// Colors to pick, then a hue slider for any other (live).
const SWATCHES: [(u32, &str); 8] = [
    (0xF8F9FA, "White"),
    (0x6EA8FE, "Blue"),
    (0x20C997, "Teal"),
    (0x75B798, "Green"),
    (0xFFC107, "Yellow"),
    (0xFD7E14, "Orange"),
    (0xD63384, "Pink"),
    (0xA98EFF, "Violet"),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Export {
    Ico,
    Png,
}

/// What the timing line reports, milliseconds.
#[derive(Default)]
struct Timing {
    /// Parsing all icons took this long.
    parse_ms: f64,
    /// The first frame with every icon in view drawn.
    drawn_at: Option<f64>,
    /// When the icons' file was in hand (downloaded or picked), before parsing.
    opened_at: f64,
    failed: bool,
}

pub struct App {
    shell: Handle<SkiaShell>,
    app_menu: app_menu::State,
    set: Rc<IconSet>,
    /// The icons the search lets through (icon numbers), in order.
    filtered: Vec<usize>,
    query: String,
    /// Icon size in points (pixels at scale 1): 16 to 256.
    size: f32,
    color: Color,
    selected: Option<usize>,
    /// The tile under the mouse (icon number).
    hovered: Option<usize>,
    grid: Handle<SkiaLayout>,
    scroll: Handle<SkiaScroll>,
    panel: Handle<SkiaLayout>,
    /// The canvas width (points): the layout follows it (side panel, phone layout).
    width: f32,
    wide: bool,
    timing: Timing,
    /// Armed when the icons are in: the next frame drawn stamps the time.
    probe: Rc<Cell<bool>>,
    /// The built-in Lucide icons are shown (not the user's).
    builtin: bool,
}

impl App {
    /// A phone-width canvas: the tools take the whole width, one per line.
    fn compact(&self) -> bool {
        self.width < app_menu::NARROW
    }
}

impl Default for App {
    fn default() -> Self {
        Self {
            shell: Handle::default(),
            app_menu: app_menu::State::default(),
            set: Rc::new(IconSet::default()),
            filtered: Vec::new(),
            query: String::new(),
            size: 40.0,
            color: hex(SWATCHES[0].0),
            selected: None,
            hovered: None,
            grid: Handle::default(),
            scroll: Handle::default(),
            panel: Handle::default(),
            width: 1280.0,
            wide: true,
            timing: Timing::default(),
            probe: Rc::new(Cell::new(false)),
            builtin: true,
        }
    }
}

impl App {
    fn name(&self, icon: usize) -> &str {
        self.set.names.get(icon).map_or("", String::as_str)
    }

    fn search(&mut self) {
        let query = self.query.trim().to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        self.filtered = (0..self.set.len()).filter(|&i| words.iter().all(|w| self.set.names[i].contains(w))).collect();
    }
}

/// The timing line: the icons' own time on this machine. The clock starts at the start of the
/// frame that takes the icon file (already downloaded or picked) and stops when that same frame has
/// drawn every icon in view: parsing, layout and drawing, on the CPU. Not counted: the download of
/// the page and of the icon file, the wasm start, and the GPU finishing the frame.
fn timing_text(app: &App) -> String {
    let t = &app.timing;
    if t.failed {
        return "The icon file did not load".to_owned();
    }
    let count = app.set.len();
    let kind = if app.set.kind.is_empty() { String::new() } else { format!("{} ", app.set.kind) };
    match t.drawn_at {
        None if count == 0 => "Loading 1000 different icons…".to_owned(),
        None => format!("{count} icons parsed in {:.0} ms", t.parse_ms),
        Some(at) if app.compact() => format!("{count} icons on screen in {:.0} ms · parsed in {:.0} ms", at - t.opened_at, t.parse_ms),
        Some(at) => format!(
            "{count} different {kind}icons on screen in {:.0} ms · parsed in {:.0} ms ({:.2} ms each), then laid out and drawn · this machine, measured live",
            at - t.opened_at,
            t.parse_ms,
            t.parse_ms / count.max(1) as f64
        ),
    }
}

/// Stamps the first frame drawn after it is armed: it paints after the grid (last in the tree), so
/// every icon in view is drawn in that frame. The stamp goes to the app through `on_props_changed`.
struct FrameProbe {
    armed: Rc<Cell<bool>>,
    stamp: Rc<Cell<Option<f64>>>,
    waker: Option<Waker>,
    id: Option<ControlId>,
}

impl Control for FrameProbe {
    /// One point: a control with no size is never painted.
    fn measure(&mut self, _cx: &mut LayoutCx, _width: f32, _height: f32) -> Size {
        Size::new(1.0, 1.0)
    }

    fn paint(&self, _cx: &mut PaintCx) {
        if self.armed.replace(false) {
            self.stamp.set(Some(clock::since_start_ms()));
            if let (Some(waker), Some(id)) = (&self.waker, self.id) {
                waker.invalidate(id, Dirty::APPLY);
            }
        }
    }

    /// The first call (the tree is mounted) asks for the icon file; later ones also take the files
    /// File > Open icons picked.
    fn on_props_changed(&mut self, cx: &mut Cx) {
        if self.waker.is_none() {
            self.waker = Some(cx.waker());
            if let Some(id) = self.id {
                pick::set_wake(cx.waker(), id);
            }
            cx.fetch_bytes(PACK, |cx: &mut Cx, bytes: Vec<u8>| cx.postpone_before_draw(move |app: &mut App, cx| icons_arrived(app, cx, &bytes)));
        }
        if let Some(files) = pick::take() {
            cx.postpone_before_draw(move |app: &mut App, cx| icons_opened(app, cx, files));
        }
        if let Some(at) = self.stamp.take() {
            cx.postpone_before_draw(move |app: &mut App, _cx| app.timing.drawn_at = Some(at));
        }
    }
}

fn build(app: &mut App) -> Build<SkiaLayout> {
    let shell = SkiaShell::new()
        .assign(&mut app.shell)
        .nav_bar_height(0)
        .on_changed(|me, app: &mut App, _cx| app_menu::shell_changed(app, me.control_mut().popups_count()))
        .root(page(app))
        .margin((0, app_menu::HEIGHT as i32, 0, 0));
    let bar = app_menu::bar(app);
    let drawer = app_menu::drawer_layer(app);
    let mut probe = Build::new(FrameProbe { armed: app.probe.clone(), stamp: Rc::new(Cell::new(None)), waker: None, id: None })
        .input_transparent(true)
        .accessibility_role(Aria::PRESENTATION);
    let id = probe.id();
    probe.control_mut().id = Some(id);
    SkiaLayer::new()
        .fill()
        .background_color(PAGE)
        // A press off the bar takes the keyboard off it (Alt alone, then a click on the page).
        .consume_gestures(|me, app: &mut App, cx, g| {
            let scale = me.base().scale;
            app_menu::note_press(app, cx, g, scale)
        })
        .children((shell, bar, drawer, probe))
}

/// The page: header and tools on top, the icon grid, the selected icon's panel at the right (wide)
/// or its card under the grid (narrow: everything on one screen, only the grid scrolls).
fn page(app: &mut App) -> Build<SkiaLayout> {
    SkiaGrid::new()
        .fill()
        .column_definitions("*,Auto")
        .row_definitions("Auto,*,Auto")
        .column_spacing(0)
        .row_spacing(0)
        .children((header().column_span(2), grid(app).row(1), side_panel(app).row(1).column(1), phone_card().row(2).column_span(2)))
}

fn header() -> Build<SkiaLayout> {
    SkiaStack::new()
        .spacing(10)
        .padding((20, 16, 20, 12))
        .observe(|me, app: &App| {
            let compact = app.compact();
            me.set_spacing(if compact { 6.0 } else { 10.0 });
            me.set_padding(if compact { Thickness::new(14.0, 8.0, 14.0, 10.0) } else { Thickness::new(20.0, 16.0, 20.0, 12.0) });
        })
        .fill_x()
        .background_color(PAGE)
        .children((
            SkiaLabel::new("1000 different icons, drawn live")
                .observe(|me, app: &App| {
                    let count = if app.set.len() == 0 { 1000 } else { app.set.len() };
                    me.set_text(format!("{count} different icons, drawn live"));
                })
                .font_size(22)
                .font_family("FontTextBold")
                .text_color(Color::WHITE)
                .accessibility_role(Aria::HEADING)
                .observe(|me, app: &App| me.set_font_size(if app.compact() { 17.0 } else { 22.0 })),
            SkiaLabel::new("DrawnUI for Rust, same API as DrawnUI for .NET")
                .font_size(13)
                .text_color(MUTED)
                .margin((0, -6, 0, 0))
                .observe(|me, app: &App| me.set_font_size(if app.compact() { 12.0 } else { 13.0 })),
            SkiaLabel::new("")
                .font_size(13)
                .text_color(LINK)
                .accessibility_live(Aria::LIVE_POLITE)
                .observe(|me, app: &App| {
                    me.set_is_visible(SHOW_TIMING || app.timing.failed);
                    me.set_font_size(if app.compact() { 12.0 } else { 13.0 });
                    me.set_text(timing_text(app));
                }),
            tools(),
        ))
}

/// Search, size, color: in the order a visitor uses them.
fn tools() -> Build<SkiaLayout> {
    // Phone width: each tool fills the line, the sliders take the room their labels leave.
    SkiaWrap::new().spacing(18).fill_x().observe(|me, app: &App| me.set_spacing(if app.compact() { 12.0 } else { 18.0 })).children((
        SkiaEditor::new()
            .placeholder_text("Search icons by name")
            .width_request(240)
            .observe(|me, app: &App| me.set_width_request(if app.compact() { app.width - 28.0 } else { 240.0 }))
            .font_size(14)
            .text_color(Color::WHITE)
            .background_color(FIELD)
            .vertical_options(LayoutOptions::Center)
            .accessibility_label("Search icons")
            .tooltip("Filter by name, e.g. arrow or cloud")
            .on_text_changed(|_me, app: &mut App, cx, text| {
                app.query = text.to_owned();
                app.search();
                cx.items_reset(app.grid);
                cx.set_viewport_offset_y(app.scroll, 0.0);
            }),
        SkiaRow::new().spacing(10).vertical_options(LayoutOptions::Center).children((
            SkiaLabel::new("")
                .font_size(13)
                .text_color(MUTED)
                .width_request(78)
                .vertical_options(LayoutOptions::Center)
                .accessibility_role(Aria::PRESENTATION)
                .observe(|me, app: &App| me.set_text(format!("Size {} px", app.size as i32))),
            SkiaSlider::new()
                .min(16)
                .max(256)
                .step(1)
                .end(40)
                .width_request(220)
                .observe(|me, app: &App| me.set_width_request(if app.compact() { app.width - 28.0 - 88.0 } else { 220.0 }))
                .vertical_options(LayoutOptions::Center)
                .track_selected_color(ACCENT)
                .track_color(hex(0x495057))
                .thumb_color(Color::WHITE)
                .accessibility_label("Icon size")
                .on_end_changed(|_me, app: &mut App, cx, value| {
                    let size = value.round();
                    if size != app.size {
                        app.size = size;
                        // Every icon tile just got a new size. The list remembers the size and
                        // position of tiles you already scrolled past, so we ask it to measure
                        // everything again. Without this, scrolling back up shows tiles still at
                        // the old size. We measured it: a smooth slider drag stays at 60 fps.
                        cx.items_reset(app.grid);
                    }
                }),
        )),
        SkiaRow::new().spacing(8).vertical_options(LayoutOptions::Center).children((
            SkiaRow::new()
                .spacing(6)
                .vertical_options(LayoutOptions::Center)
                .accessibility_role(Aria::RADIO_GROUP)
                .accessibility_label("Icon color")
                .children(SWATCHES.iter().map(|&(rgb, name)| swatch(rgb, name)).collect::<Vec<_>>()),
            SkiaSlider::new()
                .min(0)
                .max(360)
                .step(1)
                .end(215)
                .width_request(150)
                .observe(|me, app: &App| me.set_width_request(if app.compact() { (app.width - 28.0 - 242.0).max(60.0) } else { 150.0 }))
                .vertical_options(LayoutOptions::Center)
                .track_selected_color(hex(0x495057))
                .track_color(hex(0x495057))
                .thumb_color(Color::WHITE)
                .accessibility_label("Hue")
                .tooltip("Any color: drag to recolor every icon live")
                .on_end_changed(|_me, app: &mut App, _cx, value| app.color = hue(value)),
        )),
    ))
}

/// A bright color of hue `degrees` (HSL, saturation 80 %, lightness 65 %).
fn hue(degrees: f32) -> Color {
    let (s, l) = (0.8f32, 0.65f32);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let h = (degrees.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let byte = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color::from_rgb(byte(r), byte(g), byte(b))
}

fn swatch(rgb: u32, name: &'static str) -> Build<SkiaShape> {
    let color = hex(rgb);
    SkiaShape::new()
        .shape_type(ShapeType::Circle)
        .width_request(24)
        .height_request(24)
        .background_color(color)
        .stroke_width(2)
        .vertical_options(LayoutOptions::Center)
        .accessibility_role(Aria::RADIO)
        .accessibility_can_interact(Some(true))
        .accessibility_label(name)
        .tooltip(name)
        .observe(move |me, app: &App| {
            let on = app.color == color;
            me.set_stroke_color(if on { Color::WHITE } else { EDGE });
            me.set_accessibility_is_pressed(Some(on));
        })
        .on_hovered(move |me, app: &mut App, _cx, on| {
            if app.color != color {
                me.set_stroke_color(if on { MUTED } else { EDGE });
            }
        })
        .on_tapped(move |_me, app: &mut App, _cx| app.color = color)
}

/// The scroll bar: shown while the content moves, fades 1 s after (auto-hide); draggable; the thumb
/// in the unchecked checkbox outline gray, so the accent stays for what is selected.
fn scroll_bar() -> Build<SkiaScrollBar> {
    SkiaScrollBar::new()
        .thumb_color(hex(0x8E959D))
        .track_color(Color::from_argb(0x14, 0xFF, 0xFF, 0xFF))
        .thickness(8)
        .edge_margin(3)
        .is_draggable(true)
}

/// The recycled grid: only the tiles in view have a control; each tile is one cached bitmap.
fn grid(app: &mut App) -> Build<SkiaScroll> {
    SkiaScroll::new()
        .fill()
        .assign(&mut app.scroll)
        .scroll_bar(scroll_bar())
        .header_sticky(false)
        .content(
            SkiaStack::new().spacing(0).fill_x().children((
                SkiaWrap::new()
                    .spacing(6)
                    .padding((14, 4, 14, 14))
                    .observe(|me, app: &App| {
                        // As many columns as fit, the leftover split between both sides.
                        let width = app.width - if app.wide { 340.0 } else { 0.0 };
                        let tile = app.size + TILE_PAD * 2.0;
                        let columns = ((width - 28.0 + 6.0) / (tile + 6.0)).floor().max(1.0);
                        let side = ((width - columns * tile - (columns - 1.0) * 6.0) / 2.0).max(14.0).floor();
                        if me.base().p.padding.left != side {
                            me.set_padding(Thickness::new(side, 4.0, side, 14.0));
                        }
                    })
                    .fill_x()
                    .recycling_template(RecyclingTemplate::Enabled)
                    .accessibility_role(Aria::GRID)
                    .accessibility_label("Icons")
                    .assign(&mut app.grid)
                    .items(|app: &App| app.filtered.len(), tile, bind_tile),
                footer(),
            )),
        )
}

fn footer() -> Build<SkiaLayout> {
    let link = |text: &'static str, url: &'static str| {
        SkiaLabel::new(text)
            .font_size(12)
            .text_color(LINK)
            .accessibility_role(Aria::LINK)
            .accessibility_can_interact(Some(true))
            .on_tapped(move |_me, _app: &mut App, cx| cx.open_url(url))
    };
    let text = |text: &'static str| SkiaLabel::new(text).font_size(12).text_color(FAINT);
    SkiaWrap::new()
        .spacing(4)
        .padding((16, 8, 16, 20))
        .horizontal_options(LayoutOptions::Center)
        .children((
            text("Icons:"),
            link("Lucide", "https://lucide.dev"),
            text("(ISC license) ·"),
            text("drawn by"),
            link("DrawnUI for Rust", "https://github.com/DrawnUi/DrawnUi.Rust"),
            text("· MIT"),
        ))
}

struct TileHandles {
    tile: Handle<SkiaShape>,
    glyph: Handle<Glyph>,
}

/// A tile, built once per recycled view; `bind_tile` gives it an icon.
fn tile() -> (Build<SkiaShape>, TileHandles) {
    let mut glyph = Handle::default();
    let mut tile = Handle::default();
    let cell = SkiaShape::new()
        .corner_radius(10)
        .stroke_width(1.5)
        .padding(TILE_PAD as i32)
        // One bitmap per tile: blitted while scrolling, recorded again when its icon, size or color
        // changes.
        .use_cache(CacheType::Image)
        .accessibility_role(Aria::BUTTON)
        .accessibility_can_interact(Some(true))
        .assign(&mut tile)
        .observe(|me, app: &App| {
            size_tile(me, app);
            let icon = me.base().context_index.and_then(|i| app.filtered.get(i).copied());
            paint_tile(me, app, icon);
        })
        .on_hovered(|me, app: &mut App, _cx, on| {
            let icon = me.base().context_index.and_then(|i| app.filtered.get(i).copied());
            if on {
                app.hovered = icon;
            } else if app.hovered == icon {
                app.hovered = None;
            }
        })
        .on_tapped(|me, app: &mut App, _cx| {
            let Some(icon) = me.base().context_index.and_then(|i| app.filtered.get(i).copied()) else { return };
            app.selected = Some(icon);
        })
        .children(
            Build::new(Glyph::default())
                .fill()
                .input_transparent(true)
                .accessibility_role(Aria::PRESENTATION)
                .assign(&mut glyph)
                .observe(|me, app: &App| {
                    let glyph = me.control_mut();
                    if glyph.color != app.color {
                        glyph.color = app.color;
                        me.mark(Dirty::DRAW);
                    }
                }),
        );
    (cell, TileHandles { tile, glyph })
}

/// The tile's look: selected (accent edge), under the mouse, plain.
fn size_tile(me: &mut Mut<'_, SkiaShape>, app: &App) {
    let side = app.size + TILE_PAD * 2.0;
    if me.base().p.width_request != side {
        me.set_width_request(side);
        me.set_height_request(side);
    }
}

fn paint_tile(me: &mut Mut<'_, SkiaShape>, app: &App, icon: Option<usize>) {
    let selected = icon.is_some() && app.selected == icon;
    let hovered = icon.is_some() && app.hovered == icon;
    me.set_background_color(match () {
        _ if selected => Color::from_argb(64, 13, 110, 253),
        _ if hovered => HOVER,
        _ => Color::TRANSPARENT,
    });
    me.set_stroke_color(if selected { ACCENT } else { Color::TRANSPARENT });
    me.set_accessibility_is_pressed(Some(selected));
}

fn bind_tile(h: &TileHandles, app: &App, index: usize, cx: &mut Cx) {
    let Some(&icon) = app.filtered.get(index) else { return };
    let name = app.name(icon).to_owned();
    if let Some(mut glyph) = cx.get_mut(h.glyph) {
        let g = glyph.control_mut();
        (g.set, g.index, g.color) = (Some(app.set.clone()), Some(icon), app.color);
        glyph.mark(Dirty::DRAW);
    }
    if let Some(mut tile) = cx.get_mut(h.tile) {
        // A recycled tile may have waited in the pool while the size changed: observers reach
        // only attached tiles.
        size_tile(&mut tile, app);
        tile.set_accessibility_label(name.clone());
        tile.set_tooltip(name);
        paint_tile(&mut tile, app, Some(icon));
    }
}

/// The side panel (wide windows): the selected icon's details.
fn side_panel(app: &mut App) -> Build<SkiaLayout> {
    SkiaLayer::new()
        .width_request(340)
        .vertical_options(LayoutOptions::Fill)
        .background_color(CARD)
        .assign(&mut app.panel)
        .observe(|me, app: &App| me.set_is_visible(app.wide))
        .children((
            SkiaShape::new().width_request(1).vertical_options(LayoutOptions::Fill).background_color(EDGE),
            SkiaScroll::new().fill().scroll_bar(scroll_bar()).content(details()),
        ))
}

/// The selected icon large, in the current color.
fn selected_glyph(side: i32) -> Build<Glyph> {
    Build::new(Glyph::default())
        .width_request(side)
        .height_request(side)
        .center()
        .accessibility_role(Aria::IMG)
        .observe(|me, app: &App| {
            let label = app.selected.map(|i| app.name(i).to_owned()).unwrap_or_default();
            let glyph = me.control_mut();
            (glyph.set, glyph.index, glyph.color) = (Some(app.set.clone()), app.selected, app.color);
            me.mark(Dirty::DRAW);
            me.set_accessibility_label(label);
        })
}

fn selected_name(font_size: i32) -> Build<SkiaLabel> {
    SkiaLabel::new("")
        .font_size(font_size)
        .font_family("FontTextBold")
        .text_color(Color::WHITE)
        .max_lines(1)
        .observe(|me, app: &App| me.set_text(app.selected.map_or("Pick an icon".to_owned(), |i| app.name(i).to_owned())))
}

/// The selected icon at `px` pixels on `background`, one square per pixel.
fn pixel_preview(px: i32, background: u32, side: i32) -> Build<PixelPreview> {
    let light = background == LIGHT_BACKGROUND;
    Build::new(PixelPreview::new(px, hex(background)))
        .width_request(side)
        .height_request(side)
        .accessibility_role(Aria::IMG)
        .accessibility_label(format!("{px} pixels on {}", if light { "light" } else { "dark" }))
        .observe(move |me, app: &App| {
            let color = if light { ink_on_light(app.color) } else { app.color };
            let preview = me.control_mut();
            preview.image = app.selected.and_then(|icon| app.set.raster(icon, px, color));
            me.mark(Dirty::DRAW);
        })
}

fn export_button(text: &'static str, kind: Export) -> Build<SkiaButton> {
    SkiaButton::new(text)
        .font_size(13)
        .background_color(ACCENT)
        .on_hovered(|me, _app: &mut App, _cx, on| me.set_background_color(if on { hex(0x3D8BFD) } else { ACCENT }))
        .observe(|me, app: &App| me.set_responds_to_gestures(app.selected.is_some()))
        .on_tapped(move |_me, app: &mut App, cx| export(app, cx, kind))
}

/// The selected icon (wide windows, in the side panel): its name, large, pixel by pixel at 16, 24
/// and 32 px on light and dark, and its exports.
fn details() -> Build<SkiaLayout> {
    let caption = |text: &'static str| {
        SkiaLabel::new(text).font_size(12).font_family("FontTextBold").text_color(LINK).margin((0, 6, 0, 0)).accessibility_role(Aria::HEADING)
    };
    let previews = |background: u32| {
        SkiaStack::new().spacing(4).children((
            SkiaLabel::new(if background == LIGHT_BACKGROUND { "On light" } else { "On dark" }).font_size(12).text_color(MUTED).accessibility_role(Aria::PRESENTATION),
            SkiaRow::new().spacing(6).children(
                [16, 24, 32]
                    .into_iter()
                    .map(move |px| {
                        SkiaStack::new().spacing(4).children((
                            pixel_preview(px, background, 96),
                            SkiaLabel::new(format!("{px} px")).font_size(11).text_color(MUTED).horizontal_options(LayoutOptions::Center),
                        ))
                    })
                    .collect::<Vec<_>>(),
            ),
        ))
    };
    SkiaStack::new()
        .spacing(10)
        .padding((20, 18, 20, 24))
        .fill_x()
        .accessibility_label("Selected icon")
        .children((
            caption("SELECTED ICON"),
            selected_name(17),
            SkiaShape::new().corner_radius(12).background_color(FIELD).width_request(300).height_request(160).children(selected_glyph(112)),
            caption("PIXEL PREVIEW"),
            SkiaLabel::new("The icon at 16, 24 and 32 pixels, one square per pixel. A light color shows in dark ink on light.").font_size(12).text_color(MUTED),
            previews(LIGHT_BACKGROUND),
            previews(0x111418),
            caption("EXPORT"),
            SkiaWrap::new().spacing(8).children((export_button("Export .ico", Export::Ico), export_button("Export PNG", Export::Png))),
            SkiaLabel::new("").font_size(12).text_color(MUTED).observe(|me, app: &App| {
                me.set_text(format!(".ico holds 16 to 256 px; PNG is {} px, the size above", app.size as i32));
            }),
        ))
}

/// The selected icon on narrow windows, pinned under the grid: large, its pixel previews (16, 24,
/// 32 px on light, then on dark) and both exports, all in reach of the thumb.
fn phone_card() -> Build<SkiaLayout> {
    let previews = |background: u32| SkiaRow::new().spacing(4).children([16, 24, 32].into_iter().map(move |px| pixel_preview(px, background, 40)).collect::<Vec<_>>());
    SkiaStack::new()
        .spacing(0)
        .fill_x()
        .background_color(CARD)
        .accessibility_label("Selected icon")
        .observe(|me, app: &App| me.set_is_visible(!app.wide))
        .children((
            SkiaShape::new().height_request(1).fill_x().background_color(EDGE),
            SkiaRow::new().spacing(10).padding((14, 10, 14, 12)).horizontal_options(LayoutOptions::Center).children((
                SkiaShape::new().corner_radius(10).background_color(FIELD).width_request(96).height_request(96).vertical_options(LayoutOptions::Center).children(selected_glyph(68)),
                SkiaStack::new().spacing(4).vertical_options(LayoutOptions::Center).children((
                    selected_name(15).width_request(128),
                    previews(LIGHT_BACKGROUND),
                    previews(0x111418),
                )),
                SkiaStack::new()
                    .spacing(8)
                    .width_request(104)
                    .vertical_options(LayoutOptions::Center)
                    // No room for the wide panel's hint line here: the buttons say what each file holds.
                    .children((
                        export_button("Icon 16–256", Export::Ico).fill_x().padding((8, 10)),
                        export_button("PNG", Export::Png).fill_x().padding((8, 10)).observe(|me, app: &App| me.set_text(format!("PNG {} px", app.size as i32))),
                    )),
            )),
        ))
}

/// Exports the selected icon: .ico (16 to 256 px) or PNG at the chosen size, in its color.
pub fn export(app: &mut App, cx: &mut Cx, kind: Export) {
    let Some(icon) = app.selected else { return };
    let name = app.name(icon).to_owned();
    let px = app.size as i32;
    let (bytes, file, mime) = match kind {
        Export::Ico => (app.set.ico(icon, app.color), format!("{name}.ico"), "image/x-icon"),
        Export::Png => (app.set.png(icon, px, app.color), format!("{name}-{px}.png"), "image/png"),
    };
    let text = match bytes {
        None => "Export failed".to_owned(),
        Some(bytes) => match save::save(&file, mime, &bytes) {
            Ok(save::Saved::At(path)) => format!("Saved to {path}"),
            Ok(save::Saved::Downloaded) => format!("{file} downloaded"),
            // The share sheet is the feedback; a toast would sit over the export buttons.
            Ok(save::Saved::Shared) => return,
            Err(e) => format!("Not saved: {e}"),
        },
    };
    toast(app, cx, &text);
}

/// A toast; the text is shown as written (the toast reads markdown: paths keep their backslashes).
pub fn toast(app: &App, cx: &mut Cx, text: &str) {
    let text: String = text.chars().flat_map(|c| ("\\`*_[]#<>~|".contains(c).then_some('\\')).into_iter().chain([c])).collect();
    cx.show_toast(app.shell, &text, 3500.0);
}

/// File > Open icons: the picked files' icons replace the shown ones, timed from now.
fn icons_opened(app: &mut App, cx: &mut Cx, files: Vec<(String, Vec<u8>)>) {
    let opened_at = clock::since_start_ms();
    let label = match files.as_slice() {
        [(name, _)] => name.clone(),
        _ => format!("{} files", files.len()),
    };
    let (set, parse_ms) = IconSet::load(files);
    if set.len() == 0 {
        toast(app, cx, &format!("No icons found in {label}. Open SVG files, a ZIP of SVGs, or a TTF / OTF icon font."));
        return;
    }
    toast(app, cx, &format!("{} icons from {label}", set.len()));
    show(app, cx, set, parse_ms, opened_at, Some(0));
    app.builtin = false;
}

/// File > Lucide icons: the built-in icons again.
pub fn open_builtin(cx: &mut Cx) {
    cx.fetch_bytes(PACK, move |cx: &mut Cx, bytes: Vec<u8>| {
        cx.postpone_before_draw(move |app: &mut App, cx| {
            let opened_at = clock::since_start_ms();
            if let Ok(text) = std::str::from_utf8(&bytes) {
                let (set, parse_ms) = IconSet::parse(text);
                show(app, cx, set, parse_ms, opened_at, None);
                app.builtin = true;
            }
        })
    });
}

/// `set` in the grid, the panel on `selected` (or a recognizable built-in icon), timing from
/// `opened_at`, the probe armed for the next frame.
fn show(app: &mut App, cx: &mut Cx, set: IconSet, parse_ms: f64, opened_at: f64, selected: Option<usize>) {
    app.timing = Timing { parse_ms, drawn_at: None, opened_at, failed: false };
    app.set = Rc::new(set);
    app.search();
    // A recognizable icon in the panel from the start: the pixel preview and the exports show at once.
    app.selected = selected.or_else(|| ["rocket", "star", "feather"].iter().find_map(|n| app.set.names.iter().position(|m| m == n))).or(Some(0));
    app.hovered = None;
    cx.items_reset(app.grid);
    cx.set_viewport_offset_y(app.scroll, 0.0);
    app.probe.set(true);
}

/// The icon file arrived: every icon parsed once, the grid filled, the probe armed.
fn icons_arrived(app: &mut App, cx: &mut Cx, bytes: &[u8]) {
    let opened_at = clock::since_start_ms();
    let Ok(text) = std::str::from_utf8(bytes) else {
        app.timing.failed = true;
        return;
    };
    if text.is_empty() {
        app.timing.failed = true;
        return;
    }
    let (set, parse_ms) = IconSet::parse(text);
    show(app, cx, set, parse_ms, opened_at, None);
}

fn configure(ui: Ui<App>) -> Ui<App> {
    // The canvas owns every touch: on a phone a swipe drags the slider or scrolls the grid, it never
    // starts the browser's own swipe (Safari's back gesture, bounce, pull-down).
    ui.gestures(GesturesMode::Lock)
        .on_key_down(app_menu::key)
        .on_key_up(app_menu::key)
        .arrows_start_keyboard_navigation(true)
        .default_accessibility_role::<SkiaLabel>(Aria::TEXT)
        .default_accessibility_role::<SkiaButton>(Aria::BUTTON)
        .tooltip_style(TooltipStyle {
            background_color: hex(0x262B3B),
            border_color: hex(0x3B4256),
            text_color: Color::WHITE,
            ..TooltipStyle::default()
        })
        .on_window_focus(|app: &mut App, focused, cx| {
            if !focused {
                app_menu::window_unfocused(app, cx);
            }
        })
        .on_popup_window_closed(app_menu::popup_closed)
        .on_accessibility_focus_changed(app_menu::focus_moved)
        .on_canvas_resized(|app: &mut App, size, cx| {
            app_menu::resized(app, cx, size.width);
            app.width = size.width;
            app.wide = size.width >= WIDE;
        })
}

/// Runs the app: the desktop window or the browser canvas.
pub fn run() {
    drawnui::run_sized(app_menu::APP_NAME, 1180.0, 820.0, || {
        Box::new(
            configure(Ui::new(App::default(), build))
                .font("FontText", "assets/OpenSans-Regular.ttf")
                .font_weight("FontText", "assets/OpenSans-Semibold.ttf", 600)
                .font("FontTextBold", "assets/OpenSans-Semibold.ttf")
                .font_fallback("FontSymbols", "assets/NotoSansMathSymbols-Subset.ttf")
                .font_fallback("FontSymbols2", "assets/NotoSansSymbols2-Subset.ttf")
                .background(PAGE),
        )
    });
}

/// Android: GameActivity hands the activity to drawnui, then the same app as the desktop runs.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: drawnui::AndroidApp) {
    drawnui::set_android_app(app);
    run();
}
