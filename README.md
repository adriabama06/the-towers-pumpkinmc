# The Towers — reescritura para PumpkinMC

Reescritura desde cero del clásico minijuego de Minecraft **The Towers** para versiones modernas de Minecraft, implementado como plugin en Rust para [PumpkinMC](https://pumpkinmc.org/).

> Estado actual: **base del proyecto**. Todavía no está implementado el modo de juego; por ahora el plugin solo incluye el comando de diagnóstico `/prueba` y un entorno de pruebas rápido con Pumpkin.

---

## ¿Qué es The Towers?

**The Towers** es un minijuego PvP táctico en equipo que se popularizó en servidores franceses a principios de los 2010. El mapa clásico de **Quijx** (originalmente para Minecraft 1.5.2 y actualizado después a 1.8) enfrenta a dos o más equipos en islas/bases separadas por el vacío, con torres y una zona central disputada.

### Idea principal

- Cada equipo tiene su **base/torre** y un **pool** (una piscina o embudo) en su interior.
- Para **anotar un punto**, hay que entrar en la base enemiga y saltar dentro de su pool. Normalmente el jugador que puntúa vuelve inmediatamente a su base.
- El primer equipo en alcanzar la puntuación objetivo (clásicamente **10 puntos**) gana la partida.
- Entre medio hay que **combatir, construir puentes, romper defensas, saquear cofres y controlar los recursos del centro**.
- En el centro suele haber **tres torres** o una isla central con recursos: lingotes de hierro, lapislázuli, botellas de experiencia, una baliza/beacon que se puede robar, etc.

### Reglas clásicas del mapa original

- Se pueden colocar y destruir bloques libremente.
- Se pueden saquear los cofres enemigos, pero **no destruirlos**.
- Los cofres de la base y la zona del pool suelen estar protegidos.
- No se permite destruir cofres enemigos con minecarts con TNT.
- Se pueden usar los crafts y las mecánicas normales de Minecraft.
- Caer al vacío mata; si vas a morir, a veces conviene tirarse al vacío para no dejar equipo al enemigo.
- Los equipos suelen ser de **3 a 5 jugadores** (en algunas versiones 4 a 8) y el mapa está pensado para jugarse en rondas repetidas.

### Variantes y adaptaciones modernas

Con los años han aparecido varias revisiones del modo de juego:

- **2 a 4 equipos** (Rojo, Azul, Amarillo, Verde).
- **Generadores de recursos** que aparecen periódicamente (hierro, diamantes, botellas de XP...).
- **Kits/clases** desbloqueables (Arquero, Constructor, Minero, Guerrero, Tanque, etc.).
- **Reaparición instantánea** en la base, con protección temporal al reaparecer.
- **Límite de tiempo** (por ejemplo, 40 minutos); si se acaba el tiempo gana el equipo con más puntos y, en caso de empate, muerte súbita: el siguiente punto gana.
- **Modo espectador**, estadísticas, rankings, chat de equipo, reconexión a partidas en curso y regeneración automática del mapa.
- **Multi-arena**: varios mapas/partidas a la vez en el mismo servidor.

Se han hecho versiones del concepto como el mod de Fabric de [Nucleoid](https://github.com/NucleoidMC/TheTowers), plugins de Spigot/Paper como [The Towers de xLaugh](https://www.spigotmc.org/resources/the-towers-1-8-8-26-3.138988/), además de los mapas originales publicados en [Minecraft-France](https://minecraft-france.fr/map-the-towers-1-5-2/).

---

## Objetivo de este repositorio

Quiero **reescribir The Towers desde cero**, sin portar el código antiguo de plugins/mapas de Bukkit/Spigot, con estos objetivos:

1. **Jugarlo en versiones modernas de Minecraft**: aprovechar las versiones actuales del juego y su protocolo, sin depender de mapas ni comandos bloque antiguos.
2. **Que funcione sobre PumpkinMC**: Pumpkin es un servidor de Minecraft escrito en Rust; el modo de juego se implementará como plugin nativo de Pumpkin en Rust compilado a WebAssembly.
3. **Código propio y limpio**: partir de una base nueva, organizada y mantenible, en lugar de adaptar código legado.
4. **Conservar la esencia**: puntuar saltando en el pool enemigo, construir/romper, controlar el centro, recolectar recursos y pelear en equipo.
5. **Hacerlo configurable y moderno**: arenas configurables, equipos, puntuación, tiempo, generadores, kits, protección de zonas, estadísticas y posibilidad de varias arenas.

### Ideas para la hoja de ruta

- [ ] Definir la estructura de una arena y su mapa base.
- [ ] Sistema de salas/lobby, equipos y inicio de partida.
- [ ] Zonas de spawn, pools y protección de bloques por equipo.
- [ ] Detección de puntuación al entrar en el pool enemigo.
- [ ] Generadores de recursos y cofres de equipo.
- [ ] Kits/clases y sistema de reaparición.
- [ ] Límite de tiempo, muerte súbita y condiciones de victoria.
- [ ] Chat de equipo, marcador, mensajes y sonidos.
- [ ] Estadísticas y persistencia.
- [ ] Comandos de administración y configuración de arenas.
- [ ] Regeneración automática del mapa entre partidas.

---

## Estado actual del plugin

El plugin base ya funciona y sirve para comprobar el flujo de desarrollo:

### Comando `/prueba`

- Responde al jugador que lo ejecuta con sus coordenadas actuales: `X`, `Y`, `Z`.
- Escribe en la consola del servidor: `Jugador <nombre> esta en X: ..., Y: ..., Z: ...`.
- Si lo ejecuta la consola u otro emisor que no es un jugador, devuelve un error indicando que solo lo pueden usar jugadores.

### Probar el plugin rápidamente

Requisitos: Rust con el target `wasm32-wasip3`.

```bash
rustup target add wasm32-wasip3
```

Arrancar el servidor local de pruebas:

```bash
./run-server.sh
```

El script:

1. Descarga el binario de Pumpkin (`0.3.0+26.4-26.70`) en `.pumpkin/` si no existe.
2. Genera `.pumpkin/pumpkin.toml` y activa `hot_reload = true`, modo offline, Bedrock desactivado y el puerto `25566` (se puede cambiar con `PUMPKIN_PORT=25567 ./run-server.sh`).
3. Compila el plugin en release y copia `prueba.wasm` a `.pumpkin/plugins/`.
4. Arranca el servidor en `.pumpkin/` (conéctate a `localhost:25566`).

Con el servidor en marcha, después de cambiar el código puedes recompilar y copiar el plugin sin reiniciar:

```bash
./scripts/build-plugin.sh
```

Pumpkin detecta el nuevo `.wasm` y lo recarga automáticamente gracias a `hot_reload`.

### Compilar solo el plugin

```bash
cargo build --release
```

El resultado queda en `target/wasm32-wasip3/release/prueba.wasm`.

---

## Estructura del proyecto

```text
.
├── .cargo/config.toml        # Target wasm32-wasip3 por defecto
├── Cargo.toml                # Crate del plugin (cdylib)
├── src/lib.rs                # Plugin y comando /prueba
├── run-server.sh             # Compila y arranca Pumpkin en local
├── scripts/build-plugin.sh   # Recompila y copia el .wasm para hot reload
├── .gitignore                # Rust.gitignore + servidor local
└── README.md
```

---

## Referencias

- [PumpkinMC](https://pumpkinmc.org/) — servidor de Minecraft en Rust.
- [Documentación de plugins de Pumpkin](https://docs.pumpkinmc.org/plugin-dev/introduction)
- [The Towers — mapa clásico de Quijx (1.5.2)](https://minecraft-france.fr/map-the-towers-1-5-2/)
- [The Towers — revisión del mapa (1.8)](https://minecraft-france.fr/map-the-towers-1-8/)
- [TheTowers de Nucleoid (Fabric)](https://github.com/NucleoidMC/TheTowers)
- [The Towers (plugin de Spigot/Paper)](https://www.spigotmc.org/resources/the-towers-1-8-8-26-3.138988/)

> Proyecto no oficial, sin afiliación con Mojang, Microsoft, PumpkinMC ni los autores originales de The Towers.
