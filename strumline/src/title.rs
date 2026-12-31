//! The title of a song, on top of the finished picture while the song starts.
//! Only `set` knows the font and how letters become shapes. Everything else sees finished `Lines`.
use crate::bright::{VALUES, half, unlifted};
use crate::draw::{Page, SHORT, ease};
use crate::film::{Film, Shot};
use crate::video::Size;
use anyhow::{Result, ensure};
use harfrust::{ShapeOptions, ShaperData, ShaperInstance, UnicodeBuffer};
use skia_safe::{AlphaType, Color4f, ColorType, IRect, ImageInfo, Paint, PathBuilder, Rect, RoundOut, surfaces};
use skrifa::instance::Size as FontSize;
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::collections::BTreeSet;

/// Jost, for Latin letters. Its licence is beside it.
static FONT: &[u8] = include_bytes!("../fonts/Jost.ttf");
const WEIGHT: f32 = 400.0;
/// The size of the letters and the step from line to line, in units of the page, whose shorter side is 540.
const LETTERS: f32 = 20.0;
const STEP: f32 = 27.0;
/// How far from the edges the title stays, as a share of the shorter side across and of the height down.
const EDGE: f64 = 0.074;
/// Seconds without a title at the start of the first song, for fading in or out, and in between.
const WAIT: f64 = 1.0;
const FADE: f64 = 1.0;
const STILL: f64 = 5.0;
/// With less time than this a title would only flash, so it is not shown.
const LEAST: f64 = 1.0;

/// A title as finished shapes, in units of the page. Its top left corner is at 0, 0.
#[derive(Clone)]
pub struct Lines {
    shapes: Vec<Step>,
    width: f32,
    height: f32,
}

/// A step of an outline, from where the last one ended. Skia's own paths cannot be shared by threads.
#[derive(Clone, Copy)]
enum Step {
    Move(Spot),
    Line(Spot),
    Quad(Spot, Spot),
    Cubic(Spot, Spot, Spot),
    Close,
}

type Spot = (f32, f32);

/// Makes the shapes of a title, in lines of at most this width that break at spaces. Letters that the font does not have are
/// refused by name. To add other scripts, change only this function and the font.
pub fn set(text: &str, width: f32) -> Result<Lines> {
    let font = FontRef::new(FONT).expect("the font is built in");
    let weight = [("wght", WEIGHT)];
    let (data, instance) = (ShaperData::new(&font), ShaperInstance::from_variations(&font, weight));
    let shaper = data.shaper(&font).instance(Some(&instance)).build();
    // The shapes of the letters with their places, in the units of the font.
    let shape = |text: &str| {
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        shaper.shape(buffer, ShapeOptions::new())
    };
    let scale = LETTERS / shaper.units_per_em() as f32;
    // How wide a text is on the page.
    let long = |text: &str| shape(text).glyph_positions().iter().map(|p| p.x_advance as f32).sum::<f32>() * scale;

    let mut missing = Vec::new();
    let whole = shape(text);
    let starts: BTreeSet<usize> = whole.glyph_infos().iter().map(|info| info.cluster as usize).collect();
    for info in whole.glyph_infos().iter().filter(|info| info.glyph_id == 0) {
        // The letter with the marks on it. Only some of them may be missing.
        let from = info.cluster as usize;
        let until = starts.range(from + 1..).next().map_or(text.len(), |next| *next);
        let unknown = |letter: &char| font.charmap().map(*letter).is_none();
        for letter in text[from..until].chars().filter(unknown) {
            // Letters that cannot be seen are named by their number alone.
            let seen = if letter.is_control() || letter.is_whitespace() { String::new() } else { format!("{letter} ") };
            let named = format!("{seen}(U+{:04X})", letter as u32);
            if !missing.contains(&named) {
                missing.push(named);
            }
        }
    }
    ensure!(missing.is_empty(), "{}", missing.join(", "));

    // Spaces at the end are not seen, and must not make a line of their own.
    let text = text.trim_end_matches(' ');
    // A word that is wider than a line makes all the letters smaller.
    let widest = text.split(' ').map(long).fold(0.0, f32::max);
    let small = (width / widest).min(1.0);
    let mut lines = vec![String::new()];
    for (i, word) in text.split(' ').enumerate() {
        let line = lines.last_mut().expect("there is always a line");
        let longer = format!("{line} {word}");
        if i == 0 {
            line.push_str(word);
        } else if word.is_empty() || long(longer.trim_end_matches(' ')) * small <= width * 1.0001 {
            *line = longer;
        } else {
            line.truncate(line.trim_end_matches(' ').len());
            lines.push(word.into());
        }
    }

    let (outlines, axes) = (font.outline_glyphs(), font.axes().location(weight));
    let up = font.metrics(FontSize::new(LETTERS), &axes);
    let mut pen = Pen { shapes: Vec::new(), at: (0.0, 0.0), scale: small };
    let mut most = 0f32;
    for (i, line) in lines.iter().enumerate() {
        let (mut x, y) = (0.0, up.ascent + i as f32 * STEP);
        let shaped = shape(line);
        for (info, place) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
            pen.at = (x + place.x_offset as f32 * scale, y - place.y_offset as f32 * scale);
            if let Some(outline) = outlines.get(GlyphId::new(info.glyph_id)) {
                outline.draw(DrawSettings::unhinted(FontSize::new(LETTERS), &axes), &mut pen)?;
            }
            x += place.x_advance as f32 * scale;
        }
        most = most.max(x);
    }
    let height = up.ascent - up.descent + (lines.len() - 1) as f32 * STEP;
    Ok(Lines { shapes: pen.shapes, width: most * small, height: height * small })
}

