use super::*;

use eframe::egui::emath::Rot2;
#[derive(Clone)]
pub struct Insert {
    pub angle: f32,
    pub caption: Option<objects::Caption>,
    pub source: std::sync::Arc<Img>,
    texture: Option<TextureHandle>,
    pub(super) area: Area,
    drag: Option<(usize, Pos2, Area)>,
}

fn decode(file: DroppedFile) -> Result<Img, String> {
    let image = if let Some(path) = file.path {
        image::open(path)
    } else if let Some(bytes) = file.bytes {
        image::load_from_memory(&bytes)
    } else {
        return Err("No image data in this item.".into());
    };
    image
        .map(|i| i.into_rgba8())
        .map_err(|e| format!("Could not insert image. {e}"))
}

#[cfg(target_os = "macos")]
fn pasteboard_image(board: &objc2_app_kit::NSPasteboard) -> Option<Img> {
    use objc2_app_kit::{NSPasteboardTypePNG, NSPasteboardTypeTIFF};
    // Both pasteboard constants are present on every supported version of macOS.
    for kind in unsafe { [NSPasteboardTypePNG, NSPasteboardTypeTIFF] } {
        if let Some(data) = board.dataForType(kind) {
            if let Ok(image) = image::load_from_memory(&data.to_vec()) {
                return Some(image.into_rgba8());
            }
        }
    }
    None
}
fn clipboard() -> Result<Img, String> {
    #[cfg(target_os = "macos")]
    if let Some(im) = pasteboard_image(&objc2_app_kit::NSPasteboard::generalPasteboard()) {
        return Ok(im);
    }
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    if let Ok(i) = cb.get_image() {
        if let Some(im) = Img::from_raw(i.width as u32, i.height as u32, i.bytes.into_owned()) {
            return Ok(im);
        }
    }
    if let Ok(paths) = cb.get().file_list() {
        for path in paths {
            if let Ok(im) = image::open(path) {
                return Ok(im.into_rgba8());
            }
        }
    }
    Err(
        "No supported image on the clipboard. Copy a screenshot or an image file, then choose Edit > Paste."
            .into(),
    )
}

fn fit((w, h): (u32, u32), (cw, ch): (u32, u32), enlarge: bool) -> (u32, u32) {
    let mut k = (cw as f32 / w as f32).min(ch as f32 / h as f32);
    if !enlarge {
        k = k.min(1.)
    }
    (
        ((w as f32 * k).round() as u32).clamp(1, cw),
        ((h as f32 * k).round() as u32).clamp(1, ch),
    )
}

