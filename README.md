# Ajedrez Originario — Mapuche vs Rapa Nui (y Piezas Clásicas)

Juego de ajedrez 2D en **Rust** y **Bevy**, diseñado con arquitectura modular (`chess_core` + `chess_app`) para escalar a 3D a futuro sin reescribir la lógica ni el motor, con piezas inspiradas en pueblos originarios de Chile (**Mapuche** vs **Rapa Nui**) y modo opcional con **piezas clásicas Staunton**.

## Características principales

- **Estilos de piezas intercambiables** (en el menú y en vivo durante la partida):
  - **Originarias:** Mapuche (madera nativa tallada) vs Rapa Nui (piedra volcánica basáltica).
  - **Clásicas:** Staunton marfil/boj vs ébano oscuro.
- **Reglas completas de ajedrez** (`crates/chess_core` sobre `shakmaty`): movimientos legales, enroque, captura al paso, promoción de peón, jaque, jaque mate, ahogado, material insuficiente, regla de 50 jugadas y triple repetición.
- **Modos y perfiles de partida:**
  - **Partida Rápida** en portada para jugar de inmediato, y pestaña **Personalizar** para configuración detallada.
  - **2 Jugadores Local** y **1 Jugador vs Bot** con **9 bots** graduados (*Básico*, *Intermedio*, *Avanzado*, *Maestro*) basados en **29 estrategias/aperturas** catalogadas.
  - **Perfiles de reglas:** *Casual*, *Entrenamiento* (con ayudas) y *Competitivo* (sin deshacer, con reclamo manual de tablas por 50 jugadas o triple repetición).
  - **Controles de tiempo:** Sin límite, Bullet, Blitz, Rapid y Clásico con incremento.
- **Persistencia local SQLite y PGN/FEN:**
  - Guardado automático de la partida en curso y registro histórico con favoritos (`★`) en `%APPDATA%\AjedrezOriginario\ajedrez_originario.db` (con respaldo previo a migraciones y recuperación automática ante corrupción).
  - **Exportación e importación PGN/FEN** (portapapeles y carpeta `Documents\AjedrezOriginario\partidas`) con validación estricta y soporte de FEN inicial.
- **Análisis post-partida:**
  - Evaluación jugada por jugada con **Motor Rust** integrado (calificación de jugadas y alternativa sugerida), más explicación opcional mediante IA local (**Ollama** o **LM Studio**) si está disponible en tu equipo.
- **Accesibilidad y ergonomía:**
  - Confirmación en 2 pasos al **Reiniciar** o **Rendirse**.
  - Marcadores no dependientes solo del color (`×` y borde resaltado en capturas legales) y guía textual breve de la pieza seleccionada.
  - Pestaña **Opciones** para ajustar escala de texto, volumen y reducción de animaciones (`preferences.json`), junto con modo reactivo de bajo consumo en reposo.
- **Actualizador integrado:** Verificación de nuevas versiones en **GitHub Releases** desde el menú.

## Controles y atajos de teclado

| Atajo | Acción |
| --- | --- |
| `Enter` | Comenzar partida rápida desde el menú |
| `Tab` | Alternar modo *Solo Tablero* (colapsar/mostrar panel lateral) |
| `F` | Rotar / voltear el tablero |
| `M` | Silenciar / activar sonido |
| `F11` | Alternar pantalla completa sin bordes |
| `Esc` | Cancelar confirmación pendiente o deseleccionar pieza |
| `←` / `→` | Navegar jugadas en la pantalla de análisis |

## Requisitos y limitaciones actuales

- **Plataforma:** Compilado y probado en **Windows (x86_64)**; los diálogos nativos de portapapeles/explorador usan utilidades de Windows.
- **Alcance actual:** Tablero **2D** con dos facciones originarias (Mapuche y Rapa Nui) más estilo clásico; la vista **3D**, nuevas facciones y **Android** están planificados para fases posteriores.
- **IA local opcional:** Las explicaciones en lenguaje natural requieren Ollama o LM Studio ejecutándose localmente; el análisis táctico con Motor Rust funciona 100% offline sin IA externa.

## Ejecutar desde código fuente

```bash
cargo run --locked --release -p chess_app
```

## Verificación y pruebas

```bash
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

## Créditos y tecnologías

- **Motor y gráficos:** Rust, [Bevy](https://bevyengine.org/), [`shakmaty`](https://docs.rs/shakmaty) y [`rusqlite`](https://docs.rs/rusqlite) (SQLite embebido).
- **Arte visual:** Sprites de piezas, emblemas y logotipo generados asistidos con Canva MCP y embebidos en el binario.
