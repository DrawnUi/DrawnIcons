//! The icons: the 1000 built-in Lucide SVGs or the user's own (SVGs, ZIPs, icon fonts), each parsed
//! once into a picture that every tile showing it paints; the tile control (`Glyph`), the pixel preview, PNG and ICO export.

use std::rc::Rc;

use drawnui::prelude::*;
use drawnui::skia::{
    self, BlendMode, Canvas, EncodedImageFormat, FilterMode, Font, ISize, Image, ImageInfo, Matrix, MipmapMode, Paint, PaintStyle, Path, Rect, SamplingOptions, color_filters,
    canvas::SaveLayerRec, surfaces, svg::Dom,
};

/// The icons' own size: Lucide draws on a 24 x 24 grid.
pub const GRID: f32 = 24.0;

/// An icon's picture: an SVG, or an icon font's glyph as a path fitted to the GRID box.
enum Shape {
    Svg(Dom),
    Path(Path),
}

/// Every icon: its name and its parsed picture (index = icon number), and what they are ("SVG",
/// "font", or empty when mixed).
#[derive(Default)]
pub struct IconSet {
    pub names: Vec<String>,
    shapes: Vec<Shape>,
    pub kind: &'static str,
}

impl IconSet {
    /// `text`: one icon per line, `name<TAB>svg`. Returns the set and the time the parse took (ms).
    pub fn parse(text: &str) -> (IconSet, f64) {
        let start = crate::clock::since_start_ms();
        let mut set = IconSet::default();
        let fonts = skia::FontMgr::new();
        for line in text.lines() {
            let Some((name, svg)) = line.split_once('\t') else { continue };
            set.add_svg(name, svg, &fonts);
        }
        set.kind = "SVG";
        (set, crate::clock::since_start_ms() - start)
    }

    /// The user's files: SVGs, ZIPs of SVGs (fonts in them too), TTF / OTF icon fonts. Returns the
    /// set and the time the parse took (ms).
    pub fn load(files: Vec<(String, Vec<u8>)>) -> (IconSet, f64) {
        let start = crate::clock::since_start_ms();
        let mut set = IconSet::default();
        let fonts = skia::FontMgr::new();
        let (mut svgs, mut glyphs) = (false, false);
        let mut files = files;
        while let Some((name, bytes)) = files.pop() {
            let file = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_owned();
            let (stem, extension) = file.rsplit_once('.').map_or((file.as_str(), String::new()), |(s, x)| (s, x.to_lowercase()));
            match extension.as_str() {
                // Archives: their files join the queue (a folder of SVGs, a font, another ZIP).
                "zip" => files.extend(crate::zip::files(&bytes).unwrap_or_default().into_iter().filter(|(n, _)| !n.starts_with("__MACOSX"))),
                "svg" => {
                    if let Ok(svg) = std::str::from_utf8(&bytes) {
                        svgs |= set.add_svg(stem, svg, &fonts);
                    }
                }
                "ttf" | "otf" => glyphs |= set.add_font(&bytes, &fonts),
                _ => {}
            }
        }
        // Files in the order a file browser lists them.
        let mut order: Vec<usize> = (0..set.names.len()).collect();
        order.sort_by(|&a, &b| set.names[a].to_lowercase().cmp(&set.names[b].to_lowercase()));
        let mut shapes: Vec<Option<Shape>> = std::mem::take(&mut set.shapes).into_iter().map(Some).collect();
        set.shapes = order.iter().map(|&i| shapes[i].take().expect("each once")).collect();
        set.names = order.iter().map(|&i| set.names[i].clone()).collect();
        set.kind = match (svgs, glyphs) {
            (true, false) => "SVG",
            (false, true) => "font",
            _ => "",
        };
        (set, crate::clock::since_start_ms() - start)
    }

    fn add_svg(&mut self, name: &str, svg: &str, fonts: &skia::FontMgr) -> bool {
        let Ok(mut dom) = Dom::from_str(svg, fonts.clone()) else { return false };
        // Rendered into a GRID x GRID box: tiles scale the canvas to their size.
        dom.set_container_size((GRID, GRID));
        self.names.push(name.to_owned());
        self.shapes.push(Shape::Svg(dom));
        true
    }

