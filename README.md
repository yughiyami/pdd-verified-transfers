# Transferencias bancarias verificadas (PDD con Rust + Verus)

Aplicación web de demostración (frontend + backend + SQLite) cuyo **núcleo de transferencias está demostrado formalmente con [Verus](https://github.com/verus-lang/verus)**. Replica a mano el flujo de *Proof-Driven Development* (PDD) para un informe técnico universitario.

> **Aviso de procedencia.** PDD Kit (Microsoft Research) no se usa ni se afirma usar aquí: el flujo de siete pasos se reproduce manualmente con Rust + Verus. Todas las cifras de este documento salen de ejecuciones reales (`scripts/run-all.sh`) y se guardan en `results/`.

## Qué es PDD

Proof-Driven Development es un flujo en el que la **intención** (en lenguaje natural) se convierte paso a paso en una especificación formal que una herramienta demuestra, dejando explícito **qué se demostró** y **qué solo se probó**:

1. **Intención**: dos oraciones. 2. **Decisiones**: tarjetas que cierran ambigüedades. 3. **Mapa de intención**: requisitos R1..Rn enlazados a cláusulas `ensures`. 4. **Alcance**: qué se verifica y qué se confía. 5. **Tarjetas de confianza**: lo asumido y su prueba. 6. **Revisión de la especificación**: leer las cláusulas en lenguaje natural. 7. **Plan de construcción**: implementar, `verus`, pruebas, huecos. Después: **mutación** (¿las cláusulas detectan errores?) y **recibo** (verificado vs probado).

Los documentos de cada paso están en [`docs/pdd/`](docs/pdd/) (en español) y los diagramas en [`docs/diagrams/`](docs/diagrams/) (fuentes Mermaid).

```mermaid
flowchart TD
    A["1. Intención"] --> B["2. Decisiones"] --> C["3. Mapa de intención"] --> D{"4. Alcance"}
    D --> E["5. Tarjetas de confianza"] --> F["6. Revisión de la especificación"] --> G["7. Plan de construcción"]
    G --> H["Verus verifica"] --> J["Mutación"] --> K["Recibo"]
```

## Intención

> *Money only moves when the source account has enough funds, and the total money in the bank never changes.*
> *Only the owner of an active account can send money from it.*

## Arquitectura

```mermaid
flowchart LR
    UI["Navegador<br/>frontend/ (HTML, CSS, JS)"] -- "HTTP/JSON" --> R["backend/ Axum<br/>routes.rs"]
    R --> H["verified/<br/>handle_transfer, transfer,<br/>lema de conservación<br/>(DEMOSTRADO)"]
    H -. "trait Env (contrato asumido)" .-> T["backend/src/trusted/<br/>SQLite, sesiones, reloj, ids,<br/>mapeo HTTP y errores<br/>(CONFIABLE: probado)"]
    T --> DB[("SQLite")]
```

Más detalle: [arquitectura](docs/diagrams/architecture.mmd), [secuencia de una transferencia](docs/diagrams/transfer-sequence.mmd), [modelo ER](docs/diagrams/er-model.mmd), [pipeline de CI](docs/diagrams/ci-pipeline.mmd), [flujo PDD](docs/diagrams/pdd-workflow.mmd).

### Cómo se integra la verificación con el backend (el mismo código)

- El crate `verified/` contiene el modelo, las operaciones y el handler con sus contratos (`requires`/`ensures`) y demostraciones.
- **Verus lo verifica** con la integración oficial: `cargo verus focus -p verified` (dependencia `vstd` de crates.io).
- **El backend lo compila con `cargo` normal**: `backend/Cargo.toml` depende de `verified = { path = "../verified" }`. Con `cargo build`, los bloques `verus!` borran el código fantasma (especificaciones y pruebas) y queda el código ejecutable **idéntico** al que Verus demostró. No hay copia ni traducción manual.
- El backend implementa el `trait Env` (sesión, reloj, ids, carga/persistencia en SQLite) en `backend/src/trusted/`. **Esas piezas no están demostradas**: sus contratos son lo que Verus asume y cada una tiene pruebas Given/When/Then ([`docs/pdd/05-trust-cards.md`](docs/pdd/05-trust-cards.md)).
- Flujo de cada transferencia: cerrojo -> autenticar -> cargar de SQLite -> núcleo verificado -> persistir en **una** transacción.

## Cómo ejecutar

Requisitos: Rust estable, Python 3, Node 22 (solo para las pruebas del frontend) y Verus `0.2026.11.29.f823b28` (el script lo busca en `VERUS_DIR`, en el `PATH` o en `../tools/verus-x86-win`; `tools/` **no** está en el repositorio, el CI lo descarga). `cargo-verus` usa el toolchain Rust `1.100.0`.

```bash
# Verificar con Verus (cargo verus focus + ejecución directa)
bash scripts/verify.sh

# Pruebas: unitarias, integración HTTP, propiedades (proptest, 10 000 casos), frontend
python scripts/pdd_stats.py tests
cargo test -p backend            # solo el backend

# Mutación: 57 errores plantados, Verus debe rechazarlos todos
bash scripts/mutate.sh

# Línea base ingenua vs. pruebas vs. Verus
bash scripts/baseline.sh

# Tiempos de verificación (10 ejecuciones, media y desviación)
bash scripts/bench-verify.sh

# Todo lo anterior + results/summary.json, receipt.json y docs/pdd/09
bash scripts/run-all.sh

# Servidor (desde la raíz del repositorio)
cargo run -p backend
# -> http://127.0.0.1:3000   (variables: PORT, BANK_DB, FRONTEND_DIR, RECEIPT_PATH)
```

**Usuarios de demostración** (contraseña `demo1234`): `ana`, `bruno`, `carla`, `diego`. Cuentas semilla con saldos distintos; `102` (Depósito a Plazo de Ana) y `401` (de Diego) están **congeladas**. Límite diario: S/ 10,000.00 por cuenta de origen.

### API

| Método y ruta | Descripción |
|---|---|
| `POST /api/login` | `{username, password}` -> token (8 h) |
| `POST /api/logout` | Cierra la sesión |
| `GET /api/accounts` | Mis cuentas y límite diario |
| `GET /api/accounts/{id}/holder` | Titular de una cuenta (para confirmar el destino) |
| `POST /api/transfers` | `{from_account, to_account, amount_cents}` (centavos) |
| `GET /api/transfers` | Historial de mis cuentas |
| `GET /api/verification` | Recibo PDD (`results/receipt.json`) |

Errores: `{"error": {"code", "message"}}` con códigos estables (`insufficient_funds`, `source_frozen`, `daily_limit_exceeded`, ...).

## Resultados

Fuente: `results/summary.json` (generado por `scripts/pdd_stats.py summary` a partir de ejecuciones reales).

| Métrica | Valor |
|---|---|
| Cláusulas `ensures` demostradas / `requires` | 42 / 6 (más 7 `ensures` asumidas en el contrato del trait `Env`) |
| Ítems verificados por Verus | 23, 0 errores (11 son código derivado/auxiliar, véase limitaciones) |
| Lemas / funciones `spec` / funciones `exec` con contrato | 3 / 7 / 6 |
| Piezas confiables (tarjetas TCB) | 6 (SQLite, sesiones, reloj, ids, HTTP/JSON, mapeo de errores) |
| Requisitos | 18: **14 verificados formalmente**, **4 probados empíricamente** |
| Líneas: núcleo verificado / base confiable / glue / frontend / pruebas | 600 / 307 / 292 / 612 / 1156 (total 4351 con herramientas y línea base) |
| Tiempo de verificación (Verus directo, 10 ejecuciones) | total reportado por Verus 1.22 s ± 0.09 (solo verificación 0.86 s); reloj de pared 1.68 s ± 0.18 |
| Tiempo con `cargo verus focus` (3 ejecuciones) | 26.4 s ± 0.25 (incluye compilación de cargo) |
| Mutación | **57/57** mutantes rechazados por Verus; 38/38 cláusulas etiquetadas violadas al menos una vez |
| Pruebas | 60 pasan, 0 fallan (20 unitarias de piezas confiables, 17 HTTP, 7 de ejemplos del núcleo, 10 de la línea base, 4 del frontend, 2 de propiedades) |
| Casos de proptest ejecutados | 12 000 (10 000 sobre el núcleo + 2 000 sobre la tubería completa con SQLite) |
| Línea base ingenua v0 (7 errores realistas) | pruebas de ejemplo **0/7**, propiedades **6/7**, Verus **7/7**; la naive v0 pasa 10/10 ejemplos |

El detalle por requisito, mutante y error de la línea base está en [`docs/pdd/03`](docs/pdd/03-intent-map.md), [`08`](docs/pdd/08-mutation-report.md), [`09`](docs/pdd/09-receipt.md) y [`10`](docs/pdd/10-before-after.md); la página **Verificación** de la aplicación muestra el mismo recibo.

## Estructura

```
verified/    núcleo demostrado con Verus (model, ops, handler) + pruebas de propiedades
backend/     Axum + SQLite; src/trusted/ = base de confianza; tests/ = HTTP y tubería
baseline/    implementación ingenua v0 (solo para la evaluación antes/después)
frontend/    HTML, CSS y JS (sin framework) + pruebas de montos
scripts/     verify, mutate, baseline, bench-verify, run-all (+ Python de apoyo)
results/     JSON generados: verify, verify-times, mutation, baseline, tests, summary, receipt
docs/        pdd/ (pasos 01-10) y diagrams/ (Mermaid)
.github/     workflows/pdd.yml (verificación, pruebas, mutación)
```

## Limitaciones (dicho con honestidad)

- **Lo demostrado no es "todo el banco".** Verus demuestra el núcleo y la composición del handler **bajo los contratos del entorno** (`Env`). SQLite, sesiones, reloj, ids y el mapeo HTTP/JSON son confiables: se prueban, no se demuestran.
- **El orden del flujo PDD no se respetó estrictamente**: un prototipo de viabilidad produjo código antes de los documentos 01-06, que se redactaron después. Ningún `ensures` se debilitó para que una demostración pasara.
- **Sin firmas humanas.** Las tarjetas de decisión, de confianza y la revisión de la especificación las hizo un solo agente en dos pasadas; la aprobación humana está marcada como pendiente, no simulada.
- **Los mutantes y los errores de la línea base los eligió el mismo agente** que escribió las especificaciones: 57/57 no demuestra que la especificación sea completa.
- Los generadores de proptest no detectan el error B7 de la línea base (desbordamiento de `daily_sent + amount`); Verus sí.
- `M52` y `M53` mueren por una aserción de la demostración, no por una postcondición.
- **11 de los 23 ítems** que Verus reporta como verificados son código derivado o auxiliar (`clone` y `fmt` generados por `derive`); el trabajo sustantivo está en las 6 funciones `exec` y 3 lemas del código escrito a mano.
- La **interfaz web** no tiene pruebas de extremo a extremo automatizadas (solo las del formateo de montos y una revisión visual manual).
- Contraseñas de demostración con SHA-256 + sal (no aptas para producción); sin idempotencia de reintentos; un solo proceso con cerrojo global.
- Verus `0.2026.11.29` exige el toolchain `1.100.0` para `cargo verus`; el resto de la aplicación compila con Rust estable.