fn transform((x, y, w, h): Area, id: usize, delta: Vec2, (cw, ch): (u32, u32), free: bool) -> Area {
    let dx = delta.x.round() as i32;
    let dy = delta.y.round() as i32;
    if id == 8 {
        return (
            (x as i32 + dx).clamp(0, (cw - w) as i32) as u32,
            (y as i32 + dy).clamp(0, (ch - h) as i32) as u32,
            w,
            h,
        );
    }
    let left = matches!(id, 0 | 6 | 7);
    let top = matches!(id, 0 | 1 | 2);
    let mw = if left { x + w } else { cw - x };
    let mh = if top { y + h } else { ch - y };
    let mut nw = if id == 1 || id == 5 {
        w
    } else {
        (w as i32 + if left { -dx } else { dx }).clamp(1, mw as i32) as u32
    };
    let mut nh = if id == 3 || id == 7 {
        h
    } else {
        (h as i32 + if top { -dy } else { dy }).clamp(1, mh as i32) as u32
    };
    if id % 2 == 0 && !free {
        let k = if nw.abs_diff(w) >= nh.abs_diff(h) {
            nw as f32 / w as f32
        } else {
            nh as f32 / h as f32
        };
        let k = k.min(mw as f32 / w as f32).min(mh as f32 / h as f32);
        nw = ((w as f32 * k).round() as u32).clamp(1, mw);
        nh = ((h as f32 * k).round() as u32).clamp(1, mh);
    }
    (
        if left { x + w - nw } else { x },
        if top { y + h - nh } else { y },
        nw,
        nh,
    )
}
impl Insert {
    pub fn new(source: Img, area: Area) -> Self {
        Self {
            source: source.into(),
            area,
            angle: 0.,
            caption: None,
            texture: None,
            drag: None,
        }
    }
    pub fn clear_preview(&mut self) {
        self.texture = None;
        self.drag = None
    }
    pub fn contains(&self, p: Pt) -> bool {
        let r = self.rect(Rect::ZERO, 1.);
        r.contains(
            r.center()
                + Rot2::from_angle(-self.angle) * (pos2(p.0 as f32, p.1 as f32) - r.center()),
        )
    }
    fn bounds(&self) -> (i64, i64, u32, u32) {
        let (x, y, w, h) = self.area;
        let (s, c) = self.angle.sin_cos();
        let rw = (c.abs() * w as f32 + s.abs() * h as f32).round() as u32;
        let rh = (s.abs() * w as f32 + c.abs() * h as f32).round() as u32;
        (
            x as i64 + (w as i64 - rw as i64) / 2,
            y as i64 + (h as i64 - rh as i64) / 2,
            rw,
            rh,
        )
    }
    pub fn paint(&self, im: &mut Img) {
        let (x, y, _, _) = self.bounds();
        ops::overlay(im, &self.raster(), x, y)
    }

