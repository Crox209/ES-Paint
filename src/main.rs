#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod canvas;
mod objects;
mod place;
mod ribbon;
use eframe::egui::*;
use image::{imageops as ops, Rgba, RgbaImage as Img};
use std::path::PathBuf;
type Pt = (i32, i32);
type Area = (u32, u32, u32, u32);
type Ink = Rgba<u8>;
fn ink(c: Color32) -> Ink {
    Rgba(c.to_array())
}
fn blank(w: u32, h: u32) -> Img {
    Img::from_pixel(w, h, ink(Color32::WHITE))
}
fn area((x, y): Pt, (u, v): Pt) -> Area {
    (
        x.min(u) as _,
        y.min(v) as _,
        x.abs_diff(u) + 1,
        y.abs_diff(v) + 1,
    )
}
fn stamp(im: &mut Img, (x, y): Pt, n: i32, c: Ink) {
    for i in 0..n {
        for j in 0..n {
            if (2 * i - n + 1).pow(2) + (2 * j - n + 1).pow(2) <= n * n {
                if let Some(p) =
                    im.get_pixel_mut_checked((x + i - n / 2) as _, (y + j - n / 2) as _)
                {
                    *p = c
                }
            }
        }
    }
}
fn line(im: &mut Img, (x, y): Pt, (u, v): Pt, n: i32, c: Ink) {
    let steps = (u - x).abs().max((v - y).abs()).max(1);
    for t in 0..=steps {
        stamp(im, (x + (u - x) * t / steps, y + (v - y) * t / steps), n, c)
    }
}
fn flood(im: &mut Img, p: Pt, c: Ink) {
    let old = im[(p.0 as _, p.1 as _)];
    if old == c {
        return;
    }
    let mut stack = vec![p];
    while let Some((x, y)) = stack.pop() {
        let mut l = x;
        while im.get_pixel_checked((l - 1) as _, y as _) == Some(&old) {
            l -= 1
        }
        let mut runs = [false; 2];
        while im.get_pixel_checked(l as _, y as _) == Some(&old) {
            im[(l as _, y as _)] = c;
            for (i, b) in [y - 1, y + 1].into_iter().enumerate() {
                let hit = im.get_pixel_checked(l as _, b as _) == Some(&old);
                if hit && !runs[i] {
                    stack.push((l, b))
                }
                runs[i] = hit;
            }
            l += 1;
        }
    }
}
fn shape(im: &mut Img, tool: &str, a: Pt, b: Pt, n: i32, c: Ink, fill: bool) {
    if tool == "Line" {
        line(im, a, b, n, c);
        return;
    }
    let (x, y, w, h) = area(a, b);
    let (l, t, r, d) = (x as i32, y as i32, (x + w - 1) as i32, (y + h - 1) as i32);
    let pts: Vec<Pt> = ribbon::outline(tool)
        .into_iter()
        .map(|[u, v]| {
            (
                l + ((r - l) as f32 * u).round() as i32,
                t + ((d - t) as f32 * v).round() as i32,
            )
        })
        .collect();
    let edges = || pts.iter().copied().zip(pts.iter().copied().cycle().skip(1));
    if fill {
        let mut xs = Vec::new();
        for y in t..d {
            xs.clear();
            for ((x1, y1), (x2, y2)) in edges() {
                if (y1 > y) != (y2 > y) {
                    xs.push(x1 + (y - y1) * (x2 - x1) / (y2 - y1));
                }
            }
            xs.sort_unstable();
            for pair in xs.chunks_exact(2) {
                for x in pair[0]..=pair[1] {
                    im[(x as _, y as _)] = c
                }
            }
        }
    }
    for (a, b) in edges() {
        line(im, a, b, n, c)
    }
}
fn lettering(
    im: &mut Img,
    pos: Pt,
    text: &str,
    size: f32,
    c: Ink,
    bold: bool,
) -> Result<(), String> {
    use ab_glyph::{point, Font, FontArc, ScaleFont};
    #[cfg(windows)]
    let path = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()))
        .join("Fonts")
        .join(if bold { "arialbd.ttf" } else { "arial.ttf" });
    #[cfg(not(windows))]
    let path = PathBuf::from("/System/Library/Fonts/Supplemental").join(if bold {
        "Arial Bold.ttf"
    } else {
        "Arial.ttf"
    });
    let f = FontArc::try_from_vec(std::fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let font = f.as_scaled(size);
    for (row, s) in text.lines().enumerate() {
        let mut x = pos.0 as f32;
        for ch in s.chars() {
            let id = font.glyph_id(ch);
            if let Some(g) = f.outline_glyph(id.with_scale_and_position(
                size,
                point(x, pos.1 as f32 + font.ascent() + row as f32 * size),
            )) {
                let r = g.px_bounds();
                g.draw(|i, j, v| {
                    if let Some(p) = im.get_pixel_mut_checked(
                        (r.min.x as i32 + i as i32) as _,
                        (r.min.y as i32 + j as i32) as _,
                    ) {
                        if p[3] == 0 {
                            *p = Rgba([c[0], c[1], c[2], (v * c[3] as f32).round() as u8]);
                            return;
                        }
                        for k in 0..4 {
                            p[k] = (p[k] as f32 * (1. - v) + c[k] as f32 * v).round() as u8
                        }
                    }
                });
            }
            x += font.h_advance(id);
        }
    }
    Ok(())
}
#[derive(Default)]
struct Paint {
    pan: Vec2,
    fit_view: bool,
    inserted: Option<place::Insert>,
    drop_pos: Option<Pos2>,
    hsv: eframe::egui::ecolor::Hsva,
    custom: [Option<Color32>; 10],
    im: Img,
    scene: objects::Scene,
    edit_index: Option<usize>,
    above: Option<TextureHandle>,
    text_backup: Option<place::Insert>,
    focus_text: bool,
    text_left: bool,
    undo: Vec<(Img, objects::Scene)>,
    redo: Vec<(Img, objects::Scene)>,
    tex: Option<TextureHandle>,
    refresh: bool,
    dirty: bool,
    path: Option<PathBuf>,
    tool: &'static str,
    colors: [Color32; 2],
    active: usize,
    width: i32,
    fill: bool,
    zoom: f32,
    grid: bool,
    start: Option<Pt>,
    last: Pt,
    color: Color32,
    sel: Option<Area>,
    moving: Option<(Area, Img)>,
    cursor: Option<Pt>,
    dialog: &'static str,
    pending: &'static str,
    closing: bool,
    msg: String,
    dims: [u32; 2],
    scale: bool,
    lock: bool,
    text: String,
    size: f32,
    bold: bool,
}
impl Paint {
    fn mark(&mut self) {
        while self.undo.len() >= 60
            || (!self.undo.is_empty()
                && self.undo.iter().map(|i| i.0.len()).sum::<usize>() + self.im.len() > 256_000_000)
        {
            self.undo.remove(0);
        }
        self.undo.push((self.im.clone(), self.scene.clone()));
        self.redo.clear();
        self.dirty = true;
        self.refresh = true;
    }
    fn part(&self) -> Img {
        if let Some(i) = &self.inserted {
            return i.raster();
        }
        if let Some((x, y, w, h)) = self.sel {
            ops::crop_imm(&self.im, x, y, w, h).to_image()
        } else {
            self.im.clone()
        }
    }
    fn erase(&mut self) {
        if let Some((x, y, w, h)) = self.sel.take() {
            self.mark();
            ops::replace(
                &mut self.im,
                &Img::from_pixel(w, h, ink(self.colors[1])),
                x.into(),
                y.into(),
            );
        }
    }
    fn save(&mut self, new: bool) -> bool {
        let path = if new || self.path.is_none() {
            rfd::FileDialog::new()
                .set_file_name("Untitled.png")
                .add_filter("Image", &["png", "jpg", "jpeg", "bmp"])
                .save_file()
        } else {
            self.path.clone()
        };
        let Some(mut p) = path else { return false };
        if p.extension().is_none() {
            p.set_extension("png");
        }
        let out = image::DynamicImage::ImageRgba8(self.im.clone());
        match out.save(&p) {
            Ok(()) => {
                self.path = Some(p);
                self.dirty = false;
                true
            }
            Err(e) => {
                self.msg = e.to_string();
                false
            }
        }
    }
    fn action(&mut self, a: &'static str) {
        if self.start.is_some() {
            return;
        }
        if self.inserted.is_some() {
            match a {
                "Undo" => {
                    self.cancel_insert();
                    return;
                }
                "Rotate" => {
                    self.inserted.as_mut().unwrap().angle += std::f32::consts::FRAC_PI_2;
                    return;
                }
                "Copy" | "Cut" | "Paste" | "Insert image" | "" => {}
                "Crop" => {
                    self.sel = self.inserted.as_ref().map(|i| i.area);
                    self.place()
                }
                _ => self.place(),
            }
        }
        if matches!(a, "New" | "New slide" | "Open" | "Quit") && self.dirty {
            self.pending = a;
            self.dialog = "Save changes?";
            return;
        }
        match a {
            "Quit" => self.closing = true,
            "New" | "New slide" | "Open" => {
                let (im, path) = if a == "New slide" {
                    (blank(1920, 1080), None)
                } else if a == "New" {
                    (blank(960, 600), None)
                } else {
                    let Some(p) = rfd::FileDialog::new()
                        .add_filter(
                            "Images",
                            &["png", "jpg", "jpeg", "bmp", "webp", "tiff", "gif"],
                        )
                        .pick_file()
                    else {
                        return;
                    };
                    match image::open(&p) {
                        Ok(i) if i.width().max(i.height()) <= 8192 => (i.into_rgba8(), Some(p)),
                        Ok(_) => {
                            self.msg = "Maximum side is 8192 pixels".into();
                            return;
                        }
                        Err(e) => {
                            self.msg = e.to_string();
                            return;
                        }
                    }
                };
                self.im = im;
                self.path = path;
                self.scene = Default::default();
                self.undo.clear();
                self.redo.clear();
                self.sel = None;
                self.dirty = false;
                self.refresh = true;
                self.pan = Vec2::ZERO;
                self.fit_view = true;
            }
            "Save" | "Save As" => {
                self.save(a == "Save As");
            }
            "Undo" | "Redo" => {
                let (src, dst) = if a == "Undo" {
                    (&mut self.undo, &mut self.redo)
                } else {
                    (&mut self.redo, &mut self.undo)
                };
                if let Some(i) = src.pop() {
                    dst.push((
                        std::mem::replace(&mut self.im, i.0),
                        std::mem::replace(&mut self.scene, i.1),
                    ));
                    self.refresh = true;
                    self.dirty = true;
                    self.sel = None
                }
            }
            "Select All" => {
                self.tool = "Select";
                self.sel = Some((0, 0, self.im.width(), self.im.height()))
            }
            "Copy" | "Cut" => {
                let i = self.part();
                if let Err(e) = arboard::Clipboard::new().and_then(|mut cb| {
                    cb.set_image(arboard::ImageData {
                        width: i.width() as _,
                        height: i.height() as _,
                        bytes: i.as_raw().as_slice().into(),
                    })
                }) {
                    self.msg = e.to_string()
                } else if a == "Cut" {
                    if self.inserted.is_some() {
                        self.delete_object();
                        return;
                    }
                    if self.sel.is_none() {
                        self.action("Select All")
                    }
                    self.erase()
                }
            }
            "Paste" => self.paste(),
            "Insert image" => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(
                        "Images",
                        &["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"],
                    )
                    .pick_file()
                {
                    match image::open(path) {
                        Ok(im) => self.insert(im.into_rgba8(), None),
                        Err(e) => self.msg = e.to_string(),
                    }
                }
            }
            "Crop" if self.sel.is_some() => {
                self.mark();
                self.scene = Default::default();
                self.im = self.part();
                self.sel = None
            }
            "Resize" | "Canvas size" => {
                self.dims = [self.im.width(), self.im.height()];
                self.dialog = "Canvas size"
            }
            "Clear" | "Rotate" | "Flip H" | "Flip V" | "Invert" => {
                self.mark();
                self.scene = Default::default();
                self.sel = None;
                match a {
                    "Rotate" => self.im = ops::rotate90(&self.im),
                    "Flip H" => ops::flip_horizontal_in_place(&mut self.im),
                    "Flip V" => ops::flip_vertical_in_place(&mut self.im),
                    "Invert" => ops::invert(&mut self.im),
                    _ => self.im = blank(self.im.width(), self.im.height()),
                }
            }
            _ => {}
        }
    }
    fn draw(&mut self, p: Pt, first: bool, right: bool) {
        if first {
            self.last = p;
            self.color = self.colors[if right { 1 } else { self.active }];
            if self.tool != "Select" {
                self.sel = None
            }
            match self.tool {
                "Zoom" => {
                    self.zoom = (self.zoom * if right { 0.5 } else { 2. }).clamp(0.05, 16.);
                    return;
                }
                "Picker" => {
                    let [r, g, b, _] = self.im[(p.0 as _, p.1 as _)].0;
                    self.colors[if right { 1 } else { self.active }] = Color32::from_rgb(r, g, b);
                    self.tool = "Brush";
                    return;
                }
                "Text" => {
                    self.focus_text = true;
                    self.text_backup = None;
                    self.dialog = "Text";
                    self.text.clear();
                    return;
                }
                "Fill" => {
                    self.mark();
                    flood(&mut self.im, p, ink(self.color));
                    return;
                }
                "Select" => {
                    if let Some(s @ (x, y, w, h)) = self.sel.take() {
                        if (x..x + w).contains(&(p.0 as u32)) && (y..y + h).contains(&(p.1 as u32))
                        {
                            self.sel = Some(s);
                            self.moving = Some((s, self.part()));
                            self.mark();
                        }
                    }
                }
                _ => self.mark(),
            }
            self.start = Some(p);
        }
        let Some(a) = self.start else { return };
        if !first && p == self.last {
            return;
        }
        let c = ink(self.color);
        match self.tool {
            "Select" => {
                if let Some(((x, y, w, h), piece)) = &self.moving {
                    let u = (*x as i32 + p.0 - a.0).clamp(0, (self.im.width() - w) as i32) as u32;
                    let v = (*y as i32 + p.1 - a.1).clamp(0, (self.im.height() - h) as i32) as u32;
                    self.im.clone_from(&self.undo.last().unwrap().0);
                    ops::replace(
                        &mut self.im,
                        &Img::from_pixel(*w, *h, ink(self.colors[1])),
                        *x as i64,
                        *y as i64,
                    );
                    ops::replace(&mut self.im, piece, u.into(), v.into());
                    self.sel = Some((u, v, *w, *h));
                } else {
                    self.sel = Some(area(a, p))
                }
            }
            "Pencil" => line(&mut self.im, self.last, p, 1, c),
            "Brush" => line(&mut self.im, self.last, p, self.width, c),
            "Eraser" => line(
                &mut self.im,
                self.last,
                p,
                self.width.max(6),
                ink(self.colors[1]),
            ),
            _ => {
                self.im.clone_from(&self.undo.last().unwrap().0);
                shape(&mut self.im, self.tool, a, p, self.width, c, self.fill)
            }
        }
        self.last = p;
        self.refresh = true;
    }
    fn popup(&mut self, ctx: &Context) {
        if self.dialog.is_empty() && self.msg.is_empty() {
            return;
        }
        let title = if self.msg.is_empty() {
            self.dialog
        } else {
            "ES-Paint"
        };
        if title == "Text" {
            self.text_window(ctx);
            return;
        }
        Window::new(title)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                match title {
                    "Edit colors" => self.chooser(ui),
                    "ES-Paint" => {
                        ui.label(&self.msg);
                        if ui.button("OK").clicked() {
                            self.msg.clear()
                        }
                        return;
                    }
                    "Save changes?" => {
                        ui.label("Save your drawing before continuing?");
                        ui.horizontal(|ui| {
                            let save = ui.button("Save").clicked();
                            let discard = ui.button("Discard").clicked();
                            if discard || (save && self.save(false)) {
                                self.dialog = "";
                                let dirty = self.dirty;
                                self.dirty = false;
                                self.action(self.pending);
                                if self.pending == "Open"
                                    && (!self.undo.is_empty() || !self.redo.is_empty())
                                {
                                    self.dirty = dirty
                                }
                            }
                        });
                    }
                    "Canvas size" => self.dimensions(ui),
                    _ => {}
                }
                if ui.button("Cancel").clicked() {
                    self.dialog = ""
                }
            });
    }
}
impl eframe::App for Paint {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested())
            && (self.dirty || self.inserted.is_some())
            && !self.closing
        {
            self.place();
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pending = "Quit";
            self.dialog = "Save changes?"
        }
        if self.closing {
            ctx.send_viewport_cmd(ViewportCommand::Close)
        }
        let enabled = self.dialog.is_empty() && self.msg.is_empty();
        if enabled && self.start.is_none() && !ctx.wants_keyboard_input() {
            let events = ctx.input(|i| i.events.clone());
            for e in events {
                match e {
                    Event::Copy => self.action("Copy"),
                    Event::Cut => self.action("Cut"),
                    Event::Paste(_) => self.action("Paste"),
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers: m,
                        ..
                    } => match key {
                        Key::Enter if self.inserted.is_some() => self.place(),
                        Key::Delete | Key::Backspace if self.inserted.is_some() => {
                            self.delete_object()
                        }
                        Key::Escape if self.inserted.is_some() => self.cancel_insert(),
                        Key::Escape => self.sel = None,
                        Key::Delete | Key::Backspace => self.erase(),
                        _ if m.command => self.action(match key {
                            Key::N => "New",
                            Key::O => "Open",
                            Key::S if m.shift => "Save As",
                            Key::S => "Save",
                            Key::Z if m.shift => "Redo",
                            Key::Z => "Undo",
                            Key::Y => "Redo",
                            Key::A => "Select All",
                            Key::I => "Invert",
                            Key::V => "Paste",
                            _ => "",
                        }),
                        _ => {}
                    },
                    _ => {}
                }
            }
        }
        TopBottomPanel::top("ribbon").show(ctx, |ui| {
            ui.add_enabled_ui(enabled && self.start.is_none(), |ui| self.ribbon(ui));
        });
        if self.tool != "Select" && self.dialog != "Text" {
            self.place()
        }
        let (w, h) = self.im.dimensions();
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.inserted.is_some() {
ui.label("Drag to move · Squares resize · Blue dot rotates · Enter places · Esc cancels");
}
else{ui.strong(self.tool);
                ui.separator();
                if ui.button(format!("{w} × {h} px")).on_hover_text("Canvas size").clicked() && enabled {self.action("Canvas size")} 
                if let Some((x, y)) = self.cursor {
                    ui.separator();
                    ui.label(format!("{x}, {y}"));
                }
                if let Some((_, _, w, h)) = self.sel {
                    ui.label(format!("Selection  {w} × {h}"));
                }
                if self.tool=="Select" && self.sel.is_none(){ui.weak("Click an image or text to edit it");}else if self.cursor.is_none() && self.sel.is_none(){
ui.weak(if cfg!(windows) {"Drop an image or press Ctrl+V to paste"} else {"Drop an image or press ⌘V to paste"});
}
}
ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("+").clicked() {
                        self.zoom = (self.zoom * 2.).min(16.)
                    }
                    if ui.button(format!("{:.0}%", self.zoom * 100.)).clicked() {
                        self.zoom = 1.
                    }
                    if ui.button("−").clicked() {
                        self.zoom = (self.zoom / 2.).max(0.05)
                    }
                });
            });
        });
        CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(119, 126, 130))
                    .inner_margin(0),
            )
            .show(ctx, |ui| {
                ui.scope(|ui| {
                    let (r, res) = self.viewport(ui);
                    let z = self.zoom;
                    let (pos, press, down, right) = ctx.input(|i| {
                        (
                            i.pointer.interact_pos(),
                            i.pointer.any_pressed(),
                            i.pointer.any_down(),
                            i.pointer.secondary_down(),
                        )
                    });
                    self.cursor = None;
                    let active = enabled && self.dialog.is_empty() && self.msg.is_empty();
                    if active && self.start.is_none() {
                        self.import_files(ctx, r);
                    }
                    if active
                        && press
                        && !right
                        && res.hovered()
                        && self.start.is_none()
                        && matches!(self.tool, "Select" | "Text")
                    {
                        if let Some(pos) = pos {
                            self.text_left = pos.x > ctx.screen_rect().center().x;
                            let v = (pos - r.min) / z;
                            let pt = (v.x as i32, v.y as i32);
                            if self.tool == "Select"
                                && self.inserted.is_none()
                                && !self.sel.is_some_and(|(x, y, w, h)| {
                                    (x..x + w).contains(&(pt.0 as u32))
                                        && (y..y + h).contains(&(pt.1 as u32))
                                })
                            {
                                self.pick_object(pt);
                            }
                        }
                    }
                    if active && self.inserted.is_some() {
                        self.interact_insert(
                            ui,
                            r,
                            res.hovered() || res.is_pointer_button_down_on(),
                        );
                    } else if active
                        && (res.hovered()
                            || self.start.is_some()
                            || res.is_pointer_button_down_on())
                    {
                        res.clone().on_hover_cursor(CursorIcon::Crosshair);
                        if let Some(p) = pos {
                            let v = (p - r.min) / z;
                            let pt = (
                                (v.x as i32).clamp(0, w as i32 - 1),
                                (v.y as i32).clamp(0, h as i32 - 1),
                            );
                            self.cursor = Some(pt);
                            if press || self.start.is_some() {
                                self.draw(pt, press && self.start.is_none(), right)
                            }
                        }
                    }
                    if active && res.double_clicked() && self.inserted.is_some() {
                        self.edit_text()
                    }
                    if !down {
                        if matches!(self.sel, Some((_, _, 1, 1))) && self.start.is_some() {
                            self.sel = None;
                        }
                        self.start = None;
                        self.moving = None
                    }
                    if self.refresh || self.tex.is_none() {
                        let pixels =
                            ColorImage::from_rgba_unmultiplied([w as _, h as _], self.im.as_raw());
                        let opt = TextureOptions::NEAREST;
                        if let Some(t) = &mut self.tex {
                            t.set(pixels, opt)
                        } else {
                            self.tex = Some(ctx.load_texture("drawing", pixels, opt))
                        }
                        self.refresh = false
                    }
                    let painter = ui.painter();
                    painter.rect_filled(
                        r.translate(vec2(2., 3.)),
                        0.,
                        Color32::from_black_alpha(55),
                    );
                    painter.rect_filled(r, 0., Color32::WHITE);
                    ribbon::bevel(painter, r.expand(1.), true);
                    painter.image(
                        self.tex.as_ref().unwrap().id(),
                        r,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                    self.preview_insert(ui, r);
                    if self.grid && z >= 5. {
                        let s = (1., Color32::from_black_alpha(45));
                        for i in 0..w {
                            painter.vline(r.left() + i as f32 * z, r.y_range(), s);
                        }
                        for i in 0..h {
                            painter.hline(r.x_range(), r.top() + i as f32 * z, s);
                        }
                    }
                    if let Some((x, y, w, h)) = self.sel {
                        let b = Rect::from_min_size(
                            r.min + vec2(x as _, y as _) * z,
                            vec2(w as _, h as _) * z,
                        );
                        painter.rect_stroke(b, 0., (3., Color32::WHITE), StrokeKind::Middle);
                        painter.rect_stroke(b, 0., (1., Color32::BLUE), StrokeKind::Middle);
                    }
                });
            });
        self.popup(ctx);
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "ES-Paint",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_icon(
                    eframe::icon_data::from_png_bytes(include_bytes!("../Icon.png"))
                        .expect("ES-Paint icon must be a valid PNG"),
                )
                .with_inner_size([1190., 795.])
                .with_min_inner_size([620., 400.]),
            ..Default::default()
        },
        Box::new(|cc| {
            cc.egui_ctx.set_visuals({
                let mut v = Visuals::dark();
                v.panel_fill = Color32::from_rgb(38, 42, 45);
                v
            });
            Ok(Box::new(Paint {
                im: blank(960, 600),
                fit_view: true,
                colors: [Color32::BLACK, Color32::WHITE],
                zoom: 1.,
                width: 4,
                tool: "Brush",
                size: 32.,
                ..Default::default()
            }))
        }),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fill_stays_inside() {
        let mut im = blank(40, 40);
        shape(
            &mut im,
            "Box",
            (5, 5),
            (35, 35),
            1,
            ink(Color32::BLACK),
            false,
        );
        flood(&mut im, (10, 10), ink(Color32::RED));
        assert_eq!(im[(34, 34)], ink(Color32::RED));
        assert_eq!(im[(3, 3)], ink(Color32::WHITE));
    }
    #[test]
    fn undo_redo_crop() {
        let mut p = Paint {
            im: blank(40, 40),
            sel: Some((4, 4, 12, 13)),
            ..Default::default()
        };
        p.action("Crop");
        assert_eq!(p.im.dimensions(), (12, 13));
        p.action("Undo");
        assert_eq!(p.im.dimensions(), (40, 40));
        p.action("Redo");
        assert_eq!(p.im.dimensions(), (12, 13));
    }
    #[test]
    fn image_roundtrip() {
        let mut p = Paint {
            im: blank(32, 32),
            ..Default::default()
        };
        lettering(&mut p.im, (0, 0), "ES", 20., ink(Color32::BLACK), true).unwrap();
        assert_ne!(p.im, blank(32, 32));
        for ext in ["png", "jpg", "bmp"] {
            let file = PathBuf::from(env!("OUT_DIR")).join(format!("test.{ext}"));
            p.path = Some(file.clone());
            assert!(p.save(false), "{}", p.msg);
            assert_eq!(image::open(file).unwrap().width(), 32);
        }
    }
}
