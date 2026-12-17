use super::*;
const BAR: f32 = 16.;
const BORDER: f32 = 12.;
fn rail(ui: &mut Ui, track: Rect, axis: usize, travel: f32, offset: &mut f32) {
    let r = ui.interact(
        track,
        ui.id().with(("scroll", axis)),
        Sense::click_and_drag(),
    );
    let len = track.size()[axis];
    let thumb = (len * len / (len + travel)).clamp(24f32.min(len), len);
    let room = len - thumb;
    let p = ui.painter();
    p.rect_filled(track, 0., Color32::from_gray(43));
    if room < 0.1 {
        return;
    }
    let mut handle = track.shrink(2.);
    handle.min[axis] = track.min[axis] + room * *offset / travel + 2.;
    handle.max[axis] = handle.min[axis] + thumb - 4.;
    if let Some(pos) = r.interact_pointer_pos() {
        if r.clicked() || r.drag_started() {
            let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            if !handle.expand(2.).contains(start) {
                *offset =
                    ((start[axis] - track.min[axis] - thumb / 2.) / room).clamp(0., 1.) * travel;
            }
        }
        if r.dragged() {
            *offset = (*offset + r.drag_delta()[axis] * travel / room).clamp(0., travel)
        }
        ui.ctx().request_repaint();
    }
    let color = if r.hovered() || r.dragged() {
        Color32::from_rgb(112, 199, 247)
    } else {
        Color32::from_gray(167)
    };
    p.rect_filled(handle, 4., color);
    for n in [-3., 0., 3.] {
        let (v, d) = if axis == 0 {
            (vec2(n, 0.), vec2(0., 3.))
        } else {
            (vec2(0., n), vec2(3., 0.))
        };
        p.line_segment(
            [handle.center() + v - d, handle.center() + v + d],
            (1., Color32::from_gray(78)),
        );
    }
}
impl Paint {
    pub fn viewport(&mut self, ui: &mut Ui) -> (Rect, Response) {
        let outer = ui.available_rect_before_wrap();
        let view = Rect::from_min_max(outer.min + vec2(BAR, 0.), outer.max - vec2(0., BAR));
        let image = vec2(self.im.width() as _, self.im.height() as _);
        let available = (view.size() - Vec2::splat(2. * BORDER)).max(Vec2::splat(1.));
        if self.fit_view {
            self.zoom = (available.x / image.x)
                .min(available.y / image.y)
                .clamp(0.01, 1.);
            self.pan = Vec2::ZERO;
            self.fit_view = false;
        }
        let size = image * self.zoom;
        // Leave enough workspace to pan even when a drawing fits the window.
        let extra = (available - size).max(Vec2::ZERO) * 0.5;
        let margin = extra + available * 0.12;
        let travel = (size - available) + margin * 2.;
        if ui.rect_contains_pointer(view) && self.start.is_none() && self.dialog.is_empty() {
            self.pan -= ui.input(|i| i.smooth_scroll_delta);
        }
        // Pan is measured from the center of the visible workspace.
        let mut offset = (self.pan + travel * 0.5).clamp(Vec2::ZERO, travel);
        rail(
            ui,
            Rect::from_min_max(view.left_bottom(), outer.max),
            0,
            travel.x,
            &mut offset.x,
        );
        rail(
            ui,
            Rect::from_min_max(outer.min, view.left_bottom()),
            1,
            travel.y,
            &mut offset.y,
        );
        self.pan = offset - travel * 0.5;
        ui.set_clip_rect(view.intersect(ui.clip_rect()));
        let canvas = Rect::from_center_size(view.center() - self.pan.round(), size);
        let response = ui.interact(
            canvas.intersect(view),
            ui.id().with("drawing"),
            Sense::click_and_drag(),
        );
        (canvas, response)
    }
    pub fn dimensions(&mut self, ui: &mut Ui) {
        ui.set_min_width(356.);
        ui.label("Presets");
        Grid::new("sizes")
            .num_columns(2)
            .spacing([8., 5.])
            .show(ui, |ui| {
                for (index, (label, dims)) in [
                    ("Landscape  1920 × 1080", [1920, 1080]),
                    ("Vertical  1080 × 1920", [1080, 1920]),
                    ("Portrait  1080 × 1350", [1080, 1350]),
                    ("Square  1080 × 1080", [1080, 1080]),
                    ("HD  1280 × 720", [1280, 720]),
                    ("Standard  1024 × 768", [1024, 768]),
                    ("4K  3840 × 2160", [3840, 2160]),
                    ("Default  960 × 600", [960, 600]),
                ]
                .into_iter()
                .enumerate()
                {
                    if ui
                        .add_sized([174., 28.], Button::new(label).selected(self.dims == dims))
                        .clicked()
                    {
                        self.dims = dims;
                        self.lock = false;
                    }
                    if index % 2 == 1 {
                        ui.end_row()
                    }
                }
            });
        ui.separator();
        ui.label("Custom size in pixels");
        ui.horizontal(|ui| {
            for i in 0..2 {
                ui.label(["Width", "Height"][i]);
                let old = self.dims;
                if ui
                    .add_sized(
                        [76., 26.],
                        DragValue::new(&mut self.dims[i]).range(1..=8192),
                    )
                    .changed()
                    && self.lock
                {
                    self.dims[1 - i] = ((old[1 - i] as f32 * self.dims[i] as f32 / old[i] as f32)
                        .round() as u32)
                        .clamp(1, 8192);
                }
            }
            if ui
                .button("Swap")
                .on_hover_text("Exchange width and height")
                .clicked()
            {
                self.dims.swap(0, 1)
            }
        });
        ui.weak("Click a number to type a value from 1 to 8192.");
        ui.checkbox(&mut self.lock, "Lock aspect ratio");
        ui.checkbox(&mut self.scale, "Scale artwork to the new dimensions");
        if self.scale {
            ui.weak("A different aspect ratio will stretch the artwork.");
        } else if self.im.width() > self.dims[0] || self.im.height() > self.dims[1] {
            ui.colored_label(Color32::GOLD, "The smaller canvas will crop the artwork.");
        } else {
            ui.weak("Extra space is added on the right and bottom.");
        }
        if ui.button("Apply size").clicked() {
            self.mark();
            self.scene = Default::default();
            let [w, h] = self.dims;
            self.im = if self.scale {
                ops::resize(&self.im, w, h, ops::FilterType::Lanczos3)
            } else {
                let mut im = blank(w, h);
                ops::replace(&mut im, &self.im, 0, 0);
                im
            };
            self.sel = None;
            self.fit_view = true;
            self.dialog = "";
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rails_move_canvas() {
        for axis in 0..2 {
            let ctx = Context::default();
            let mut app = Paint {
                im: blank(960, 600),
                zoom: 1.,
                ..Default::default()
            };
            let mut start = Pos2::ZERO;
            for step in 0..4 {
                let mut input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 400.))),
                    ..Default::default()
                };
                if step > 0 {
                    let mut pos = start;
                    if step >= 2 {
                        pos[axis] += 45.;
                    }
                    input.events.push(Event::PointerMoved(pos));
                    if step == 1 || step == 3 {
                        input.events.push(Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed: step == 1,
                            modifiers: Modifiers::NONE,
                        });
                    }
                }
                let _ = ctx.run(input, |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        start = if axis == 0 {
                            pos2(308., 392.)
                        } else {
                            pos2(8., 192.)
                        };
                        app.viewport(ui);
                    });
                });
            }
            assert!(app.pan[axis] > 30., "{axis} {:?}", app.pan);
            assert_eq!(app.pan[1 - axis], 0.);
        }
    }
    #[test]
    fn fresh_documents_reset_pan_and_center() {
        let ctx = Context::default();
        let mut app = Paint::default();
        for action in ["New", "New slide"] {
            for window in [vec2(1200., 800.), vec2(620., 400.)] {
                app.pan = vec2(111., -48.);
                app.zoom = 4.;
                app.action(action);
                let _ = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, window)),
                        ..Default::default()
                    },
                    |ctx| {
                        CentralPanel::default().show(ctx, |ui| {
                            let (canvas, _) = app.viewport(ui);
                            assert!(ui.clip_rect().contains_rect(canvas));
                            assert!(canvas.center().distance(ui.clip_rect().center()) < 0.01);
                        });
                    },
                );
                assert_eq!(app.pan, Vec2::ZERO);
            }
        }
    }
    #[test]
    fn fit_orientations() {
        for (w, h) in [(1080, 1920), (1920, 1080), (1080, 1080)] {
            let mut app = Paint {
                im: blank(w, h),
                zoom: 2.,
                fit_view: true,
                ..Default::default()
            };
            let ctx = Context::default();
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800., 600.))),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        let (canvas, _) = app.viewport(ui);
                        assert!(ui.clip_rect().contains_rect(canvas));
                        assert!(ui.clip_rect().center().distance(canvas.center()) < 0.01);
                    });
                },
            );
            app.action("Canvas size");
            assert_eq!(app.dims, [w, h]);
            assert_eq!(app.dialog, "Canvas size");
        }
    }
}
