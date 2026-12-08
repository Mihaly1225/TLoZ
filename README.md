# La luz de Avalón

Aventura nativa de acción cenital en Rust. Aelwen, última guardiana de la Mesa, busca los tres sellos que pueden devolver la luz a Avalón.

## Jugar en escritorio

Para jugar desde esta copia del código, instala Rust y Cargo y ejecuta `cargo run --release --locked` en la raíz del proyecto. En Windows, `cargo build --release --locked` también genera el ejecutable en `target/release/luz-de-avalon.exe`. Si tienes la versión portátil para Windows x86-64, extrae el ZIP y abre `luz-de-avalon.exe`. Linux usa X11 y OpenGL. En la portada, elige **Jugar** y configura la semilla en **Un jugador**. También puedes indicarla al iniciar con `cargo run --release --locked -- --semilla cobre`.

- **WASD** o **flechas** para moverte.
- **Clic izquierdo** para atacar hacia el cursor. Si seleccionas una poción en la barra rápida, úsala con el mismo botón.
- **Espacio** para bajar de un cortado o saltar un hueco entre placas de hielo marino. Si caes al agua, la pantalla se cierra y reapareces donde despegaste.
- **F1** muestra u oculta el HUD.
- **Rueda del ratón** para cambiar el espacio activo de la barra rápida. También puedes seleccionarlo con **1–6**.
- **I** para abrir la mochila. Arrastra los objetos entre espacios para moverlos. También puedes seleccionarlos y usar los botones del panel.
- **E** para abrir cofres, recoger objetos, hablar con aldeanos y usar puertas, entradas, sellos o el faro.
- **Q** y **R** para beber pociones de salud y maná respectivamente.
- **P** abre el árbol de habilidades. También se puede abrir desde **Esc → Habilidades**.
- **Esc** para abrir los ajustes. Desde ahí puedes cambiar la distancia de visión, el zoom de cámara, la distancia de simulación y el tamaño del HUD con una barra de 30 % a 150 %.
- **M** para abrir el mapa. Arrastra o usa las flechas para recorrerlo y la rueda para cambiar el zoom. El botón **Isla** muestra Avalón completo. El mapa señala lagos, ríos, desembocaduras, océano, edificios, cuevas y lugares de interés. Haz clic derecho sobre el mapa para marcar un lugar o teletransportarte a la superficie firme más cercana del chunk. La última marca que seleccionas se sigue en el minimapa con una flecha cuando queda fuera de su alcance. Las marcas se conservan durante la partida.

**Tab** abre el menú de Avalón con Habilidades, Inventario, Mapa, Misiones y Códice. Gasta puntos en la siguiente estrella de una constelación. El Códice registra criaturas derrotadas, invocaciones y aldeanos que aparecen en pantalla.

**F** permite montar o desmontar en el exterior. Visita el establo de Aldric en Hondonada de Espigas y elige un caballo negro (45 monedas), blanco (55) o miel (40). Selecciónalo en **Inventario → Monturas**. Los caballos caminan a 130 unidades por segundo y galopan a 168 con Shift. Cada uno tiene 80 puntos de estamina.

## Jugar en Android

Instala el APK en Android 7.0 o posterior, en un dispositivo de 64 bits compatible con ARM64 o x86-64. Usa el joystick para moverte y toca **Atacar** para atacar hacia donde mira Aelwen. Arrastra desde el botón **Atacar** hacia la dirección deseada y suelta para apuntar. Toca una ranura de la barra rápida para equiparla.

En **Pausa → Controles táctiles** puedes arrastrar cada control, cambiar su tamaño y opacidad, y guardar el diseño en el dispositivo. Usa **Restablecer** para recuperar la distribución inicial. En el mapa puedes arrastrar, pellizcar para cambiar el zoom y mantener pulsado un lugar para marcarlo o teletransportarte. En la mochila y los cofres puedes seleccionar y arrastrar objetos.

## Mochila y suministros

La mochila tiene **24 espacios** en una cuadrícula de 6 × 4. La primera fila es la barra rápida. Los cofres del mapa tienen 5 espacios. Junto al punto de inicio hay un único cofre de suministros con **1 000 espacios** en 25 páginas. Contiene el catálogo completo de armas, incluido el invocador de lobo, junto con 99 flechas, 99 piedras, 99 pociones de salud, 99 de maná, una concha, un palito de playa y 12 monedas. Las monedas van a una bolsa aparte y los contenidos de cada cofre se conservan durante la partida al salir de su chunk y volver.