    pub(super) fn raster(&self) -> Img {
        let (_, _, w, h) = self.area;
        if self.angle != 0. {
            let (_, _, rw, rh) = self.bounds();
            let rot = Rot2::from_angle(-self.angle);
            let src = &*self.source;
            let scale = vec2(
                src.width() as f32 / w as f32,
                src.height() as f32 / h as f32,
            );
            return Img::from_fn(rw, rh, |x, y| {
                let v =
                    rot * vec2(
                        x as f32 + 0.5 - rw as f32 / 2.,
                        y as f32 + 0.5 - rh as f32 / 2.,
                    ) + vec2(w as f32, h as f32) * 0.5;
                if v.x < 0. || v.y < 0. || v.x >= w as f32 || v.y >= h as f32 {
                    return Rgba([0; 4]);
                }
                ops::interpolate_bilinear(
                    src,
                    (v.x * scale.x - 0.5).clamp(0., (src.width() - 1) as f32),
                    (v.y * scale.y - 0.5).clamp(0., (src.height() - 1) as f32),
                )
                .unwrap_or(Rgba([0; 4]))
            });
        }
        if self.source.dimensions() == (w, h) {
            (*self.source).clone()
        } else {
            ops::resize(&*self.source, w, h, ops::FilterType::Lanczos3)
        }
    }
    fn rect(&self, r: Rect, z: f32) -> Rect {
        let (x, y, w, h) = self.area;
        Rect::from_min_size(r.min + vec2(x as _, y as _) * z, vec2(w as _, h as _) * z)
    }
    fn handles(r: Rect) -> [Pos2; 8] {
        [
            r.left_top(),
            r.center_top(),
            r.right_top(),
            r.right_center(),
            r.right_bottom(),
            r.center_bottom(),
            r.left_bottom(),
            r.left_center(),
        ]
    }
    fn preview(&mut self, ui: &Ui, canvas: Rect, z: f32, above: Option<&TextureHandle>) {
        let rect = self.rect(canvas, z);
        let p = ui.painter();
        let tex = self.texture.get_or_insert_with(|| {
            ui.ctx().load_texture(
                "Inserted image",
                ColorImage::from_rgba_unmultiplied(
                    [self.source.width() as _, self.source.height() as _],
                    self.source.as_raw(),
                ),
                TextureOptions::LINEAR,
            )
        });
        let rot = Rot2::from_angle(self.angle);
        let mut mesh = Mesh::with_texture(tex.id());
        mesh.add_rect_with_uv(
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        mesh.rotate(rot, rect.center());
        p.with_clip_rect(canvas).add(mesh);
        if let Some(texture) = above {
            p.image(
                texture.id(),
                canvas,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        let blue = Color32::from_rgb(0, 114, 218);
        let pts = Self::handles(rect).map(|v| rect.center() + rot * (v - rect.center()));
        for stroke in [(3., Color32::WHITE), (1.5, blue)] {
            p.add(Shape::closed_line(
                vec![pts[0], pts[2], pts[4], pts[6]],
                stroke,
            ));
        }
        for id in [0, 2, 4, 6] {
            p.rect(
                Rect::from_center_size(pts[id], Vec2::splat(10.)),
                1.,
                Color32::WHITE,
                (2., blue),
                StrokeKind::Middle,
            );
        }
        let knob = pts[1] + rot * vec2(0., -23.);
        p.line_segment([pts[1], knob], (2., blue));
        p.circle(knob, 6., blue, (2., Color32::WHITE));
    }
}
impl Paint {
    pub fn paste(&mut self) {
        match clipboard() {
            Ok(im) => self.insert(im, None),
            Err(e) => self.msg = e,
        }
    }
    pub fn insert(&mut self, im: Img, center: Option<Pos2>) {
        if im.width().max(im.height()) > 8192 || im.width().min(im.height()) == 0 {
            self.msg = "Use an image between 1 and 8192 pixels per side.".into();
            return;
        }
        self.place();
        let (cw, ch) = self.im.dimensions();
        let (w, h) = fit(im.dimensions(), (cw, ch), false);
        let c = center.unwrap_or(pos2(cw as f32 / 2., ch as f32 / 2.));
        let x = (c.x - w as f32 / 2.).round().clamp(0., (cw - w) as f32) as u32;
        let y = (c.y - h as f32 / 2.).round().clamp(0., (ch - h) as f32) as u32;
        self.inserted = Some(Insert::new(im, (x, y, w, h)));
        self.sel = None;
        self.tool = "Select";
    }
    pub fn place(&mut self) {
        if let Some(i) = self.inserted.take() {
            self.commit_object(i);
        }
    }
    pub fn cancel_insert(&mut self) {
        self.restore_object();
        self.inserted = None;
    }
    pub fn placement_bar(&mut self, ui: &mut Ui) {
        let (cw, ch) = self.im.dimensions();
        if let Some(i) = self.inserted.as_mut() {
            let (_, _, w, h) = i.area;
            ui.strong(format!("{w} × {h} px"));
            if i.caption.is_some() && ui.button("Edit text").clicked() {
                self.edit_text();
                return;
            }
            if ui.button("↻ 90°").clicked() {
                i.angle += std::f32::consts::FRAC_PI_2
            }
            let mut angle = i.angle.to_degrees().rem_euclid(360.);
            if ui.add(DragValue::new(&mut angle).suffix("°")).changed() {
                i.angle = angle.to_radians()
            }
            if ui.button("Fit canvas").clicked() {
                let (w, h) = fit(i.source.dimensions(), (cw, ch), true);
                i.area = ((cw - w) / 2, (ch - h) / 2, w, h)
            }
            if ui.button("Center").clicked() {
                i.area = ((cw - w) / 2, (ch - h) / 2, w, h)
            }
            if ui.button("Place ↵").clicked() {
                self.place()
            }
            if ui.button("Cancel").clicked() {
                self.cancel_insert()
            }
        } else if ui.button("Insert image…").clicked() {
            self.action("Insert image")
        }
    }
    pub fn import_files(&mut self, ctx: &Context, r: Rect) {
        let (files, hover, pos) = ctx.input(|i| {
            (
                i.raw.dropped_files.clone(),
                !i.raw.hovered_files.is_empty(),
                i.pointer.hover_pos(),
            )
        });
        if hover {
            let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("drop")));
            p.rect_filled(r, 0., Color32::from_rgba_unmultiplied(10, 79, 146, 110));
            p.text(
                r.intersect(ctx.screen_rect()).center(),
                Align2::CENTER_CENTER,
                "Drop image to place it",
                FontId::proportional(24.),
                Color32::WHITE,
            );
        }
        let center = pos
            .or(self.drop_pos)
            .filter(|p| r.contains(*p))
            .map(|p| ((p - r.min) / self.zoom).to_pos2());
        self.drop_pos = if hover { pos.or(self.drop_pos) } else { None };
        for file in files {
            match decode(file) {
                Ok(im) => self.insert(im, center),
                Err(e) => self.msg = e,
            }
            ctx.request_repaint();
        }
    }
    pub fn interact_insert(&mut self, ui: &Ui, r: Rect, hovered: bool) {
        let Some(i) = &mut self.inserted else { return };
        let z = self.zoom;
        let b = i.rect(r, z);
        let (pos, press, down, shift) = ui.input(|s| {
            (
                s.pointer.interact_pos(),
                s.pointer.primary_pressed(),
                s.pointer.primary_down(),
                s.modifiers.shift,
            )
        });
        if let Some(pos) = pos {
            let rot = Rot2::from_angle(-i.angle);
            let local = b.center() + rot * (pos - b.center());
            let handle = Insert::handles(b)
                .into_iter()
                .enumerate()
                .filter(|(id, _)| id % 2 == 0)
                .find(|(_, pt)| pt.distance(local) <= 7.)
                .map(|(id, _)| id);
            let handle = if local.distance(b.center_top() - vec2(0., 23.)) <= 9. {
                Some(9)
            } else {
                handle
            };
            let hit = handle.or_else(|| b.contains(local).then_some(8));
            if hovered
                || i.drag.is_some()
                || (handle.is_some()
                    && ui.clip_rect().contains(pos)
                    && ui.ctx().layer_id_at(pos) == Some(ui.layer_id()))
            {
                if let Some(id) = i.drag.map(|d| d.0).or(hit) {
                    ui.ctx().set_cursor_icon(match id {
                        0 | 4 => CursorIcon::ResizeNwSe,
                        2 | 6 => CursorIcon::ResizeNeSw,
                        1 | 5 => CursorIcon::ResizeVertical,
                        3 | 7 => CursorIcon::ResizeHorizontal,
                        _ => CursorIcon::Move,
                    });
                }
                if press {
                    if let Some(id) = hit {
                        i.drag = Some((id, pos, i.area))
                    } else {
                        self.place();
                        let v = (pos - r.min) / z;
                        if self.pick_object((v.x as i32, v.y as i32)) {
                            let next = self.inserted.as_mut().unwrap();
                            next.drag = Some((8, pos, next.area));
                        }
                        return;
                    }
                }
                if let Some((id, start, a)) = i.drag {
                    if id == 9 {
                        i.angle = (pos - b.center()).angle() + std::f32::consts::FRAC_PI_2;
                        if shift {
                            i.angle = (i.angle.to_degrees() / 15.).round().to_radians() * 15.;
                        }
                    } else {
                        let delta = if id == 8 {
                            pos - start
                        } else {
                            rot * (pos - start)
                        };
                        i.area = transform(a, id, delta / z, self.im.dimensions(), shift);
                        if id != 8 {
                            let (cw, ch) = self.im.dimensions();
                            let (x, y, w, h) = i.area;
                            let delta = vec2(
                                (x as f32 - a.0 as f32) + (w as f32 - a.2 as f32) * 0.5,
                                (y as f32 - a.1 as f32) + (h as f32 - a.3 as f32) * 0.5,
                            );
                            let offset = Rot2::from_angle(i.angle) * delta - delta;
                            i.area.0 =
                                (x as f32 + offset.x).round().clamp(0., (cw - w) as f32) as u32;
                            i.area.1 =
                                (y as f32 + offset.y).round().clamp(0., (ch - h) as f32) as u32;
                        }
                    }
                }
            }
        }
        if !down {
            i.drag = None
        }
    }
    pub fn preview_insert(&mut self, ui: &Ui, r: Rect) {
        self.foreground(ui.ctx());
        if let Some(i) = &mut self.inserted {
            i.preview(ui, r, self.zoom, self.above.as_ref())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc() -> Paint {
        Paint {
            im: Img::from_pixel(200, 100, ink(Color32::RED)),
            zoom: 1.,
            tool: "Brush",
            ..Default::default()
        }
    }
    #[test]
    fn file_drop_preview_move_commit_undo() {
        let mut app = doc();
        let original = app.im.clone();
        let ctx = Context::default();
        let path = PathBuf::from(env!("OUT_DIR")).join("drop-fixture.png");
        blank(40, 20).save(&path).unwrap();
        let mut input = RawInput::default();
        input.dropped_files.push(DroppedFile {
            path: Some(path),
            ..Default::default()
        });
        input.events.push(Event::PointerMoved(pos2(60., 50.)));
        let _ = ctx.run(input, |ctx| {
            app.import_files(ctx, Rect::from_min_size(Pos2::ZERO, vec2(200., 100.)))
        });
        let item = app.inserted.as_mut().unwrap();
        assert_eq!(item.area, (40, 40, 40, 20));
        item.area = transform(item.area, 8, vec2(90., 10.), (200, 100), false);
        assert_eq!(app.im, original);
        app.place();
        assert_eq!(app.im[(135, 55)], ink(Color32::WHITE));
        assert_eq!(app.im[(55, 50)], ink(Color32::RED));
        app.action("Undo");
        assert_eq!(app.im, original);
        app.action("Redo");
        assert_eq!(app.im[(135, 55)], ink(Color32::WHITE));
    }
    #[test]
    fn resize_drag_and_cancel() {
        let mut p = doc();
        p.insert(blank(600, 600), None);
        let a = p.inserted.as_ref().unwrap().area;
        assert_eq!(a, (50, 0, 100, 100));
        assert_eq!(
            transform(a, 4, vec2(-40., 0.), (200, 100), false),
            (50, 0, 60, 60)
        );
        assert_eq!(
            transform(a, 4, vec2(-40., 0.), (200, 100), true),
            (50, 0, 60, 100)
        );
        assert_eq!(
            transform(a, 7, vec2(-90., 0.), (200, 100), false),
            (0, 0, 150, 100)
        );
        p.cancel_insert();
        assert_eq!(p.im, doc().im);
        assert!(!p.dirty);
    }
    #[test]
    fn transparent_insert_and_draw() {
        let mut p = doc();
        let mut src = Img::new(20, 20);
        src[(5, 5)] = ink(Color32::WHITE);
        p.insert(src, None);
        p.tool = "Pencil";
        p.place();
        assert_eq!(p.im[(90, 40)], ink(Color32::RED));
        assert_eq!(p.im[(95, 45)], ink(Color32::WHITE));
        p.colors[0] = Color32::BLACK;
        p.draw((95, 45), true, false);
        assert_eq!(p.im[(95, 45)], ink(Color32::BLACK));
    }
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn private_mac_pasteboard() {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeTIFF};
    use objc2_foundation::NSData;
    for (format, kind) in unsafe {
        [
            (image::ImageFormat::Png, NSPasteboardTypePNG),
            (image::ImageFormat::Tiff, NSPasteboardTypeTIFF),
        ]
    } {
        let board = NSPasteboard::pasteboardWithUniqueName();
        let mut bytes = std::io::Cursor::new(Vec::new());
        let im = Img::from_pixel(12, 24, ink(Color32::BLUE));
        im.write_to(&mut bytes, format).unwrap();
        board.clearContents();
        assert!(board.setData_forType(Some(&NSData::with_bytes(bytes.get_ref())), kind));
        assert_eq!(pasteboard_image(&board), Some(im));
        board.clearContents();
    }
}
