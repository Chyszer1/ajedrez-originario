# Ajedrez Originario — Mapuche vs Rapa Nui

Juego de ajedrez 2D en **Rust** y **Bevy**, diseñado con arquitectura modular para escalar a 3D a futuro sin reescribir la lógica ni la IA, con piezas ilustradas inspiradas en pueblos originarios de Chile (**Mapuche** vs **Rapa Nui**).

## Características
- **Reglas completas de ajedrez** (`crates/chess_core` sobre `shakmaty`): movimientos legales, enroque, captura al paso, promoción de peón, jaque, jaque mate, ahogado, regla de 50 jugadas y triple repetición.
- **Modos de juego:**
  - **2 Jugadores Local** (en el mismo PC).
  - **1 Jugador vs IA** (Minimax con poda alfa-beta en niveles **Básico** y **Medio**, ejecutado en hilo asíncrono).
- **Arte visual:** 12 sprites PNG transparentes generados con Canva MCP (madera tallada Mapuche vs piedra volcánica Rapa Nui), embebidos directamente en el ejecutable `.exe` para distribución portable en un solo archivo.

## Ejecutar desde código fuente
```bash
cargo run --release -p chess_app
```

## Tests
```bash
cargo test --workspace
```
