use super::*;
use eframe::egui::ecolor::Hsva;
const SHAPES: [&str; 18] = [
    "Line",
    "Oval",
    "Box",
    "Triangle",
    "Right triangle",
    "Diamond",
    "Pentagon",
    "Hexagon",
    "Right",
    "Left",
    "Up",
    "Down",
    "Star",
    "Sparkle",
    "Burst",
    "Heart",
    "Callout",
    "Bolt",
];
const LIGHT: Color32 = Color32::from_rgb(230, 237, 243);
const BLUE: Color32 = Color32::from_rgb(118, 207, 255);
const FACE: Color32 = Color32::from_rgb(43, 47, 50);
pub fn outline(name: &str) -> Vec<[f32; 2]> {
    let pts = match name {
        "Line" => vec![(0, 0), (20, 20)],
        "Triangle" => vec![(10, 0), (20, 20), (0, 20)],
        "Right triangle" => vec![(0, 0), (20, 20), (0, 20)],
        "Diamond" => vec![(10, 0), (20, 10), (10, 20), (0, 10)],
        "Pentagon" => vec![(10, 0), (20, 8), (16, 20), (4, 20), (0, 8)],
        "Hexagon" => vec![(10, 0), (20, 5), (20, 15), (10, 20), (0, 15), (0, 5)],
        "Right" | "Left" | "Up" | "Down" => [
            (0, 6),
            (11, 6),
            (11, 0),
            (20, 10),
            (11, 20),
            (11, 14),
            (0, 14),
        ]
        .map(|(x, y)| match name {
            "Left" => (20 - x, y),
            "Up" => (y, 20 - x),
            "Down" => (y, x),
            _ => (x, y),
        })
        .to_vec(),
        "Heart" => vec![
            (10, 20),
            (1, 10),
            (0, 6),
            (1, 3),
            (4, 1),
            (7, 1),
            (10, 4),
            (13, 1),
            (16, 1),
            (19, 3),
            (20, 6),
            (19, 10),
        ],
        "Callout" => vec![
            (0, 0),
            (20, 0),
            (20, 15),
            (10, 15),
            (4, 20),
            (5, 15),
            (0, 15),
        ],
        "Bolt" => vec![(9, 0), (19, 0), (12, 8), (18, 8), (3, 20), (8, 11), (1, 11)],
        "Star" | "Sparkle" | "Burst" | "Oval" => {
            let n = match name {
                "Star" => 10,
                "Sparkle" => 8,
                "Burst" => 16,
                _ => 64,
            };
            return (0..n)
                .map(|i| {
                    let r = if i % 2 == 0 || name == "Oval" {
                        0.5
                    } else if name == "Burst" {
                        0.29
                    } else {
                        0.21
                    };
                    let (s, c) = (i as f32 * std::f32::consts::TAU / n as f32).sin_cos();
                    [0.5 + s * r, 0.5 - c * r]
                })
                .collect();
        }
        _ => vec![(0, 0), (20, 0), (20, 20), (0, 20)],
    };
    pts.into_iter()
        .map(|(x, y)| [x as f32 / 20., y as f32 / 20.])
        .collect()
}
pub fn bevel(p: &Painter, r: Rect, inset: bool) {
    let mut a = Color32::from_gray(93);
    let mut b = Color32::from_gray(18);
    if inset {
        std::mem::swap(&mut a, &mut b)
    }
    p.add(Shape::line(
        vec![r.left_bottom(), r.left_top(), r.right_top()],
        (1., a),
    ));
    p.add(Shape::line(
        vec![r.left_bottom(), r.right_bottom(), r.right_top()],
        (1., b),
    ));
}
fn symbol(ui: &mut Ui, name: &str, side: f32, on: bool) -> bool {
    let (r, res) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let p = ui.painter();
    let press = on || res.is_pointer_button_down_on();
    if press || res.hovered() {
        p.rect_filled(
            r,
            1.,
            if press {
                Color32::from_rgb(44, 81, 106)
            } else {
                Color32::from_gray(72)
            },
        );
        bevel(p, r, press);
    }
    let s = (side - 8.).min(24.);
    let at = |x: f32, y: f32| r.center() + vec2(x - 10., y - 10.) * (s / 20.);
    let path = |v: &[(i32, i32)], w: f32, c: Color32| {
        p.add(Shape::line(
            v.iter().map(|&(x, y)| at(x as _, y as _)).collect(),
            (w, c),
        ));
    };
    let stroke = |v: &[(i32, i32)]| path(v, 1.55, LIGHT);
    let rect = |x: f32, y: f32, a: f32, b: f32, c| {
        p.rect_filled(Rect::from_two_pos(at(x, y), at(a, b)), 0., c);
    };
    let gold = Color32::from_rgb(255, 201, 83);
    match name {
        "New" => {
            rect(3., 1., 17., 19., LIGHT);
            path(&[(12, 1), (12, 6), (17, 6)], 1.5, FACE)
        }
        "Open" => {
            stroke(&[(1, 16), (1, 3), (8, 3), (10, 6), (18, 6), (18, 9)]);
            p.add(Shape::convex_polygon(
                vec![at(4., 9.), at(20., 9.), at(17., 18.), at(1., 18.)],
                gold,
                Stroke::NONE,
            ));
        }
        "Save" => {
            rect(2., 1., 18., 19., BLUE);
            rect(6., 1., 15., 8., FACE);
            rect(5., 11., 15., 18., LIGHT);
            rect(12., 2., 14., 6., LIGHT)
        }
        "Undo" | "Redo" => {
            let f = |x| if name == "Undo" { x } else { 20 - x };
            stroke(&[(f(7), 2), (f(1), 8), (f(7), 14)]);
            stroke(&[(f(2), 8), (f(13), 8), (f(17), 10), (f(19), 14), (f(18), 18)])
        }
        "Select" => {
            for i in [1, 6, 11, 16] {
                for j in [1, 19] {
                    stroke(&[(i, j), (i + 3, j)]);
                    stroke(&[(j, i), (j, i + 3)])
                }
            }
        }
        "Crop" => {
            stroke(&[(4, 0), (4, 16), (20, 16)]);
            stroke(&[(0, 4), (16, 4), (16, 20)]);
            path(&[(7, 13), (20, 0)], 1., BLUE)
        }
        "Resize" => {
            stroke(&[(9, 3), (1, 3), (1, 19), (17, 19), (17, 11)]);
            path(&[(5, 15), (19, 1), (12, 1), (19, 1), (19, 8)], 1.8, BLUE)
        }
        "Rotate" => {
            stroke(&[
                (4, 9),
                (5, 5),
                (10, 2),
                (15, 3),
                (19, 8),
                (13, 8),
                (19, 8),
                (19, 2),
            ]);
            rect(3., 11., 12., 19., BLUE)
        }
        "Flip H" | "Flip V" => {
            let f = |x, y| if name == "Flip H" { (x, y) } else { (y, x) };
            stroke(&[f(8, 2), f(1, 18), f(8, 18), f(8, 2)]);
            path(&[f(12, 2), f(19, 18), f(12, 18), f(12, 2)], 1.5, BLUE)
        }
        "Pencil" => {
            path(&[(4, 16), (17, 3)], 5., gold);
            path(&[(15, 5), (18, 2)], 5., Color32::LIGHT_RED);
            stroke(&[(2, 15), (1, 19), (5, 18)])
        }
        "Brush" => {
            path(&[(8, 12), (18, 2)], 4., gold);
            path(&[(7, 13), (11, 9)], 5., LIGHT);
            p.circle_filled(at(5., 15.), s * 0.21, BLUE);
            path(&[(5, 16), (1, 19)], 2., BLUE)
        }
        "Eraser" => {
            path(
                &[(5, 15), (15, 5)],
                s * 0.48,
                Color32::from_rgb(255, 153, 178),
            );
            path(&[(4, 16), (8, 12)], s * 0.48, LIGHT);
            stroke(&[(9, 19), (20, 19)])
        }
        "Picker" => {
            stroke(&[(1, 19), (4, 12), (12, 4), (16, 8), (8, 16), (1, 19)]);
            path(&[(12, 8), (18, 2)], 5., BLUE);
            stroke(&[(9, 3), (17, 11)])
        }
        "Fill" => {
            stroke(&[(1, 10), (10, 1), (18, 9), (9, 18), (1, 10), (16, 10)]);
            path(&[(5, 2), (10, 8)], 2., gold);
            p.circle_filled(at(18., 16.), s * 0.12, BLUE);
        }
        "Text" => {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "A",
                FontId::proportional(s + 3.),
                LIGHT,
            );
        }
        "Zoom" => {
            p.circle_stroke(at(8., 8.), s * 0.31, (2., LIGHT));
            path(&[(13, 13), (19, 19)], 3., BLUE);
            stroke(&[(5, 8), (11, 8)]);
            stroke(&[(8, 5), (8, 11)])
        }
        "Paste" => {
            rect(2., 3., 15., 19., gold);
            rect(5., 1., 12., 5., LIGHT);
            rect(8., 8., 19., 19., LIGHT);
            path(&[(10, 12), (17, 12)], 1., FACE);
            path(&[(10, 15), (15, 15)], 1., FACE)
        }
        "Copy" => {
            stroke(&[(4, 15), (1, 15), (1, 1), (13, 1), (13, 4)]);
            rect(6., 6., 18., 19., LIGHT)
        }
        "Line" => stroke(&[(0, 0), (20, 20)]),
        "Cut" => {
            for i in [5., 15.] {
                p.circle_stroke(at(i, 16.), s * 0.15, (1.7, BLUE));
            }
            stroke(&[(7, 14), (17, 1)]);
            stroke(&[(13, 14), (3, 1)])
        }
        _ => {
            let points = outline(name)
                .iter()
                .map(|[x, y]| at(x * 20., y * 20.))
                .collect();
            p.add(Shape::closed_line(
                points,
                (1.45, if on { BLUE } else { LIGHT }),
            ));
        }
    }
    res.on_hover_text(if name == "Zoom" {
        "Zoom · right-click to zoom out"
    } else {
        name
    })
    .clicked()
}
fn group(ui: &mut Ui, title: &str, w: f32, f: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(w, 93.), Layout::top_down(Align::Center), |ui| {
        ui.allocate_ui_with_layout(vec2(w, 73.), Layout::top_down(Align::Center), |ui| {
            ui.set_min_height(73.);
            f(ui)
        });
        ui.label(
            RichText::new(title)
                .size(12.)
                .color(Color32::from_gray(205)),
        );
    });
    ui.separator();
}
fn wheel(ui: &mut Ui, side: f32, hsv: &mut Hsva) -> Response {
    let (r, res) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
    let radius = side / 2. - 2.;
    let center = r.center();
    if let Some(p) = res.interact_pointer_pos() {
        let v = (p - center) / radius;
        hsv.h = (v.angle() / std::f32::consts::TAU).rem_euclid(1.);
        hsv.s = v.length().min(1.);
        if hsv.v == 0. {
            hsv.v = 1.
        }
    }
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, Color32::WHITE);
    for i in 0..=120 {
        let h = i as f32 / 120.;
        mesh.colored_vertex(
            center + Vec2::angled(h * std::f32::consts::TAU) * radius,
            Hsva::new(h, 1., 1., 1.).into(),
        );
        if i > 0 {
            mesh.add_triangle(0, i, i + 1)
        }
    }
    ui.painter().add(mesh);
    if side > 50. {
        let pos = center + Vec2::angled(hsv.h * std::f32::consts::TAU) * radius * hsv.s;
        ui.painter().circle_stroke(pos, 6., (3., Color32::BLACK));
        ui.painter().circle_stroke(pos, 6., (1.5, Color32::WHITE));
    }
    res
}
impl Paint {
    fn edit_color(&mut self) {
        self.hsv = self.colors[self.active].into();
        self.dialog = "Edit colors";
    }
    pub fn chooser(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            wheel(ui, 238., &mut self.hsv);
            ui.vertical(|ui| {
                ui.set_width(155.);
                ui.label(if self.active == 0 {
                    "Foreground"
                } else {
                    "Background"
                });
                let (r, _) = ui.allocate_exact_size(vec2(150., 42.), Sense::hover());
                ui.painter().rect_filled(r, 2., Color32::from(self.hsv));
                ui.label("Brightness");
                ui.add(Slider::new(&mut self.hsv.v, 0.0..=1.0).show_value(false));
                let mut c = Color32::from(self.hsv).to_array();
                for (i, label) in ["Red", "Green", "Blue"].iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.add(DragValue::new(&mut c[i])).changed() {
                            self.hsv = Color32::from_rgb(c[0], c[1], c[2]).into();
                        }
                        ui.label(*label);
                    });
                }
                ui.monospace(format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]));
                if ui.button("  OK  ").clicked() {
                    let color = Color32::from(self.hsv);
                    self.colors[self.active] = color;
                    self.custom.rotate_right(1);
                    self.custom[0] = Some(color);
                    self.dialog = ""
                }
            });
        });
    }
    fn swatch(&mut self, ui: &mut Ui, color: Option<Color32>, side: f32, index: Option<usize>) {
        let (r, b) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
        let active = index == Some(self.active);
        ui.painter().circle(
            r.center(),
            side / 2. - 2.,
            color.unwrap_or(FACE),
            (
                if active { 2.5 } else { 1. },
                if active || b.hovered() {
                    BLUE
                } else {
                    Color32::from_gray(120)
                },
            ),
        );
        if active {
            ui.painter()
                .circle_stroke(r.center(), side / 2. - 4., (1., FACE));
        }
        if let Some(i) = index {
            if b.clicked() {
                self.active = i
            }
            if b.double_clicked() {
                self.edit_color()
            }
            b.on_hover_text(if i == 0 {
                "Color 1 · click to draw with it · double-click to edit"
            } else {
                "Color 2 · click to draw with it · double-click to edit"
            });
        } else if let Some(c) = color {
            if b.clicked() {
                self.colors[self.active] = c
            }
            if b.secondary_clicked() {
                self.colors[1] = c
            }
        } else if b.clicked() {
            self.edit_color()
        }
    }
    pub fn ribbon(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(4., 2.);
        ui.horizontal(|ui| {
            for (title, items) in [
                (
                    "File",
                    &[
                        "New",
                        "New slide",
                        "Open",
                        "Insert image",
                        "Save",
                        "Save As",
                        "Quit",
                    ][..],
                ),
                (
                    "Edit",
                    &[
                        "Undo",
                        "Redo",
                        "Cut",
                        "Copy",
                        "Paste",
                        "Select All",
                        "Clear",
                    ],
                ),
                ("View", &["Fit", "100%", "Pixel grid"]),
                (
                    "Image",
                    &[
                        "Canvas size",
                        "Crop",
                        "Rotate",
                        "Flip H",
                        "Flip V",
                        "Invert",
                    ],
                ),
                ("Colors", &["Edit colors", "Swap colors"]),
            ] {
                ui.menu_button(title, |ui| {
                    for &a in items {
                        if ui.button(a).clicked() {
                            ui.close_menu();
                            match a {
                                "Fit" => self.fit_view = true,
                                "100%" => self.zoom = 1.,
                                "Pixel grid" => self.grid = !self.grid,
                                "Edit colors" => self.edit_color(),
                                "Swap colors" => self.colors.swap(0, 1),
                                _ => self.action(a),
                            }
                        }
                    }
                });
            }
            ui.separator();
            for a in ["New", "Open", "Save", "Undo", "Redo"] {
                if symbol(ui, a, 25., false) {
                    self.action(a)
                }
            }
            ui.separator();
            self.placement_bar(ui);
            if self.inserted.is_none() && ui.button("Canvas size…").clicked() {
                self.action("Canvas size")
            }
            ui.separator();
            ui.strong(
                self.path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or("Untitled"),
            );
            if self.dirty {
                ui.label("•");
            }
        });
        ui.separator();
        ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(2., 1.);
                for (title, tools) in [
                    ("Clipboard", &["Paste", "Cut", "Copy"][..]),
                    (
                        "Image",
                        &["Select", "Crop", "Resize", "Rotate", "Flip H", "Flip V"],
                    ),
                    (
                        "Tools",
                        &["Pencil", "Fill", "Text", "Eraser", "Picker", "Zoom"],
                    ),
                ] {
                    group(
                        ui,
                        title,
                        if title == "Clipboard" { 80. } else { 100. },
                        |ui| {
                            if title == "Clipboard" {
                                if symbol(ui, "Paste", 36., false) {
                                    self.action("Paste")
                                }
                            }
                            for row in tools[if title == "Clipboard" { 1 } else { 0 }..].chunks(3) {
                                ui.horizontal(|ui| {
                                    if title == "Clipboard" {
                                        ui.add_space(5.)
                                    }
                                    for &a in row {
                                        if symbol(ui, a, 32., self.tool == a) {
                                            if title == "Tools" || a == "Select" {
                                                self.tool = a;
                                                self.sel = None
                                            } else {
                                                self.action(a)
                                            }
                                        }
                                    }
                                });
                            }
                        },
                    );
                }
                group(ui, "Brush", 60., |ui| {
                    if symbol(ui, "Brush", 39., self.tool == "Brush") {
                        self.tool = "Brush";
                        self.sel = None
                    }
                    ui.add(DragValue::new(&mut self.width).range(1..=100).suffix(" px"))
                        .on_hover_text("Stroke width • drag to adjust");
                });
                group(ui, "Shapes", 148., |ui| {
                    for row in SHAPES.chunks(6) {
                        ui.horizontal(|ui| {
                            for &a in row {
                                if symbol(ui, a, 22., self.tool == a) {
                                    self.tool = a;
                                    self.sel = None
                                }
                            }
                        });
                    }
                });
                group(ui, "Style", 70., |ui| {
                    ui.add_space(7.);
                    ui.checkbox(&mut self.fill, "Solid");
                    ui.add_space(6.);
                    ui.checkbox(&mut self.grid, "Grid")
                        .on_hover_text("Pixel grid at 500% and above");
                });
                group(ui, "Colors", 320., |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            for i in 0..2 {
                                self.swatch(ui, Some(self.colors[i]), 34., Some(i))
                            }
                        });
                        ui.vertical(|ui| {
                            for row in [
                                [
                                    0, 0x777777, 0x7f0000, 0xed1c24, 0xff7f27, 0xffdc00, 0x20af47,
                                    0x00a2e8, 0x3549bf, 0x8936a3,
                                ],
                                [
                                    0xffffff, 0xc3c3c3, 0xb97a57, 0xffaec9, 0xffc90e, 0xfff497,
                                    0xa2e349, 0x99d9ea, 0x839adf, 0xc8bfe7,
                                ],
                            ] {
                                ui.horizontal(|ui| {
                                    for v in row {
                                        self.swatch(
                                            ui,
                                            Some(Color32::from_rgb(
                                                (v >> 16) as _,
                                                (v >> 8) as _,
                                                v as _,
                                            )),
                                            21.,
                                            None,
                                        )
                                    }
                                });
                            }
                            ui.horizontal(|ui| {
                                for c in self.custom {
                                    self.swatch(ui, c, 21., None)
                                }
                            });
                        });
                        if wheel(ui, 36., &mut Hsva::default())
                            .on_hover_text("Edit colors")
                            .clicked()
                        {
                            self.edit_color()
                        }
                    });
                });
            });
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shape_gallery() {
        for name in SHAPES {
            for fill in [true, false] {
                let mut i = blank(60, 60);
                shape(&mut i, name, (55, 54), (4, 3), 1, ink(Color32::BLACK), fill);
                assert!(i.pixels().any(|p| *p == ink(Color32::BLACK)), "{name}");
                assert_eq!(i[(0, 0)], ink(Color32::WHITE));
            }
        }
    }
    #[test]
    fn wheel_input() {
        let ctx = Context::default();
        let mut hsv = Hsva::new(0., 0., 0., 1.);
        let mut pt = Pos2::ZERO;
        for i in 0..2 {
            let mut input = RawInput::default();
            if i == 1 {
                input.events = vec![
                    Event::PointerMoved(pt),
                    Event::PointerButton {
                        pos: pt,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    },
                ];
            }
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let r = wheel(ui, 238., &mut hsv);
                    pt = r.rect.center() + vec2(100., 0.);
                });
            });
        }
        assert!(hsv.s > 0.8 && hsv.v == 1. && hsv.h < 0.01);
    }
}