    /// Every glyph of an icon font: the private-use ones when it has any (icon fonts put their icons
    /// there, and keep letters only for ligatures), else every mapped character. Named by the font's
    /// glyph names, else by code point.
    fn add_font(&mut self, bytes: &[u8], fonts: &skia::FontMgr) -> bool {
        let Ok(face) = ttf_parser::Face::parse(bytes, 0) else { return false };
        let Some(typeface) = fonts.new_from_data(skia::Data::new_copy(bytes), None) else { return false };
        let font = Font::from_typeface(typeface, GRID);
        let mut mapped: Vec<(u32, u16)> = Vec::new();
        for table in face.tables().cmap.iter().flat_map(|cmap| cmap.subtables) {
            if table.is_unicode() {
                table.codepoints(|c| {
                    if let Some(glyph) = table.glyph_index(c) {
                        mapped.push((c, glyph.0));
                    }
                });
            }
        }
        let private = |c: u32| (0xE000..=0xF8FF).contains(&c) || c >= 0xF0000;
        if mapped.iter().any(|&(c, _)| private(c)) {
            mapped.retain(|&(c, _)| private(c));
        }
        mapped.sort_unstable();
        let mut seen = std::collections::HashSet::new();
        let before = self.names.len();
        for (c, glyph) in mapped {
            if glyph == 0 || char::from_u32(c).is_some_and(char::is_whitespace) || !seen.insert(glyph) {
                continue;
            }
            let Some(path) = font.get_path(glyph) else { continue };
            let bounds = *path.bounds();
            if bounds.is_empty() {
                continue;
            }
            // The font's own size (one em = GRID), centered; a glyph larger than the box shrinks.
            let k = (GRID / bounds.width().max(bounds.height())).min(1.0);
            let mut fit = Matrix::translate((GRID / 2.0, GRID / 2.0));
            fit.pre_scale((k, k), None);
            fit.pre_translate((-bounds.center_x(), -bounds.center_y()));
            let name = face.glyph_name(ttf_parser::GlyphId(glyph)).map_or_else(|| format!("U+{c:04X}"), str::to_owned);
            self.names.push(name);
            self.shapes.push(Shape::Path(path.with_transform(&fit)));
        }
        self.names.len() > before
    }

    pub fn len(&self) -> usize {
        self.shapes.len()
    }

    /// Draws icon `index` into `rect` (pixels), centered and square, in `color`.
    pub fn draw(&self, canvas: &Canvas, index: usize, rect: Rect, color: Color) {
        let Some(shape) = self.shapes.get(index) else { return };
        let side = rect.width().min(rect.height());
        let k = side / GRID;
        let bounds = Rect::from_xywh(rect.left + (rect.width() - side) / 2.0, rect.top + (rect.height() - side) / 2.0, side, side);
        match shape {
            Shape::Svg(dom) => {
                // The icon's strokes all take `color`: a layer recolored with SrcIn (Lucide draws in
                // currentColor, one color per icon). Tiles are cached, so the layer is paid when a
                // tile is recorded, not on every frame.
                let mut paint = Paint::default();
                paint.set_color_filter(color_filters::blend(color, BlendMode::SrcIn));
                canvas.save_layer(&SaveLayerRec::default().bounds(&bounds).paint(&paint));
                canvas.translate((bounds.left, bounds.top));
                canvas.scale((k, k));
                dom.render(canvas);
            }
            Shape::Path(path) => {
                let mut paint = Paint::default();
                paint.set_anti_alias(true);
                paint.set_color(color);
                canvas.save();
                canvas.translate((bounds.left, bounds.top));
                canvas.scale((k, k));
                canvas.draw_path(path, &paint);
            }
        }
        canvas.restore();
    }

    /// Icon `index` at `px` x `px` pixels in `color`, on a transparent background.
    pub fn raster(&self, index: usize, px: i32, color: Color) -> Option<Image> {
        let mut surface = surfaces::raster(&ImageInfo::new_n32_premul(ISize::new(px, px), None), None, None)?;
        surface.canvas().clear(Color::TRANSPARENT);
        self.draw(surface.canvas(), index, Rect::from_wh(px as f32, px as f32), color);
        Some(surface.image_snapshot())
    }

    /// PNG bytes of icon `index` at `px` pixels.
    pub fn png(&self, index: usize, px: i32, color: Color) -> Option<Vec<u8>> {
        let image = self.raster(index, px, color)?;
        #[allow(deprecated)]
        let data = image.encode(None, EncodedImageFormat::PNG, 100)?;
        Some(data.as_bytes().to_vec())
    }

