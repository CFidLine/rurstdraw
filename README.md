# Rust Draw

Logiciel de dessin (fenêtre egui + moteur tiny-skia) avec un serveur MCP intégré :
une IA peut dessiner sur le même canvas que toi, en direct.

## Lancer
    cargo run --release              # fenêtre + MCP sur stdin/stdout
    cargo run --release -- --headless  # MCP seul, sans fenêtre

Sous Linux, il faut les libs graphiques (ex. `libxkbcommon-dev libwayland-dev libx11-dev`).

## Brancher à un client MCP (Claude Desktop, Claude Code…)
    {
      "mcpServers": {
        "rust-draw": { "command": "/chemin/vers/target/release/rust-draw" }
      }
    }
Claude Code : `claude mcp add rust-draw -- /chemin/vers/target/release/rust-draw`

## Outils MCP
new_canvas, clear, draw_line, draw_rect, draw_circle, draw_ellipse,
draw_polyline (polygone avec closed=true), get_image (PNG), save_png.
Origine (0,0) en haut à gauche. Couleurs : #rrggbb[aa] ou nom (red, rouge…).

## Test rapide sans client
    printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
      '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"draw_circle","arguments":{"cx":400,"cy":300,"radius":100,"fill":"#ff0000"}}}' \
      '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"save_png","arguments":{"path":"out.png"}}}' \
      | cargo run --release -- --headless
