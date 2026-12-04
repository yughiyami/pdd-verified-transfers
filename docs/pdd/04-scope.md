# 04 - Decisión de alcance

El blog de PDD Kit describe dos opciones al decidir qué parte del servidor se verifica. Las adaptamos a este proyecto.

| | **Opción A: handler confiable** | **Opción B: núcleo de decisión verificado** |
|---|---|---|
| Qué se verifica | Solo funciones puras de decisión (`decide_transfer`, `transfer` sobre un `Bank` en memoria) | Además, la **composición** del handler: autenticar -> cargar -> núcleo -> persistir, respecto a un entorno confiable abstracto (`trait Env`) |
| Qué se confía | Handler completo + almacén + sesión | Solo las cinco operaciones de `Env` (sesión, reloj, ids, load, persist) |
| Garantías extremo a extremo | Ninguna sobre el orden de operaciones (p. ej. "persistir algo distinto de lo que decidió el núcleo") | Sí: `H01..H06` (fallo = estado intacto, sesión inválida nunca mueve dinero, éxito = titular autenticado, conservación y asiento exacto) |
| Costo | Bajo | Moderado: contratos del trait, una prueba con testigos para un existencial |

## Decisión: **Opción B**

Se verifica el núcleo puro **y** la lógica de decisión del handler, tratando como confiable únicamente lo que no se puede demostrar en Verus: SQLite, sesiones, reloj, generación de ids, mapeo HTTP/JSON y mapeo de errores.

## Cómo se realiza la frontera de confianza

- `verified/src/handler.rs` declara `pub trait Env` con contratos `ensures` (los **supuestos**) y la función **verificada** `handle_transfer<E: Env>`.
- `backend/src/trusted/store.rs` implementa `Env` en Rust normal (`SqliteEnv`). Verus **no** comprueba esa implementación: sus contratos son el TCB y se cubren con pruebas Given/When/Then (`05-trust-cards.md`).
- El backend ejecuta **el mismo código fuente** del crate `verified` (no hay copia): ver "Integración" en el README.

## Re-aprobación (cambio de alcance)

- **Alcance inicial (borrador del plan):** Opción A.
- **Cambio:** tras comprobar en un prototipo que esta versión de Verus (`0.2026.11.29`) soporta traits con funciones `spec` abstractas y contratos sobre `&mut self` (sintaxis `final(x)`/`old(x)`), se amplió a la **Opción B**.
- **Efecto sobre el TCB:** el TCB crece en contratos explícitos (5 métodos, 8 cláusulas `ensures` asumidas) pero se reduce en código confiable: el orden de las operaciones del handler pasa a estar demostrado.
- **Estado de re-firma:** *pendiente de la persona responsable del proyecto.* Este documento registra el cambio; no se simula una aprobación humana.

## Fuera de alcance (explícito)

Interfaz web, política de contraseñas, idempotencia de reintentos, concurrencia entre procesos (un solo proceso con cerrojo), cifrado en reposo y auditoría de acceso.
