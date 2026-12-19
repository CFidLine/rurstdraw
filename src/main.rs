mod app;
mod canvas;
mod mcp;

use std::sync::{Arc, Mutex};

fn main() -> eframe::Result<()> {
    let canvas = Arc::new(Mutex::new(
        canvas::Canvas::new(800, 600, [255, 255, 255, 255]).expect("canvas"),
    ));

    // Mode sans fenêtre : uniquement le serveur MCP sur stdin/stdout.
    if std::env::args().any(|a| a == "--headless") {
        mcp::run(canvas, || {});
        return Ok(());
    }

    // Mode normal : fenêtre de dessin + serveur MCP sur stdin/stdout (thread séparé).
    let shared = canvas.clone();
    eframe::run_native(
        "Rust Draw",
        eframe::NativeOptions::default(),
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let c = shared.clone();
            std::thread::spawn(move || mcp::run(c, move || ctx.request_repaint()));
            Ok(Box::new(app::DrawApp::new(shared)))
        }),
    )
}
