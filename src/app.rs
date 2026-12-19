use crate::canvas::Canvas;
use eframe::egui::{self, Color32, ColorImage, Pos2, Sense, TextureHandle, TextureOptions};
use std::sync::{Arc, Mutex};

pub struct DrawApp {
    canvas: Arc<Mutex<Canvas>>,
    tex: Option<TextureHandle>,
    seen: u64,
    color: Color32,
    width: f32,
    eraser: bool,
    last: Option<Pos2>,
}

impl DrawApp {
    pub fn new(canvas: Arc<Mutex<Canvas>>) -> Self {
        Self { canvas, tex: None, seen: 0, color: Color32::BLACK, width: 4.0, eraser: false, last: None }
    }
}

impl eframe::App for DrawApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.color_edit_button_srgba(&mut self.color);
                ui.add(egui::Slider::new(&mut self.width, 1.0..=60.0).text("Taille"));
                ui.checkbox(&mut self.eraser, "Gomme");
                if ui.button("Effacer").clicked() {
                    self.canvas.lock().unwrap_or_else(|e| e.into_inner()).clear();
                }
                if ui.button("Exporter PNG").clicked() {
                    let c = self.canvas.lock().unwrap_or_else(|e| e.into_inner());
                    if let Ok(png) = c.png() {
                        let _ = std::fs::write("dessin.png", png);
                    }
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::both().show(ui, |ui| {
                // Récupère l'image si le canvas a changé (dessin de l'IA ou de la souris)
                let (w, h, version, img) = {
                    let c = self.canvas.lock().unwrap_or_else(|e| e.into_inner());
                    let (w, h) = (c.pixmap.width() as usize, c.pixmap.height() as usize);
                    let img = (c.version != self.seen || self.tex.is_none())
                        .then(|| ColorImage::from_rgba_premultiplied([w, h], c.pixmap.data()));
                    (w, h, c.version, img)
                };
                if let Some(img) = img {
                    let opts = TextureOptions::NEAREST;
                    match &mut self.tex {
                        Some(t) => t.set(img, opts),
                        None => self.tex = Some(ctx.load_texture("canvas", img, opts)),
                    }
                    self.seen = version;
                }
                let Some(tex) = &self.tex else { return };

                let (rect, resp) = ui.allocate_exact_size(egui::vec2(w as f32, h as f32), Sense::drag());
                ui.painter().image(
                    tex.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );

                if resp.dragged() || resp.drag_started() {
                    if let Some(p) = resp.interact_pointer_pos() {
                        let p = p - rect.min;
                        let p = Pos2::new(p.x, p.y);
                        let prev = self.last.unwrap_or(p);
                        let mut c = self.canvas.lock().unwrap_or_else(|e| e.into_inner());
                        let col = if self.eraser { c.bg } else { self.color.to_srgba_unmultiplied() };
                        c.line((prev.x, prev.y), (p.x, p.y), col, self.width);
                        self.last = Some(p);
                    }
                }
                if resp.drag_stopped() {
                    self.last = None;
                }
            });
        });
    }
}