| Arma | Efecto | Coste |
| --- | --- | --- |
| Espada lunar | Corte rápido | 0 maná |
| Mandoble del Vigía | Corte más amplio y pesado | 0 maná |
| Bastón de brasas | Proyectil de fuego explosivo | 20 maná |
| Lanza de tormenta | Rayo que atraviesa enemigos | 28 maná |
| Cetro de escarcha | Proyectil que ralentiza | 20 maná |
| Arco de fresno | Disparo directo | 1 flecha |
| Piedra arrojable | Lanzamiento de corto alcance | 1 piedra |
| Invocador de lobo | Convoca un lobo aliado durante 18 segundos | 30 maná |
| Espada encantada | Corte de 10 de daño y una hoja luminosa de 2 de daño si hay maná suficiente | 25 maná por la hoja |
| Báculo de rosas | Hace brotar un rosal de espinas en el punto señalado e ilumina con flores rosadas | 24 maná |
| Invocador de hada | Convoca durante 22 segundos un hada que sigue a Aelwen, deja un rastro y lanza destellos contra enemigos | 30 maná |
| Arco de tormenta | Dispara una flecha eléctrica que puede descargar en un segundo objetivo cercano | 1 flecha y 25 maná |

Los cofres normales contienen flechas y pueden contener el arco. Las piedras se generan en el terreno. Aelwen tiene 100 puntos de salud y 100 de maná. La poción de salud recupera 50 puntos en 5 segundos y la de maná recupera hasta 50 puntos al instante. El maná también se recarga a 10 puntos por segundo tras 0,75 segundos sin gastarlo.

## Experiencia y habilidades

El nivel 1 se alcanza a los 100 XP. Los siguientes niveles se alcanzan al acumular 225, 375 y 550 XP. Cada nivel otorga un punto para gastar en el árbol de habilidades. El primer rango de Guerrero aumenta la estamina máxima de 50 a 60. Los demás rangos de Guerrero y todos los de Arquero dan 10 de salud máxima. Mago e Invocador dan 10 de maná máximo por rango. La fauna hostil da menos XP que los enemigos de cuevas, minas o sellos. El alce huye del jugador y otorga 5 XP.

## Aldeas, caminos y costa

Los caminos de tierra se ramifican en curvas entre pueblos, pasos nevados, lagos y costa. Los puentes de madera se construyen sobre un tramo continuo de agua abierta con una entrada en cada orilla. Tienen tablones, pilares y barandas y pueden orientarse hacia el norte, sur, este u oeste. Cada puerta de una aldea tiene un marco de tamaño similar al personaje y un sendero al camino principal. Cada semilla sitúa tres asentamientos templados con edificios del tamaño de la cuadrícula del mundo.

Las casas se distribuyen según la semilla. Ventisquero y Pino Blanco se generan en las regiones nevadas del norte y del sur, con tamaños variables y nieve acumulada en los tejados.

En las afueras, la tierra del bosque se mezcla gradualmente con la grava, la piedra o el ladrillo del pueblo. Los árboles junto a los senderos se trasladan a claros cercanos del mismo chunk para dejar paso. Las casas combinan fachadas de troncos, zócalos de piedra y tejados a dos aguas con tejas, chimeneas y ventanas iluminadas.

| Asentamiento | Pavimento | Edificios y oficios |
| --- | --- | --- |
| Hondonada de Espigas | Grava | Casas, tienda y campos de cultivo |
| Veta del Fresno | Piedra | Talleres, almacén, casa de mineros y una plaza |
| Puerto de Bruma | Ladrillo | Casas, almacenes, talleres y un muelle hacia el océano |

Los aldeanos se desplazan entre sus casas y sus puestos de trabajo. De noche duermen en su cama y puedes despertarlos con **E**. Un **!** indica que ofrecen un encargo de caza o tienen uno listo para entregar. Pulsa **J** o el botón **Diario** para consultar las misiones principales y secundarias. Los encargos se cobran con quien los asignó y pagan hasta 100 monedas. Usa **E** en el umbral para entrar en las casas, boticas y demás edificios. Las boticas tienen techo verde, toldo a rayas y un letrero con un frasco. Dentro, acércate al mostrador y pulsa **E** para comprar. Pulsa **E** junto a la puerta interior para volver a la calle. Las pociones de salud cuestan 5 monedas y las de maná cuestan 7. Las compras se guardan en la mochila. Los cofres del mundo abierto son aproximadamente la mitad de frecuentes, con el de suministros y los de cuevas en sus ubicaciones habituales.

