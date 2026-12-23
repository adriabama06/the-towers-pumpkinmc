# the-towers-pumpkinmc

Plugin base para [Pumpkin](https://pumpkinmc.org/) (servidor de Minecraft en Rust) que añade el comando `/prueba`.

## Qué hace `/prueba`

- Responde al jugador que ejecuta el comando con sus coordenadas actuales: `X`, `Y`, `Z`.
- Escribe un aviso en la consola del servidor: `Jugador <nombre> esta en X: ..., Y: ..., Z: ...`.
- Si lo ejecuta la consola (u otro emisor que no es un jugador), devuelve un error indicando que solo lo pueden usar jugadores.

## Requisitos

- Rust con el target `wasm32-wasip3`:

```bash
rustup target add wasm32-wasip3
```

## Probar el plugin rápidamente

```bash
./run-server.sh
```

El script:

1. Descarga el binario de Pumpkin (`0.3.0+26.4-26.70`) en `.pumpkin/` si no existe.
2. Genera `.pumpkin/pumpkin.toml` y activa `hot_reload = true`, modo offline, Bedrock desactivado y el puerto `25566` (se puede cambiar con `PUMPKIN_PORT=25567 ./run-server.sh`).
3. Compila el plugin en release y copia `prueba.wasm` a `.pumpkin/plugins/`.
4. Arranca el servidor en `.pumpkin/` (conéctate a `localhost:25566`).

Mientras el servidor está arrancado, tras cambiar el código puedes recargar el plugin sin reiniciar:

```bash
./scripts/build-plugin.sh
```

Pumpkin detecta el nuevo `.wasm` y lo recarga automáticamente.

## Compilar solo el plugin

```bash
cargo build --release
```

El resultado queda en `target/wasm32-wasip3/release/prueba.wasm`.