    /// A Windows .ico holding icon `index` at every size Windows asks for, PNG inside (Vista+).
    pub fn ico(&self, index: usize, color: Color) -> Option<Vec<u8>> {
        const SIZES: [i32; 7] = [16, 24, 32, 48, 64, 128, 256];
        let pngs: Vec<(i32, Vec<u8>)> = SIZES.iter().map(|&px| self.png(index, px, color).map(|png| (px, png))).collect::<Option<_>>()?;
        let header = 6 + 16 * pngs.len();
        let mut out = Vec::with_capacity(header + pngs.iter().map(|(_, p)| p.len()).sum::<usize>());
        out.extend_from_slice(&[0, 0, 1, 0]);
        out.extend_from_slice(&(pngs.len() as u16).to_le_bytes());
        let mut offset = header as u32;
        for (px, png) in &pngs {
            let side = if *px >= 256 { 0 } else { *px as u8 };
            out.extend_from_slice(&[side, side, 0, 0]);
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&32u16.to_le_bytes());
            out.extend_from_slice(&(png.len() as u32).to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
            offset += png.len() as u32;
        }
        for (_, png) in pngs {
            out.extend_from_slice(&png);
        }
        Some(out)
    }
}

/// One icon, drawn from the shared set at the control's size in its color (a tile, the large
/// preview). Set `set`, `index` and `color`, then `mark(Dirty::DRAW)`.
#[derive(Default)]
pub struct Glyph {
    pub set: Option<Rc<IconSet>>,
    pub index: Option<usize>,
    pub color: Color,
}

impl Control for Glyph {
    fn paint(&self, cx: &mut PaintCx) {
        let (Some(set), Some(index)) = (&self.set, self.index) else { return };
        set.draw(cx.canvas, index, cx.rect, self.color);
    }
}

/// An icon rasterized at `px` pixels, then shown enlarged pixel by pixel with a pixel grid on a
/// light or dark background: how it really looks at that size (the icon editor's view).
pub struct PixelPreview {
    pub px: i32,
    pub background: Color,
    pub image: Option<Image>,
}

impl PixelPreview {
    pub fn new(px: i32, background: Color) -> Self {
        Self { px, background, image: None }
    }
}

impl Control for PixelPreview {
    fn paint(&self, cx: &mut PaintCx) {
        let r = cx.rect;
        let mut fill = Paint::default();
        fill.set_color(self.background);
        cx.canvas.draw_rect(r, &fill);
        let Some(image) = &self.image else { return };
        // Whole screen pixels per icon pixel, centered.
        let cell = (r.width().min(r.height()) / self.px as f32).floor().max(1.0);
        let side = cell * self.px as f32;
        let (x0, y0) = ((r.left + (r.width() - side) / 2.0).round(), (r.top + (r.height() - side) / 2.0).round());
        let dest = Rect::from_xywh(x0, y0, side, side);
        cx.canvas.draw_image_rect_with_sampling_options(image, None, dest, SamplingOptions::new(FilterMode::Nearest, MipmapMode::None), &Paint::default());
        // The pixel grid, faint, in the background's opposite tone.
        if cell >= 3.0 {
            let dark = self.background.r() < 128;
            let mut line = Paint::default();
            line.set_style(PaintStyle::Stroke);
            line.set_stroke_width(1.0);
            line.set_color(if dark { Color::from_argb(40, 255, 255, 255) } else { Color::from_argb(36, 0, 0, 0) });
            for i in 0..=self.px {
                let at = (i as f32 * cell).round() + 0.5;
                cx.canvas.draw_line((x0 + at, y0), (x0 + at, y0 + side), &line);
                cx.canvas.draw_line((x0, y0 + at), (x0 + side, y0 + at), &line);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::IconSet;

    #[test]
    fn loads_svgs_zips_and_icon_fonts() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M4 4h16v16H4z" stroke="currentColor"/></svg>"#.to_vec();
        let (set, _) = IconSet::load(vec![("b.svg".into(), svg.clone()), ("A.svg".into(), svg), ("notes.txt".into(), b"x".to_vec())]);
        assert_eq!(set.names, ["A", "b"]);
        assert_eq!(set.kind, "SVG");
        // An icon font every Windows has: its icons sit in the private-use area.
        let font = std::path::Path::new(r"C:\Windows\Fonts\segmdl2.ttf");
        if let Ok(bytes) = std::fs::read(font) {
            let (set, _) = IconSet::load(vec![("segmdl2.ttf".into(), bytes)]);
            assert!(set.len() > 500, "{} glyphs", set.len());
            assert_eq!(set.kind, "font");
            assert!(set.raster(0, 32, drawnui::prelude::Color::WHITE).is_some());
        }
    }
}
