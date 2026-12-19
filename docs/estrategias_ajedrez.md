# Enciclopedia de Estrategias de Ajedrez (Clásicas a Contemporáneas)

Catálogo estructurado de **29 estrategias, aperturas, escuelas y conceptos estratégicos** del ajedrez, desde la era Romántica del siglo XIX hasta la era moderna de motores neuronales (AlphaZero / Leela / Stockfish NNUE), junto con su categorización multidimensional y los **9 perfiles de bots** implementados en `chess_core`.

---

## 1. Categorización por Era / Escuela Histórica

| Era / Escuela | Periodo | Filosofía Central | Estrategias Representativas |
|---|---|---|---|
| **Romántica** | Siglo XVIII – 1880s | Ataque directo al rey, iniciativa y sacrificio de material | Gambito de Rey, Apertura Italiana, Gambito Evans, Ataque Fegatello |
| **Clásica / Científica** | 1880s – 1914 | Ocupación directa del centro, ventajas permanentes y técnica | Apertura Española (Ruy López), Gambito de Dama, Apertura Escocesa, Técnica de Finales (Capablanca/Rubinstein), Ataque de Minorías |
| **Hipermoderna** | 1920s – 1930s | Control central a distancia con piezas y fianchettos, bloqueo | Defensa Nimzoindia, Defensa India de Rey, Defensa Grünfeld, Apertura Réti, Apertura Inglesa, Sobreprotección y Bloqueo |
| **Soviética** | 1930s – 1980s | Síntesis universal, profilaxis, dinamismo y preparación profunda | Siciliana Najdorf, Siciliana Dragón, Defensa Francesa, Defensa Eslava, Defensa Benoni, Profilaxis (Petrosian/Karpov), Ataque Sacrificial (Tal), Puestos Avanzados (Outposts) |
| **Moderna / Dinámica** | 1990s – 2016 | Flexibilidad asimétrica, solidez empírica y conversión técnica | Defensa Caro-Kann, Defensa Berlín, Apertura Catalana, Sistema Londres |
| **Era IA / Redes Neuronales** | 2017 – Presente | Compensación dinámica a largo plazo, empujes laterales y actividad total | Sistema Jobava Londres, Avances Laterales AlphaZero (`h4`/`a4`), Sacrificios Posicionales de Espacio |

---

## 2. Categorización por Enfoque Estratégico (Estilo)

1. **Agresivo / Gambitos y Ataque al Rey:**
   - Gambito de Rey (`1.e4 e5 2.f4`), Gambito Evans (`4.b4`), Ataque Fegatello (`4.Cg5`), Siciliana Dragón, Defensa Benoni, Tormenta de Peones en Flancos Opuestos, Ataque Sacrificial (Mikhail Tal).
2. **Posicional y Estructural:**
   - Apertura Española (Ruy López), Gambito de Dama (`1.d4 d5 2.c4`), Apertura Catalana (`3.g3`), Ataque de Minorías (estructura Carlsbad), Puestos Avanzados (*Outposts*).
3. **Hipermoderno / Contragolpe y Fianchetto:**
   - Defensa Nimzoindia (`3...Ab4`), Defensa India de Rey (`g6/Ag7/d6`), Defensa Grünfeld (`3...d5`), Apertura Réti (`1.Cf3`), Apertura Inglesa (`1.c4`), Siciliana Najdorf (`5...a6`).
4. **Sólido / Profiláctico y Defensivo:**
   - Sistema Londres (`2.Af4`), Defensa Francesa (`1...e6`), Defensa Caro-Kann (`1...c6`), Defensa Eslava (`2...c6`), Defensa Berlín (`3...Cf6`), Profilaxis y Restricción, Sobreprotección y Bloqueo.
5. **Técnico / Finales y Simplicidad:**
   - Simplificación y Finales Clásicos (rey activo, regla de oposición, peones pasados), Apertura Escocesa (`3.d4`, simplificación central).
6. **Dinámico / Era IA (Espacio e Iniciativa):**
   - Sistema Jobava Londres (`2.Cc3 3.Af4`), Avances Laterales tipo AlphaZero (`h4`/`a4`), Sacrificios Posicionales por Actividad y Espacio.