/// Takes the outlines of the font, where up is more, to where they belong.
struct Pen {
    shapes: Vec<Step>,
    at: Spot,
    scale: f32,
}

impl Pen {
    fn to(&self, x: f32, y: f32) -> Spot {
        ((self.at.0 + x) * self.scale, (self.at.1 - y) * self.scale)
    }
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.shapes.push(Step::Move(self.to(x, y)));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.shapes.push(Step::Line(self.to(x, y)));
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.shapes.push(Step::Quad(self.to(cx, cy), self.to(x, y)));
    }

    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.shapes.push(Step::Cubic(self.to(ax, ay), self.to(bx, by), self.to(x, y)));
    }

    fn close(&mut self) {
        self.shapes.push(Step::Close);
    }
}

/// How wide the lines of a title may be on a video of this size.
pub fn room(size: Size) -> f32 {
    (Page::of(size).width - 2.0 * EDGE * SHORT) as f32
}

/// When a title is seen, in seconds of its song, from where the change into the song is over (0 without one) to where the change
/// out of it begins. `None` if there is too little time between them.
pub fn times(start: f64, end: f64) -> Option<(f64, f64)> {
    let from = if start > 0.0 { start } else { WAIT };
    (end - from >= LEAST).then(|| (from, end.min(from + FADE + STILL + FADE)))
}

pub struct Title {
    pub lines: Lines,
    pub colour: Color4f,
    /// In seconds of the video. It fades in from the first moment, and is gone at the last.
    pub from: f64,
    pub until: f64,
}

impl Title {
    fn strength(&self, t: f64) -> f64 {
        let fade = FADE.min((self.until - self.from) / 2.0);
        ease((t - self.from) / fade) * ease((self.until - t) / fade)
    }
}

/// A film with titles on top. Where none is seen, every picture is passed on as it is.
pub struct Titled<'a> {
    pub film: Box<dyn Film + 'a>,
    pub titles: Vec<Title>,
}