Avalón es una isla alargada de norte a sur, con dos regiones amplias y un centro más estrecho. La forma de los cabos, las penínsulas y las bahías cambia con la semilla, al igual que el ancho de las playas. A la altura del inicio, el mar sigue a 60 chunks hacia el este. Los manantiales interiores alimentan cuatro ríos principales. Cada uno desemboca en una costa distinta, en un punto que cambia con la semilla. Los lagos ojo de pez tienen orillas en forma de almendra y algunos cuentan con puente. La arena llega entre 2 y 4 chunks tierra adentro según el tramo, con parches mezclados con la vegetación en el borde interior. Las olas rompen en la costa y los cangrejos recorren la arena cerca del agua. Pulsa **E** para recoger piedras, palitos y conchas.

El ancho y el largo de la isla se duplicaron. Los asentamientos, las montañas y las regiones de bioma ocupan más terreno. Los caminos de tierra son un 15 % más anchos. El oso polar aparece solo en el hielo marino y el oso pardo en los bosques. Cada uno tiene una tirada del 15 % por chunk con terreno adecuado.

El agua abierta de los ríos lleva espuma y reflejos hacia la desembocadura. En los biomas fríos los ríos se congelan por tramos, igual que los lagos. El hielo es transitable, resbaladizo y tiene una superficie quieta.

El exterior y las cuevas tienen terrazas a distintas alturas. Las montañas tienen varios niveles enlazados por al menos dos rutas de pendientes naturales, con accesos adicionales en los niveles más amplios. Las ruinas antiguas se pueden explorar por sus escalinatas de ladrillo desgastado. Las pendientes naturales conservan la textura del suelo. Los cortados rocosos bloquean el paso y proyectan sombra cuando hay una luz cerca. Al rozar un borde avanzas en paralelo a un 30 % de la velocidad. Los árboles contiguos comparten un contorno de colisión. El mapa dibuja curvas de nivel y registra montañas, ruinas, biomas, aldeas, cuevas y minas a medida que los visitas.

Las montañas y las ruinas grandes se distribuyen por la isla y también aparecen en regiones nevadas. Su extensión parte de cuatro chunks por lado como referencia. Las montañas tienen varios tamaños, más desnivel y curvas de nivel en el mapa. Las ruinas combinan terrazas en T y en L, escaleras con contrahuellas, urnas, pilares y techumbres que se vuelven translúcidas cuando Aelwen pasa debajo. Las columnas rúnicas de las ruinas se iluminan en verde al anochecer. Al caer, los esqueletos de las ruinas dejan un objeto en el suelo con un halo gris. El botín es un hueso el 75 % de las veces, una columna vertebral el 20 % y un cráneo el 5 %. Pulsa **E** para guardarlo en la mochila.

## Ciclo y consola

Un día del valle dura 12 minutos de juego. La iluminación cambia con el reloj. En el exterior, los faroles cuelgan de postes de madera. El brazo se orienta a la izquierda o a la derecha según la posición del camino. Las cuevas y ruinas tienen antorchas. Las casas se iluminan con velas y faroles pequeños. Los faroles de poste y las antorchas derriten un área pequeña de nieve.

El sol y la luna proyectan sombras que cambian de dirección y longitud con la hora. Primero se nubla y luego llueve, o nieva en las regiones frías. Las nubes atenúan y difuminan las sombras. La lluvia oscurece la tierra, deja charcos reflectantes y forma lodo que reduce un 10 % la velocidad, con menos deslizamiento que el hielo. La arena registra huellas. Cuando se moja, reduce un 5 % la velocidad y conserva el agarre. Los charcos y la humedad desaparecen en tres minutos de simulación después de la lluvia.

Pulsa la tecla que escribe **|** para abrir la consola. Escribe un comando y pulsa **Enter**.

| Comando | Uso |
| --- | --- |
| `help` | Lista los comandos |
| `tp X Y` | Teletransporta a un lugar transitable del chunk indicado |
| `time HH:MM` | Fija la hora del valle en formato de 24 horas. `time` consulta la hora |
| `velocidad [N]` | Consulta o ajusta el reloj, el clima y el secado entre ×0.25 y ×120. `velocidad 1` recupera el ritmo habitual |
| `clima [opción]` | Consulta el tiempo o elige `auto`, `despejado`, `nublado`, `lluvia` o `nieve`. La precipitación se adapta al bioma |