---

## 3. Categorización por Fase del Juego

- **Apertura (16 sistemas):** Italiana, Gambito de Rey, Gambito Evans, Española (Ruy López), Escocesa, Gambito de Dama, Catalana, Inglesa, Réti, Londres, Jobava Londres, Siciliana Najdorf, Siciliana Dragón, Francesa, Caro-Kann, Eslava, Nimzoindia, India de Rey, Grünfeld, Benoni, Berlín.
- **Medio Juego (5 planes maestros):** Ataque de Minorías, Tormenta de Peones, Puestos Avanzados (*Outposts*), Profilaxis y Restricción, Ataque Sacrificial / Compensación Dinámica.
- **Final y Transversal (2 doctrinas):** Principios Clásicos de Finales (rey activo, oposición, peones pasados), Avances Laterales y Actividad Universal (Era IA).

---

## 4. Categorización por Complejidad Recomendada

- **Iniciación:** Apertura Italiana, Sistema Londres, Apertura Escocesa, Gambito de Rey, Principios Básicos de Finales.
- **Intermedio:** Apertura Española, Gambito de Dama, Defensa Francesa, Defensa Caro-Kann, Defensa Eslava, Puestos Avanzados, Tormenta de Peones.
- **Avanzado:** Defensa Nimzoindia, Defensa India de Rey, Siciliana Dragón, Defensa Benoni, Apertura Inglesa, Apertura Réti, Ataque de Minorías, Profilaxis, Sistema Jobava Londres.
- **Maestro / Élite:** Siciliana Najdorf, Defensa Grünfeld, Apertura Catalana, Defensa Berlín, Ataque Sacrificial (Tal), Avances Laterales AlphaZero, Sacrificios Posicionales de Espacio.

---

## 5. Perfiles de Bots Calificados por Dificultad

| # | Nombre del Bot | Dificultad | Elo Est. | Escuela / Estrategia Principal | Comportamiento en el Tablero |
|---|---|---|---|---|---|
| 1 | **Weichafe Novato** | ★☆☆☆☆ Muy Fácil | ~650 | Romántica (Italiana / Gambito de Rey) | Busca capturas y ataques tempranos; cálculo corto con errores humanos. |
| 2 | **Centinela del Centro** | ★★☆☆☆ Fácil | ~900 | Clásica Temprana (Ruy López / Escocesa) | Ocupa el centro con peones y desarrolla piezas clásicamente. |
| 3 | **Guardián de Londres** | ★★☆☆☆ Aficionado | ~1100 | Moderna Sólida (Sistema Londres / Eslava) | Arma estructura piramidal segura y cuida al rey antes de atacar. |
| 4 | **Arquitecto de la Dama** | ★★★☆☆ Intermedio | ~1300 | Posicional Clásica (Gambito de Dama / Minorías) | Cuida la estructura de peones, evita debilidades y busca casillas fuertes. |
| 5 | **Sombra Hipermoderna** | ★★★☆☆ Intermedio-Alto | ~1420 | Hipermoderna (Nimzoindia / India de Rey / Réti) | Fianchetta alfiles, cede el centro al inicio y contragolpea con fuerza. |
| 6 | **Sabio del Final** | ★★★★☆ Avanzado | ~1550 | Técnica Clásica (Capablanca / Caro-Kann / Berlín) | Simplifica si tiene ventaja y domina finales con rey activo y peones pasados. |
| 7 | **Muro Profiláctico** | ★★★★☆ Difícil | ~1680 | Profilaxis Soviética (Petrosian / Karpov / Francesa) | Limita la movilidad del rival, sobreprotege puntos clave y espera errores. |
| 8 | **Tormenta de Riga** | ★★★★☆ Difícil | ~1750 | Ataque Dinámico (Mikhail Tal / Najdorf / Dragón) | Sacrifica estructura o material por iniciativa y ataque directo al rey. |
| 9 | **Oráculo Neural** | ★★★★★ Maestro | ~1950+ | Era IA (AlphaZero / Stockfish NNUE / Jobava) | Búsqueda profunda con actividad, espacio, pareja de alfiles y empujes `h4`/`a4`. |
