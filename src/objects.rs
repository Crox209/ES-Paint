use super::*;
use crate::place::Insert;
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct Scene {
    base: Option<Arc<Img>>,
    layers: Vec<Layer>,
}
#[derive(Clone)]
enum Layer {
    Item(Insert),
    Paint(Arc<Vec<(u32, Ink)>>),
}
impl Scene {
    fn render(&self, skip: Option<usize>) -> Img {
        let out = self.base.as_deref().unwrap().clone();
        self.composite(out, 0, skip)
    }
    fn composite(&self, mut out: Img, start: usize, skip: Option<usize>) -> Img {
        for (n, layer) in self.layers.iter().enumerate().skip(start) {
            if skip == Some(n) {
                break;
            }
            match layer {
                Layer::Item(item) => item.paint(&mut out),
                Layer::Paint(changes) => {
                    for &(idx, c) in changes.iter() {
                        let w = out.width();
                        out[(idx % w, idx / w)] = c
                    }
                }
            }
        }
        out
    }
    // Keep intervening brush strokes in their original stacking order.
    fn sync(&mut self, current: &Img) {
        if self.base.is_none() {
            self.base = Some(Arc::new(current.clone()));
            return;
        }
        let old = self.render(None);
        let changes: Vec<_> = old
            .pixels()
            .zip(current.pixels())
            .enumerate()
            .filter_map(|(idx, (a, b))| (a != b).then_some((idx as u32, *b)))
            .collect();
        if !changes.is_empty() {
            self.layers.push(Layer::Paint(Arc::new(changes)))
        }
    }
}
#[derive(Clone, PartialEq)]
pub struct Caption {
    pub value: String,
    pub size: f32,
    pub bold: bool,
    pub color: Color32,
}
impl Paint {
    pub fn foreground(&mut self, ctx: &Context) {
        if let Some(n) = self.edit_index {
            if n + 1 < self.scene.layers.len() && self.above.is_none() {
                let (w, h) = self.im.dimensions();
                let upper = self.scene.composite(Img::new(w, h), n + 1, None);
                self.above = Some(ctx.load_texture(
                    "Annotations",
                    ColorImage::from_rgba_unmultiplied([w as _, h as _], upper.as_raw()),
                    TextureOptions::NEAREST,
                ));
            }
        }
    }
    pub fn pick_object(&mut self, p: Pt) -> bool {
        let Some(n) = self
            .scene
            .layers
            .iter()
            .rposition(|l| matches!(l,Layer::Item(i) if i.contains(p)))
        else {
            return false;
        };
        self.scene.sync(&self.im);
        let Layer::Item(i) = &self.scene.layers[n] else {
            unreachable!()
        };
        self.inserted = Some(i.clone());
        self.edit_index = Some(n);
        self.im = self.scene.render(Some(n));
        self.refresh = true;
        self.sel = None;
        self.tool = "Select";
        true
    }
    pub fn restore_object(&mut self) -> Option<usize> {
        self.above = None;
        let n = self.edit_index.take()?;
        self.im = self.scene.render(None);
        self.refresh = true;
        Some(n)
    }
    pub fn delete_object(&mut self) {
        if let Some(n) = self.restore_object() {
            self.mark();
            self.scene.layers.remove(n);
            self.im = self.scene.render(None);
        }
        self.inserted = None;
    }
    pub fn commit_object(&mut self, mut item: Insert) {
        item.clear_preview();
        if let Some(n) = self.restore_object() {
            if let Layer::Item(old) = &self.scene.layers[n] {
                if old.area == item.area && old.angle == item.angle && old.caption == item.caption {
                    return;
                }
            }
            self.mark();
            self.scene.layers[n] = Layer::Item(item);
            self.im = self.scene.render(None);
        } else {
            self.mark();
            self.scene.sync(&self.im);
            item.paint(&mut self.im);
            self.scene.layers.push(Layer::Item(item));
        }
    }
    pub fn edit_text(&mut self) {
        let Some(i) = &self.inserted else { return };
        let Some(c) = &i.caption else { return };
        self.text = c.value.clone();
        self.size = c.size * i.area.3 as f32 / i.source.height() as f32;
        self.bold = c.bold;
        self.color = c.color;
        self.text_backup = Some(i.clone());
        self.dialog = "Text";
        self.focus_text = true;
    }
    pub fn text_window(&mut self, ctx: &Context) {
        let mut ok = false;
        let mut cancel = ctx.input(|s| s.key_pressed(Key::Escape));
        let anchor = if self.text_left {
            Align2::LEFT_TOP
        } else {
            Align2::RIGHT_TOP
        };
        let dx = if self.text_left { 22. } else { -22. };
        Window::new("Text")
            .id(Id::new(("caption", self.text_left)))
            .default_pos(anchor.pos_in_rect(&ctx.screen_rect()) + vec2(dx, 160.))
            .pivot(anchor)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                let response = ui.add(
                    TextEdit::multiline(&mut self.text)
                        .desired_rows(3)
                        .desired_width(245.)
                        .hint_text("Type here…"),
                );
                if self.focus_text {
                    response.request_focus();
                    self.focus_text = false;
                }
                ui.add(
                    Slider::new(&mut self.size, 6.0..=400.)
                        .logarithmic(true)
                        .suffix(" px")
                        .text("Size"),
                );
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.bold, "Bold");
                    ui.color_edit_button_srgba(&mut self.color);
                    ui.label("Color");
                });
                ui.horizontal(|ui| {
                    ok = ui
                        .add_enabled(!self.text.trim().is_empty(), Button::new("Done"))
                        .clicked();
                    cancel |= ui.button("Cancel").clicked();
                });
            });
        if cancel {
            self.inserted = self.text_backup.take();
            self.dialog = "";
            if self.inserted.is_none() {
                self.tool = "Text"
            }
            return;
        }
        let caption = Caption {
            value: self.text.clone(),
            size: self.size,
            bold: self.bold,
            color: self.color,
        };
        if self.inserted.as_ref().and_then(|i| i.caption.as_ref()) != Some(&caption) {
            let (x, y) = self.last;
            let width = caption
                .value
                .lines()
                .map(|s| s.chars().count())
                .max()
                .unwrap_or(0);
            let mut im = Img::new(
                self.im
                    .width()
                    .min(((width + 1) as f32 * caption.size * 1.5).ceil() as u32),
                self.im
                    .height()
                    .min(((caption.value.lines().count() + 1) as f32 * caption.size).ceil() as u32),
            );
            if let Err(e) = lettering(
                &mut im,
                (0, 0),
                &caption.value,
                caption.size,
                ink(caption.color),
                caption.bold,
            ) {
                self.msg = e;
                return;
            }
            let (mut w, mut h) = (1, 1);
            for (x, y, c) in im.enumerate_pixels() {
                if c[3] > 0 {
                    w = w.max(x + 1);
                    h = h.max(y + 1)
                }
            }
            let raster = ops::crop_imm(&im, 0, 0, w, h).to_image();
            let old = self.inserted.take();
            let (x, y, angle) = old
                .as_ref()
                .map(|i| (i.area.0, i.area.1, i.angle))
                .unwrap_or((x as u32, y as u32, 0.));
            let mut i = Insert::new(
                raster,
                (
                    x.min(self.im.width() - w),
                    y.min(self.im.height() - h),
                    w,
                    h,
                ),
            );
            i.caption = Some(caption);
            i.angle = angle;
            self.inserted = Some(i);
            self.tool = "Select";
            ctx.request_repaint();
        }
        if ok {
            self.text_backup = None;
            self.dialog = "";
            ctx.request_repaint()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc() -> Paint {
        Paint {
            im: blank(320, 180),
            colors: [Color32::BLACK, Color32::RED],
            zoom: 1.,
            size: 24.,
            ..Default::default()
        }
    }
    #[test]
    fn move_over_drawing_and_undo() {
        let mut p = doc();
        p.insert(Img::from_pixel(80, 40, ink(Color32::BLUE)), None);
        p.place();
        p.tool = "Pencil";
        p.active = 1;
        p.draw((150, 85), true, false);
        p.start = None;
        assert_eq!(p.im[(150, 85)], ink(Color32::RED));
        assert!(p.pick_object((154, 90)));
        let i = p.inserted.as_mut().unwrap();
        i.area = (10, 20, 60, 30);
        i.angle = std::f32::consts::FRAC_PI_2;
        p.place();
        assert_eq!(p.im[(150, 85)], ink(Color32::RED));
        assert_eq!(p.im[(154, 90)], ink(Color32::WHITE));
        assert_eq!(p.im[(40, 8)], ink(Color32::BLUE));
        assert_eq!(p.im[(14, 25)], ink(Color32::WHITE));
        p.action("Undo");
        assert_eq!(p.im[(154, 90)], ink(Color32::BLUE));
        p.action("Redo");
        assert!(p.pick_object((40, 8)));
        p.delete_object();
        assert_eq!(p.im[(40, 8)], ink(Color32::WHITE));
        p.action("Undo");
        assert!(p.pick_object((40, 8)));
        p.cancel_insert();
        assert_eq!(p.im[(40, 8)], ink(Color32::BLUE));
    }
    #[test]
    fn live_caption_input_and_reopen() {
        let mut p = doc();
        p.active = 1;
        p.tool = "Text";
        p.draw((12, 15), true, false);
        let ctx = Context::default();
        let frame = |p: &mut Paint, events| {
            let _ = ctx.run(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| p.popup(ctx),
            );
        };
        frame(&mut p, vec![]);
        frame(&mut p, vec![]);
        frame(&mut p, vec![Event::Text("Slides".into())]);
        assert_eq!(p.text, "Slides");
        let w = p.inserted.as_ref().unwrap().area.2;
        p.size = 48.;
        frame(&mut p, vec![]);
        assert!(p.inserted.as_ref().unwrap().area.2 > w);
        assert_eq!(p.im, blank(320, 180));
        p.dialog = "";
        p.place();
        assert!(p.im.pixels().any(|v| *v == ink(Color32::RED)));
        assert!(p.pick_object((20, 30)));
        p.edit_text();
        assert_eq!(p.text, "Slides");
        p.text = "New".into();
        frame(&mut p, vec![]);
        p.dialog = "";
        p.place();
        assert!(p.pick_object((20, 30)));
        p.edit_text();
        assert_eq!(p.text, "New");
    }
}