Pulsa **F3** para consultar el bioma, el suelo y las coordenadas del personaje. El panel del puntero muestra el terreno y los datos de lo que estás señalando. El panel de rendimiento muestra FPS, RAM y VRAM en MB, y el uso de CPU y GPU del juego en porcentaje. Los contadores que el sistema o el controlador no expone muestran N/D. **X** e **Y** corresponden a los bloques de la cuadrícula blanca. **Z** indica la altura sobre el terreno base. Mantén **F3** y pulsa **B** para ver las hitboxes de entidades y obstáculos como paredes y agua abierta. Mantén **F3** y pulsa **G** para mostrar la cuadrícula blanca, los límites de chunks en rojo y las orillas y bordes de bioma en azul rey. El cortado aparece en morado, la zona por donde se puede cambiar de altura en rosa y el borde del hielo en celeste.

Los extremos norte y sur de Avalón tienen biomas nevados. Sus zonas elípticas se extienden de este a oeste y tienen tamaños similares. En las zonas de mayor densidad de nieve habitan osos polares, lobos y alces. Abre **M → Isla** para ver ambos biomas o usa `help` para consultar sus coordenadas. Los lobos de pelaje blanco, crema y azul claro habitan la nieve. Tanto la nieve como las placas de hielo marino se dispersan al alejarse del centro del bioma. Se puede caminar y deslizar sobre las placas. Aelwen y las criaturas dejan huellas temporales sobre nieve.

Cada chunk contiene 16 × 16 casillas. La distancia de visión recorta los chunks que se dibujan y oscurece gradualmente el borde exterior. La distancia de simulación controla qué chunks activan sus encuentros, que se distribuyen de forma aleatoria y reproducible según la semilla. Sigue la brújula para encontrar los sellos de Valor al norte, Juramento al sur y Memoria en el interior de la isla. Cada sello tiene un esqueleto gigante que invoca hasta cinco esqueletos menores. Los invocados persiguen a Aelwen al cruzar chunks. Los lobos y los osos mantienen el rastro a mayor distancia después de detectarlo. Recuperar los tres despierta al guardián de las ruinas.

El Ave de Avalón es el jefe del norte. Su nido tiene cuatro chunks. El mapa registra la entrada al descubrirla y el guardián de las ruinas debe estar derrotado para abrirla. Colócate en la zona de entrada del arco y pulsa **E**. Con **F3 + B** puedes ver la zona de interacción y las colisiones del marco. El contorno de impacto del Ave sigue la silueta de su sprite en cada fotograma, tanto posada como en vuelo.

Desde el punto de inicio, sigue el ramal hacia el noreste hasta el acantilado y pulsa **E** frente a la boca para entrar. Los arcos de piedra clásicos siguen en el mundo, apartados de los caminos. Las cuevas comunes tienen una sala con entre dos y cuatro enemigos y un cofre con un invocador de lobo. Usa **E** junto a la entrada interior para volver al valle.

Los ramales de tierra también llevan a minas abandonadas que aparecen en el mapa al acercarte a ellas. Sus cuatro chunks contienen galerías conectadas, rieles, vagonetas, barriles y entre cuatro y seis Errantes. Pulsa **E** frente al marco de madera para entrar o junto al portal interior para salir.

## Carrera y ajustes

Mantén **Shift** o el botón táctil **Correr** para usar estamina y aumentar la velocidad. En **Esc → Controles** puedes reasignar teclas y elegir si correr manteniendo pulsado o con una pulsación para activar y otra para desactivar. **Ajustes** también guarda tres niveles independientes de sombras, iluminación y resolución del mundo. La interfaz se dibuja a la resolución de la ventana.

## Desarrollo

`cargo test --locked` comprueba las reglas de inventario y combate, los suministros y el botín, los comandos y la generación por semilla. `cargo fmt --all --check` verifica el formato. El prototipo para navegador sigue disponible con `npm start`. Las armas y pociones se incorporan al cofre inicial desde su catálogo. Al incorporar un objeto inspeccionable al mundo, añade su nombre, sus datos y su forma de colisión si la tiene al visor de **F3 + B**.

En Linux, el APK se genera con `android/build.sh`. Requiere el SDK Platform 35, Build Tools 35, un NDK r27, Java y los targets de Rust `aarch64-linux-android` y `x86_64-linux-android`. Configura `ANDROID_SDK_ROOT` y, si el NDK está en una ruta distinta, `ANDROID_NDK_HOME`. El script genera o reutiliza la clave de instalación local y verifica la firma del APK en `target/`.
