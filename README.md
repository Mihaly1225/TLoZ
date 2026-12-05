# La luz de Avalón

Aventura nativa de acción cenital en Rust. Aelwen, última guardiana de la Mesa, busca los tres sellos que pueden devolver la luz a Avalón.

## Jugar en escritorio

Para jugar desde esta copia del código, instala Rust y Cargo y ejecuta `cargo run --release --locked` en la raíz del proyecto. En Windows, `cargo build --release --locked` también genera el ejecutable en `target/release/luz-de-avalon.exe`. Si tienes la versión portátil para Windows x86-64, extrae el ZIP y abre `luz-de-avalon.exe`. Linux usa X11 y OpenGL. Puedes escoger la semilla en el menú o al iniciar con `cargo run --release --locked -- --semilla cobre`.

- **WASD** o **flechas** para moverte.
- **Clic** o **Espacio** para atacar hacia el cursor. Si seleccionas una poción en la barra rápida, úsala con el mismo botón.
- **Rueda del ratón** para cambiar el espacio activo de la barra rápida. También puedes seleccionarlo con **1–6**.
- **I** o **Tab** para abrir la mochila. Arrastra los objetos entre espacios para moverlos. También puedes seleccionarlos y usar los botones del panel.
- **E** para abrir cofres, recoger piedras e interactuar con los sellos o el faro.
- **Q** y **R** para beber pociones de salud y maná respectivamente.
- **Esc** para abrir los ajustes. Desde ahí puedes cambiar la distancia de visión, el zoom de cámara, la distancia de simulación y el tamaño del HUD.
- **M** para abrir el mapa. Arrastra o usa las flechas para recorrerlo y la rueda para cambiar el zoom. El mapa muestra el terreno generado por la semilla y señala a Aelwen, los sellos, el faro y la nieve.

## Mochila y suministros

La mochila tiene **24 espacios** en una cuadrícula de 6 × 4. La primera fila es la barra rápida. Los cofres del mapa tienen 5 espacios. Junto al punto de inicio hay un único cofre de suministros con **1 000 espacios** en 25 páginas. Contiene las armas del valle, 99 flechas, 99 piedras, 99 pociones de salud, 99 de maná y 12 monedas. El invocador de lobo se encuentra en las cuevas. Las monedas van a una bolsa aparte y los contenidos de cada cofre se conservan durante la partida al salir de su chunk y volver.

| Arma | Efecto | Coste |
| --- | --- | --- |
| Espada lunar | Corte rápido | 0 maná |
| Mandoble del Vigía | Corte más amplio y pesado | 0 maná |
| Bastón de brasas | Proyectil de fuego explosivo | 18 maná |
| Lanza de tormenta | Rayo que atraviesa enemigos | 28 maná |
| Cetro de escarcha | Proyectil que ralentiza | 21 maná |
| Arco de fresno | Disparo directo | 1 flecha |
| Piedra arrojable | Lanzamiento de corto alcance | 1 piedra |
| Invocador de lobo | Convoca un lobo aliado durante 18 segundos | 24 maná |

Los cofres normales contienen flechas y pueden contener el arco. Las piedras se generan en el terreno. Aelwen tiene 100 puntos de salud y 100 de maná. Cada poción recupera 50 puntos en 5 segundos. El maná se recarga a 12 puntos por segundo tras 1,1 segundos sin gastarlo y la poción sustituye temporalmente la recarga pasiva.

## Ciclo y consola

Un día del valle dura 12 minutos de juego. La iluminación cambia con el reloj, las antorchas proyectan sombras de las entidades cercanas y el agua tiene orillas rocosas, reflejos del terreno y destellos en la superficie.

Pulsa **F1** para abrir la consola. Escribe un comando y pulsa **Enter**.

| Comando | Uso |
| --- | --- |
| `help` | Lista los comandos |
| `tp X Y` | Teletransporta a un lugar transitable del chunk indicado |
| `time HH:MM` | Fija la hora del valle en formato de 24 horas. `time` consulta la hora |
| `lens on` / `lens off` | Muestra u oculta los contornos de colisión, el nombre de las entidades, el bioma y el tipo de suelo. `lens` alterna entre ambos estados |

Prueba `tp 5 -4` para llegar al centro del bioma nevado. El núcleo de 5 × 5 chunks alberga osos polares, lobos y alces. Los lobos de pelaje blanco, crema y azul claro habitan la nieve. La nieve se extiende y se aclara gradualmente hasta abarcar unos 11 × 11 chunks. Aelwen y las criaturas dejan huellas temporales sobre nieve y se deslizan sobre lagos congelados.

Cada chunk contiene 16 × 16 casillas. La distancia de visión delimita el terreno visible. La distancia de simulación controla qué chunks activan sus encuentros, que se distribuyen de forma aleatoria y reproducible según la semilla. Sigue la brújula para encontrar los tres sellos y despertar al guardián de las ruinas.

Junto al punto de inicio hay una criatura alada pacífica. Descansa en tierra, sobrevuela el claro y vuelve a posarse.

Sigue el camino hacia la derecha desde el punto de inicio y pulsa **E** junto al arco de piedra para entrar en la primera cueva. Cada cueva tiene una sala con entre dos y cuatro enemigos y un cofre con un invocador de lobo. Usa **E** junto a la entrada interior para volver al valle.

## Desarrollo

`cargo test --locked` comprueba las reglas de inventario y combate, los suministros y el botín, los comandos y la generación por semilla. `cargo fmt --all --check` verifica el formato. El prototipo para navegador sigue disponible en el repositorio con `npm start`.
