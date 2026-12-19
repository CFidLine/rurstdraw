//! Serveur MCP minimal (JSON-RPC 2.0, un message JSON par ligne sur stdin/stdout).
use crate::canvas::{parse_color, Canvas, Style};
use base64::Engine;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex};

pub fn run<F: Fn()>(canvas: Arc<Mutex<Canvas>>, repaint: F) {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                send(&mut out, json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":e.to_string()}}));
                continue;
            }
        };
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let Some(id) = msg.get("id").cloned() else { continue }; // notification
        if method.is_empty() {
            continue;
        }
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let result: Result<Value, (i32, String)> = match method {
            "initialize" => Ok(json!({
                "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or("2025-06-18"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "rust-draw", "version": "0.1.0"},
                "instructions": "Logiciel de dessin. Origine (0,0) en haut à gauche, y vers le bas. Couleurs : #rrggbb[aa] ou nom. Appelle get_image pour voir le résultat."
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools()})),
            "tools/call" => {
                let r = handle_call(&canvas, &params);
                repaint();
                Ok(r)
            }
            _ => Err((-32601, format!("Méthode inconnue : {method}"))),
        };
        let resp = match result {
            Ok(r) => json!({"jsonrpc":"2.0","id":id,"result":r}),
            Err((code, m)) => json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":m}}),
        };
        send(&mut out, resp);
    }
}

