use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

pub const MAX_SIZE: u32 = 4096;

/// Style d'une forme : remplissage et/ou contour.
pub struct Style {
    pub fill: Option<[u8; 4]>,
    pub stroke: Option<[u8; 4]>,
    pub width: f32,
}

pub struct Canvas {
    pub pixmap: Pixmap,
    pub bg: [u8; 4],
    /// Incrémenté à chaque modification (la fenêtre s'en sert pour se rafraîchir).
    pub version: u64,
}

pub fn parse_color(s: &str) -> Result<[u8; 4], String> {
    let s = s.trim();
    let named = match s.to_lowercase().as_str() {
        "black" | "noir" => Some("000000"),
        "white" | "blanc" => Some("ffffff"),
        "red" | "rouge" => Some("ff0000"),
        "green" | "vert" => Some("00aa00"),
        "blue" | "bleu" => Some("0000ff"),
        "yellow" | "jaune" => Some("ffff00"),
        "orange" => Some("ff8800"),
        "purple" | "violet" => Some("8800cc"),
        "pink" | "rose" => Some("ff66aa"),
        "gray" | "grey" | "gris" => Some("888888"),
        "brown" | "marron" => Some("8b4513"),
        "cyan" => Some("00ffff"),
        "transparent" => Some("00000000"),
        _ => None,
    };
    let hex = named.unwrap_or_else(|| s.trim_start_matches('#'));
    let hex: String = if hex.len() == 3 {
        hex.chars().flat_map(|c| [c, c]).collect()
    } else {
        hex.to_string()
    };
    if hex.len() != 6 && hex.len() != 8 {
        return Err(format!("Couleur invalide : '{s}' (attendu #rrggbb, #rrggbbaa ou un nom)"));
    }
    let p = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| format!("Couleur invalide : '{s}'"))
    };
    Ok([p(0)?, p(2)?, p(4)?, if hex.len() == 8 { p(6)? } else { 255 }])
}

fn paint(c: [u8; 4]) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = true;
    p
}

impl Canvas {
    pub fn new(w: u32, h: u32, bg: [u8; 4]) -> Result<Self, String> {
        if w == 0 || h == 0 || w > MAX_SIZE || h > MAX_SIZE {
            return Err(format!("Taille invalide (1..={MAX_SIZE})"));
        }
        let mut pixmap = Pixmap::new(w, h).ok_or("Impossible de créer le canvas")?;
        pixmap.fill(Color::from_rgba8(bg[0], bg[1], bg[2], bg[3]));
        Ok(Self { pixmap, bg, version: 1 })
    }

    pub fn clear(&mut self) {
        let b = self.bg;
        self.pixmap.fill(Color::from_rgba8(b[0], b[1], b[2], b[3]));
        self.version += 1;
    }

    pub fn draw_path(&mut self, path: &Path, st: &Style) {
        if let Some(f) = st.fill {
            self.pixmap
                .fill_path(path, &paint(f), FillRule::Winding, Transform::identity(), None);
        }
        if let Some(s) = st.stroke {
            let stroke = Stroke {
                width: st.width.max(0.1),
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            self.pixmap
                .stroke_path(path, &paint(s), &stroke, Transform::identity(), None);
        }
        self.version += 1;
    }

    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), color: [u8; 4], width: f32) {
        let mut pb = PathBuilder::new();
        pb.move_to(a.0, a.1);
        // un segment de longueur nulle ne se dessine pas : on décale légèrement
        pb.line_to(b.0 + 0.01, b.1);
        if let Some(path) = pb.finish() {
            self.draw_path(&path, &Style { fill: None, stroke: Some(color), width });
        }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, st: &Style) -> Result<(), String> {
        let (x, w) = if w < 0.0 { (x + w, -w) } else { (x, w) };
        let (y, h) = if h < 0.0 { (y + h, -h) } else { (y, h) };
        let r = Rect::from_xywh(x, y, w.max(0.01), h.max(0.01)).ok_or("Rectangle invalide")?;
        self.draw_path(&PathBuilder::from_rect(r), st);
        Ok(())
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, st: &Style) -> Result<(), String> {
        let r = Rect::from_xywh(cx - rx.abs(), cy - ry.abs(), (rx.abs() * 2.0).max(0.01), (ry.abs() * 2.0).max(0.01))
            .ok_or("Ellipse invalide")?;
        let path = PathBuilder::from_oval(r).ok_or("Ellipse invalide")?;
        self.draw_path(&path, st);
        Ok(())
    }

    pub fn polyline(&mut self, pts: &[(f32, f32)], closed: bool, st: &Style) -> Result<(), String> {
        if pts.len() < 2 {
            return Err("Il faut au moins 2 points".into());
        }
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        for p in &pts[1..] {
            pb.line_to(p.0, p.1);
        }
        if closed {
            pb.close();
        }
        let path = pb.finish().ok_or("Tracé invalide")?;
        self.draw_path(&path, st);
        Ok(())
    }

    pub fn png(&self) -> Result<Vec<u8>, String> {
        self.pixmap.encode_png().map_err(|e| e.to_string())
    }
}
