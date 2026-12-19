# Ajedrez Originario — Diseño Aprobado (v1)

## Objetivo
Juego de ajedrez 2D en Rust pensado para escalar a 3D en el futuro sin reescribir la lógica ni la IA, con piezas inspiradas en pueblos originarios de Chile generadas mediante **Canva MCP**.

## Arquitectura
Workspace Cargo en `d:\Google BS\EasyLife\Ajedrez-Originario`:
- `crates/chess_core`:
  - Reglas completas sobre `shakmaty` (movimientos legales, jaque, jaque mate, ahogado, enroque, captura al paso, promoción, repetición/regla de 50 movimientos).
  - Definición de facciones/pueblos (`Faction`: Mapuche, Rapa Nui, extensible a Selk'nam, Aymara, etc.).
  - IA en Rust puro (Minimax con poda alfa-beta, tabla de evaluación material + posicional, niveles Básico y Medio).
- `crates/chess_app`:
  - Aplicación gráfica con **Bevy 2D** (`Camera2d`).
  - Menú principal: selección de modo (**2 Jugadores Local** o **1 Jugador vs IA**), bando del jugador (Mapuche / Rapa Nui) y dificultad de IA.
  - Tablero interactivo 8x8 con resaltado de pieza seleccionada, jugadas legales, última jugada y rey en jaque.
  - Modal de promoción de peón (Reina, Torre, Alfil, Caballo).
  - Panel lateral con turno actual, piezas capturadas, historial de jugadas en notación algebraica, controles (Deshacer / Reiniciar / Menú) y estado de partida.
  - Hilo/tarea asíncrona para cálculo de IA para mantener fluida la UI.

## Recursos Visuales (Canva MCP)
Todos los sprites en `assets/sprites/mapuche/` y `assets/sprites/rapa_nui/`:
- `king.png`, `queen.png`, `rook.png`, `bishop.png`, `knight.png`, `pawn.png`
- Generados en Canva con fondo neutro limpio, procesados con `remove-background` para obtener canal alfa transparente y descargados localmente como PNGs listos para Bevy.