fn send(out: &mut std::io::Stdout, v: Value) {
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

fn handle_call(canvas: &Mutex<Canvas>, params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    match call_tool(canvas, name, &args) {
        Ok(content) => json!({"content": content, "isError": false}),
        Err(e) => json!({"content": [{"type":"text","text": e}], "isError": true}),
    }
}

// ---------- helpers d'arguments ----------
fn num(a: &Value, k: &str) -> Result<f32, String> {
    a.get(k).and_then(Value::as_f64).map(|v| v as f32).ok_or(format!("Paramètre numérique manquant : '{k}'"))
}
fn num_or(a: &Value, k: &str, d: f32) -> f32 {
    a.get(k).and_then(Value::as_f64).map(|v| v as f32).unwrap_or(d)
}
fn color_or(a: &Value, k: &str, d: &str) -> Result<[u8; 4], String> {
    parse_color(a.get(k).and_then(Value::as_str).unwrap_or(d))
}
fn style(a: &Value) -> Result<Style, String> {
    let fill = a.get("fill").and_then(Value::as_str).map(parse_color).transpose()?;
    let mut stroke = a.get("stroke").and_then(Value::as_str).map(parse_color).transpose()?;
    if fill.is_none() && stroke.is_none() {
        stroke = Some([0, 0, 0, 255]);
    }
    Ok(Style { fill, stroke, width: num_or(a, "stroke_width", 2.0) })
}
fn points(a: &Value) -> Result<Vec<(f32, f32)>, String> {
    let arr = a.get("points").and_then(Value::as_array).ok_or("Paramètre 'points' manquant")?;
    arr.iter()
        .map(|p| {
            let p = p.as_array().filter(|p| p.len() == 2).ok_or("Chaque point doit être [x, y]")?;
            Ok((p[0].as_f64().ok_or("x invalide")? as f32, p[1].as_f64().ok_or("y invalide")? as f32))
        })
        .collect()
}

fn call_tool(canvas: &Mutex<Canvas>, name: &str, a: &Value) -> Result<Vec<Value>, String> {
    let mut c = canvas.lock().unwrap_or_else(|e| e.into_inner());
    let text = |s: String| vec![json!({"type":"text","text":s})];
    match name {
        "new_canvas" => {
            let w = num_or(a, "width", 800.0) as u32;
            let h = num_or(a, "height", 600.0) as u32;
            *c = Canvas::new(w, h, color_or(a, "background", "#ffffff")?)?;
            Ok(text(format!("Canvas {w}x{h} créé")))
        }
        "clear" => {
            c.clear();
            Ok(text("Canvas effacé".into()))
        }
        "draw_line" => {
            let col = color_or(a, "color", "#000000")?;
            c.line((num(a, "x1")?, num(a, "y1")?), (num(a, "x2")?, num(a, "y2")?), col, num_or(a, "width", 2.0));
            Ok(text("Ligne tracée".into()))
        }
        "draw_rect" => {
            let st = style(a)?;
            c.rect(num(a, "x")?, num(a, "y")?, num(a, "width")?, num(a, "height")?, &st)?;
            Ok(text("Rectangle tracé".into()))
        }
        "draw_circle" => {
            let st = style(a)?;
            let r = num(a, "radius")?;
            c.ellipse(num(a, "cx")?, num(a, "cy")?, r, r, &st)?;
            Ok(text("Cercle tracé".into()))
        }
        "draw_ellipse" => {
            let st = style(a)?;
            c.ellipse(num(a, "cx")?, num(a, "cy")?, num(a, "rx")?, num(a, "ry")?, &st)?;
            Ok(text("Ellipse tracée".into()))
        }
        "draw_polyline" => {
            let st = style(a)?;
            let closed = a.get("closed").and_then(Value::as_bool).unwrap_or(false);
            c.polyline(&points(a)?, closed, &st)?;
            Ok(text("Tracé effectué".into()))
        }
        "get_image" => {
            let b64 = base64::engine::general_purpose::STANDARD.encode(c.png()?);
            Ok(vec![
                json!({"type":"text","text": format!("Canvas {}x{}", c.pixmap.width(), c.pixmap.height())}),
                json!({"type":"image","data": b64,"mimeType":"image/png"}),
            ])
        }
        "save_png" => {
            let path = a.get("path").and_then(Value::as_str).ok_or("Paramètre 'path' manquant")?;
            std::fs::write(path, c.png()?).map_err(|e| e.to_string())?;
            Ok(text(format!("Image enregistrée dans {path}")))
        }
        _ => Err(format!("Outil inconnu : {name}")),
    }
}

// ---------- déclaration des outils ----------
fn tool(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({"name": name, "description": desc,
           "inputSchema": {"type":"object","properties":props,"required":required}})
}

fn tools() -> Vec<Value> {
    let n = |d: &str| json!({"type":"number","description":d});
    let col = |d: &str| json!({"type":"string","description":d});
    let shape = |mut p: Value| {
        p["fill"] = col("Couleur de remplissage (optionnel)");
        p["stroke"] = col("Couleur du contour (optionnel, noir par défaut si pas de fill)");
        p["stroke_width"] = n("Épaisseur du contour (défaut 2)");
        p
    };
    vec![
        tool("new_canvas", "Crée un nouveau canvas (remplace l'ancien).",
            json!({"width":n("Largeur px (défaut 800)"),"height":n("Hauteur px (défaut 600)"),"background":col("Couleur de fond (défaut blanc)")}), &[]),
        tool("clear", "Efface le canvas avec la couleur de fond.", json!({}), &[]),
        tool("draw_line", "Trace une ligne.",
            json!({"x1":n("x départ"),"y1":n("y départ"),"x2":n("x arrivée"),"y2":n("y arrivée"),"color":col("Couleur"),"width":n("Épaisseur")}),
            &["x1","y1","x2","y2"]),
        tool("draw_rect", "Dessine un rectangle (x,y = coin haut-gauche).",
            shape(json!({"x":n("x"),"y":n("y"),"width":n("largeur"),"height":n("hauteur")})), &["x","y","width","height"]),
        tool("draw_circle", "Dessine un cercle.",
            shape(json!({"cx":n("centre x"),"cy":n("centre y"),"radius":n("rayon")})), &["cx","cy","radius"]),
        tool("draw_ellipse", "Dessine une ellipse.",
            shape(json!({"cx":n("centre x"),"cy":n("centre y"),"rx":n("rayon x"),"ry":n("rayon y")})), &["cx","cy","rx","ry"]),
        tool("draw_polyline", "Trace une suite de segments ou un polygone (closed=true).",
            shape(json!({"points":{"type":"array","items":{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2},"description":"[[x,y],...]"},
                         "closed":{"type":"boolean","description":"Fermer la forme"}})), &["points"]),
        tool("get_image", "Retourne le canvas actuel en image PNG.", json!({}), &[]),
        tool("save_png", "Enregistre le canvas dans un fichier PNG.", json!({"path":col("Chemin du fichier")}), &["path"]),
    ]
}
