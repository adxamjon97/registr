//! A picture of the window for a page. The window is drawn anew in every frame, but almost all of it is what the page has already seen,
//! perhaps in another place: each shape becomes a piece that is sent once, and a frame is a list of pieces with their places. Of the
//! list itself only what lies between a beginning and an end that have not changed is sent. `studio/web/page.js` reads this.
use eframe::egui::epaint::{ClippedPrimitive, ClippedShape, ImageData, ImageDelta, Mesh, Primitive, Shape, Tessellator};
use eframe::egui::{Color32, FullOutput, Rect, TextureFilter, TextureId, Vec2};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// A place in a piece is counted in these parts of a pixel, a place in a texture in these parts of a texel.
const PIXEL: f32 = 8.0;
const TEXEL: f32 = 16.0;
/// When the page has learned so many pieces, it forgets them all, and we do too.
const PIECES: usize = 30_000;
const CLIPS: usize = 4_000;

/// Numbers in as few bytes as they need, seven bits in each.
#[derive(Default)]
pub struct Bytes(pub Vec<u8>);
impl Bytes {
    fn count(&mut self, mut number: usize) {
        while number > 0x7f { self.0.push(number as u8 | 0x80); number >>= 7 }
        self.0.push(number as u8);
    }
    /// Small numbers of both signs stay small.
    fn step(&mut self, number: i32) { self.count(((number << 1) ^ (number >> 31)) as u32 as usize) }
    /// Each number as the way from the one before it.
    fn steps(&mut self, numbers: impl Iterator<Item = i32>) { let mut last = 0; numbers.for_each(|number| { self.step(number.wrapping_sub(last)); last = number }) }
    fn colour(&mut self, colour: Color32) { self.0.extend(colour.to_array()) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Entry { piece: usize, clip: usize, left: i32, top: i32 }
struct Texture { size: [usize; 2], pixels: Vec<Color32>, is_smooth: bool }

#[derive(Default)]
pub struct Pictures {
    /// What the page keeps, by two sums of the bytes of a piece.
    pieces: HashMap<(u64, u64), usize>,
    clips: HashMap<[i32; 4], usize>,
    entries: Vec<Entry>,
    textures: HashMap<u64, Texture>,
    canvas: ([i32; 2], Color32),
    /// The page knows nothing.
    is_anew: bool,
}

fn sums(bytes: &[u8]) -> (u64, u64) {
    let sum = |seed: u8| { let mut hasher = std::hash::DefaultHasher::new(); (seed, bytes).hash(&mut hasher); hasher.finish() };
    (sum(1), sum(2))
}
/// Shapes one by one, those inside of others too.
fn apart(shape: ClippedShape, each: &mut impl FnMut(ClippedShape)) {
    let ClippedShape { clip_rect, shape, transform_after_tessellation } = shape;
    match shape {
        Shape::Vec(shapes) => shapes.into_iter().for_each(|shape| apart(ClippedShape { clip_rect, shape, transform_after_tessellation }, each)),
        Shape::Noop => {}
        shape => each(ClippedShape { clip_rect, shape, transform_after_tessellation }),
    }
}

impl Pictures {
    pub fn new() -> Pictures { Pictures { is_anew: true, ..Pictures::default() } }
    /// Somebody looks who has seen nothing yet.
    pub fn forget(&mut self) { self.is_anew = true }

    /// The next picture, packed; `None`: nothing has changed. `size`: of the canvas, in pixels.
    pub fn next(&mut self, ctx: &eframe::egui::Context, number: usize, mut output: FullOutput, size: Vec2, ground: Color32) -> Option<Vec<u8>> {
        let scale = output.pixels_per_point;
        if self.is_anew || self.pieces.len() > PIECES || self.clips.len() > CLIPS {
            (self.pieces, self.clips, self.entries) = Default::default();
            self.is_anew = true;
        }
        let mut textures = Bytes::default();
        let mut changed: Vec<(u64, ImageDelta)> = vec![];
        for (id, deltas) in std::mem::take(&mut output.textures_delta.set) {
            let TextureId::Managed(id) = id else { continue };
            for delta in deltas { self.keep(id, &delta); changed.push((id, delta)) }
        }
        if self.is_anew {
            textures.count(self.textures.len());
            self.textures.iter().for_each(|(id, texture)| patch(&mut textures, *id, true, [0, 0], texture.size, &texture.pixels, texture.is_smooth));
        } else {
            textures.count(changed.len());
            for (id, delta) in &changed {
                let ImageData::Color(image) = &delta.image;
                patch(&mut textures, *id, delta.pos.is_none(), delta.pos.unwrap_or_default(), image.resolution(), image.pixels(), is_smooth(delta));
            }
        }

        let (options, letters) = (ctx.tessellation_options(|options| *options), ctx.fonts(|fonts| fonts.font_image_resolution()));
        let mut tessellator = Tessellator::new(scale, options, letters, vec![]);
        let (mut entries, mut pieces, mut clips) = (Vec::with_capacity(self.entries.len()), (0, Bytes::default()), (0, Bytes::default()));
        let mut drawn: Vec<ClippedPrimitive> = vec![];
        output.shapes.into_iter().for_each(|shape| apart(shape, &mut |shape| {
            drawn.clear();
            tessellator.tessellate_clipped_shape(shape, &mut drawn);
            for ClippedPrimitive { clip_rect, primitive } in drawn.drain(..) {
                let Primitive::Mesh(mesh) = primitive else { continue };
                let Some(clip) = clip(clip_rect, scale, size).filter(|_| !mesh.is_empty()) else { continue };
                let Some((bytes, [left, top])) = self.piece(&mesh, scale) else { continue };
                let (fresh, known) = (self.pieces.len(), self.clips.len());
                let piece = *self.pieces.entry(sums(&bytes)).or_insert_with(|| { pieces.0 += 1; pieces.1.0.extend(&bytes); fresh });
                let clip = *self.clips.entry(clip).or_insert_with(|| { clips.0 += 1; clip.iter().for_each(|side| clips.1.step(*side)); known });
                entries.push(Entry { piece, clip, left, top });
            }
        }));
        for id in std::mem::take(&mut output.textures_delta.free) { if let TextureId::Managed(id) = id { self.textures.remove(&id); } }

        let canvas = ([size.x as i32, size.y as i32], ground);
        if !self.is_anew && changed.is_empty() && canvas == self.canvas && entries == self.entries { return None }
        let mut all = Bytes::default();
        all.count(number);
        all.count(usize::from(self.is_anew));
        canvas.0.iter().for_each(|side| all.count(*side as usize));
        all.colour(ground);
        all.0.extend(textures.0);
        all.count(pieces.0);
        all.0.extend(pieces.1.0);
        all.count(clips.0);
        all.0.extend(clips.1.0);
        list(&mut all, &self.entries, &entries);
        (self.canvas, self.entries, self.is_anew) = (canvas, entries, false);
        Some(registr::zlib::deflate_raw(&all.0))
    }

    fn keep(&mut self, id: u64, delta: &ImageDelta) {
        let ImageData::Color(image) = &delta.image;
        let Some([left, top]) = delta.pos else {
            self.textures.insert(id, Texture { size: image.resolution(), pixels: image.pixels().to_vec(), is_smooth: is_smooth(delta) });
            return;
        };
        let Some(whole) = self.textures.get_mut(&id) else { return };
        let [width, _] = image.resolution();
        for (row, line) in image.pixels().chunks(width.max(1)).enumerate() {
            let from = (top + row) * whole.size[0] + left;
            whole.pixels[from..from + width].copy_from_slice(line);
        }
    }
    /// The bytes of a shape, the same wherever it stands, and its place.
    fn piece(&self, mesh: &Mesh, scale: f32) -> Option<(Vec<u8>, [i32; 2])> {
        let TextureId::Managed(texture) = mesh.texture_id else { return None };
        let [wide, high] = self.textures.get(&texture)?.size;
        let first = mesh.vertices.first()?.pos;
        let place = [(first.x * scale).floor() as i32, (first.y * scale).floor() as i32];
        let along = |at: f32, from: i32| ((at * scale - from as f32) * PIXEL).round() as i32;
        let mut bytes = Bytes::default();
        bytes.count(texture as usize);
        bytes.count(mesh.vertices.len());
        bytes.count(mesh.indices.len());
        bytes.steps(mesh.vertices.iter().map(|vertex| along(vertex.pos.x, place[0])));
        bytes.steps(mesh.vertices.iter().map(|vertex| along(vertex.pos.y, place[1])));
        bytes.steps(mesh.vertices.iter().map(|vertex| (vertex.uv.x * wide as f32 * TEXEL).round() as i32));
        bytes.steps(mesh.vertices.iter().map(|vertex| (vertex.uv.y * high as f32 * TEXEL).round() as i32));
        mesh.vertices.iter().for_each(|vertex| bytes.colour(vertex.color));
        bytes.steps(mesh.indices.iter().map(|index| *index as i32));
        Some((bytes.0, place))
    }
}

fn is_smooth(delta: &ImageDelta) -> bool { delta.options.magnification == TextureFilter::Linear }
fn patch(all: &mut Bytes, id: u64, is_whole: bool, at: [usize; 2], size: [usize; 2], pixels: &[Color32], is_smooth: bool) {
    all.count(id as usize);
    all.count(usize::from(is_whole) | usize::from(is_smooth) << 1);
    at.into_iter().chain(size).for_each(|number| all.count(number));
    pixels.iter().for_each(|pixel| all.colour(*pixel));
}
/// Pixels of the canvas, as egui itself rounds them; `None`: nothing would be seen.
fn clip(rect: Rect, scale: f32, size: Vec2) -> Option<[i32; 4]> {
    let along = |at: f32, most: f32| (at * scale).round().clamp(0.0, most) as i32;
    let sides = [along(rect.min.x, size.x), along(rect.min.y, size.y), along(rect.max.x, size.x), along(rect.max.y, size.y)];
    (sides[0] < sides[2] && sides[1] < sides[3]).then_some(sides)
}
/// What of the list is new: how many lines stay at its beginning and at its end, and those between them.
fn list(all: &mut Bytes, old: &[Entry], new: &[Entry]) {
    let least = old.len().min(new.len());
    let head = old.iter().zip(new).take_while(|pair| pair.0 == pair.1).count();
    let tail = old.iter().rev().zip(new.iter().rev()).take(least - head).take_while(|pair| pair.0 == pair.1).count();
    let between = &new[head..new.len() - tail];
    [head, tail, between.len()].into_iter().for_each(|number| all.count(number));
    // each column by itself: they pack better so
    all.steps(between.iter().map(|entry| entry.piece as i32));
    all.steps(between.iter().map(|entry| entry.clip as i32));
    all.steps(between.iter().map(|entry| entry.left));
    all.steps(between.iter().map(|entry| entry.top));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_take_few_bytes() {
        let mut bytes = Bytes::default();
        bytes.count(5);
        bytes.count(300);
        bytes.steps([1, 0, -100].into_iter());
        assert_eq!(bytes.0, [5, 0xac, 2, 2, 1, 199, 1], "as the page reads them");
    }
    #[test]
    fn only_what_is_new_in_a_list_is_told() {
        let entry = |piece| Entry { piece, clip: 0, left: 0, top: 0 };
        let mut bytes = Bytes::default();
        list(&mut bytes, &[entry(1), entry(1), entry(2)], &[entry(1), entry(1), entry(1), entry(2)]);
        assert_eq!(bytes.0, [2, 1, 1, 2, 0, 0, 0], "one line more between equal ones");
    }
    #[test]
    fn a_window_that_stands_still_sends_nothing() {
        use eframe::egui;
        let ctx = egui::Context::default();
        let mut pictures = Pictures::new();
        let mut look = |text: &str, down: f32, number| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0))), ..Default::default() };
            let output = ctx.run_ui(input, |ui| { ui.add_space(down); ui.label(text); });
            pictures.next(&ctx, number, output, egui::vec2(300.0, 200.0), Color32::BLACK).map(|bytes| bytes.len())
        };
        // letters come to the texture with the first frame
        let first = look("Приходная накладная", 0.0, 1).expect("a picture");
        while look("Приходная накладная", 0.0, 2).is_some() {}
        let moved = look("Приходная накладная", 40.0, 3).expect("a picture");
        assert!(moved * 10 < first && moved < 60, "a text that has moved is not sent again: {first}, {moved}");
        assert_eq!(look("Приходная накладная", 40.0, 4), None, "nothing is new");
    }
}