impl Titled<'_> {
    fn seen(&self, t: f64) -> impl Iterator<Item = &Title> {
        self.titles.iter().filter(move |title| t > title.from && t < title.until)
    }

    /// Calls `blend` with every pixel that a title covers, its colour, and how much of it is covered.
    fn each(&self, t: f64, size: Size, mut blend: impl FnMut(usize, Color4f, f32)) {
        for title in self.seen(t) {
            let strength = title.strength(t) as f32;
            let (place, mask) = mask(&title.lines, size);
            for (y, row) in (place.top..place.bottom).zip(mask.chunks_exact(place.width() as usize)) {
                for (x, share) in (place.left..place.right).zip(row).filter(|(_, share)| **share > 0) {
                    blend((y * size.width + x) as usize * 4, title.colour, *share as f32 / 255.0 * strength);
                }
            }
        }
    }
}

/// The part of the picture that a title is in, and how much of each pixel there it covers.
fn mask(lines: &Lines, size: Size) -> (IRect, Vec<u8>) {
    let page = Page::of(size);
    let (left, bottom) = ((EDGE * SHORT) as f32, (page.height * (1.0 - EDGE)) as f32);
    // Very many lines get smaller, so that they stay in the picture.
    let small = ((page.height * (1.0 - 2.0 * EDGE)) as f32 / lines.height).min(1.0);
    let top = bottom - lines.height * small;
    let scale = size.width.min(size.height) as f32 / SHORT as f32;
    let block = Rect::from_xywh(left * scale, top * scale, lines.width * small * scale, lines.height * small * scale);
    // Letters may reach a little out of their block.
    let around = LETTERS * scale;
    let around = block.with_outset((around, around)).round_out();
    let place = IRect::intersect(&around, &IRect::from_wh(size.width, size.height)).expect("the title is in the picture");
    let mut path = PathBuilder::new();
    for step in &lines.shapes {
        match *step {
            Step::Move(to) => path.move_to(to),
            Step::Line(to) => path.line_to(to),
            Step::Quad(by, to) => path.quad_to(by, to),
            Step::Cubic(a, b, to) => path.cubic_to(a, b, to),
            Step::Close => path.close(),
        };
    }
    let mut mask = vec![0; (place.width() * place.height()) as usize];
    let info = ImageInfo::new(place.size(), ColorType::Alpha8, AlphaType::Premul, None);
    let mut surface = surfaces::wrap_pixels(&info, &mut mask, place.width() as usize, None).expect("the buffer has the right size");
    let mut paint = Paint::new(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    paint.set_anti_alias(true);
    surface
        .canvas()
        .translate((block.left - place.left as f32, block.top - place.top as f32))
        .scale((scale * small, scale * small))
        .draw_path(&path.detach(), &paint);
    drop(surface);
    (place, mask)
}

impl Film for Titled<'_> {
    fn picture(&self, t: f64, size: Size) -> Result<Vec<u8>> {
        let mut picture = self.film.picture(t, size)?;
        self.each(t, size, |at, colour, share| {
            for (v, c) in picture[at..at + 3].iter_mut().zip([colour.b, colour.g, colour.r]) {
                *v = (*v as f32 + (c * 255.0 - *v as f32) * share).round() as u8;
            }
        });
        Ok(picture)
    }

    fn light(&self, t: f64, size: Size) -> Result<Vec<u16>> {
        let mut light = self.film.light(t, size)?;
        self.each(t, size, |at, colour, share| {
            // Bright light is lifted above white later on. The title is not, so it starts from less.
            let colour = unlifted([colour.r, colour.g, colour.b]);
            for (v, c) in light[at..at + 3].iter_mut().zip(colour) {
                let under = VALUES[*v as usize];
                *v = half(under + (c - under) * share);
            }
        });
        Ok(light)
    }

    fn shot(&self, t: f64, size: Size) -> Result<Shot> {
        if self.seen(t).next().is_none() {
            return self.film.shot(t, size);
        }
        Ok(Shot::of(&self.light(t, size)?, size))
    }

    fn is_bright(&self) -> bool {
        self.film.is_bright()
    }

    fn has_grain(&self) -> bool {
        self.film.has_grain()
    }
}
