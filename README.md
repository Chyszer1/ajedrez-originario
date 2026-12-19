# Ajedrez Originario — Mapuche vs Rapa Nui (y Piezas Clásicas)

Juego de ajedrez 2D en **Rust** y **Bevy**, diseñado con arquitectura modular para escalar a 3D a futuro sin reescribir la lógica ni la IA, con piezas inspiradas en pueblos originarios de Chile (**Mapuche** vs **Rapa Nui**) y modo opcional con **piezas clásicas Staunton**.

## Características
- **Estilos de piezas seleccionables** (desde el menú y en vivo durante la partida):
  - **Originarias:** Mapuche (madera nativa tallada) vs Rapa Nui (piedra volcánica basáltica).
  - **Clásicas:** Staunton marfil/boj vs ébano oscuro.
- **Reglas completas de ajedrez** (`crates/chess_core` sobre `shakmaty`): movimientos legales, enroque, captura al paso, promoción de peón, jaque, jaque mate, ahogado, regla de 50 jugadas y triple repetición.
- **Modos de juego:**
  - **2 Jugadores Local** (en el mismo PC).
  - **1 Jugador vs IA** (Minimax con poda alfa-beta en niveles **Básico** y **Medio**, ejecutado en hilo asíncrono).
- **Tablero adaptable y pantalla completa:**
  - `F11` o botón *Pantalla Completa*.
  - `Tab` o botón *Solo Tablero* para expandir el tablero a toda la pantalla.
- **Arte visual:** 24 sprites de piezas + emblemas e ícono de aplicación generados con Canva MCP, embebidos en el ejecutable `.exe` para distribución portable en un solo archivo.

## Ejecutar desde código fuente
```bash
cargo run --release -p chess_app
```

## Tests
```bash
cargo test --workspace
```
