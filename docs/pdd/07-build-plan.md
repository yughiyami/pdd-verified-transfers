# 07 - Plan de construcción

Siete tareas, en el orden en que se ejecutaron. Cada tarea sigue el ciclo del flujo: **implementar -> `verus` -> pruebas de lo confiable -> revisión de huecos**. La columna "Evidencia" apunta a artefactos reproducibles (`scripts/run-all.sh` los regenera).

| # | Tarea | Implementar | Verificar con Verus | Pruebas de lo confiable | Revisión de huecos | Evidencia |
|---|---|---|---|---|---|---|
| 1 | **Modelo y lema de conservación** (`model.rs`) | Tipos `Account`, `LedgerEntry`, `Bank`; `total` recursivo; `MAX_BALANCE` | `lemma_total_update`, `lemma_total_conserved_by_transfer` | - (todo es verificado) | El primer intento del lema fallaba porque exigía los saldos nuevos como función del monto; se **generalizó** a `new_from/new_to` (no se debilitó ninguna cláusula de `transfer`) | `results/verify.json` |
| 2 | **Decisión pura** (`ops.rs`: `spec_allowed`, `spec_first_error`, `decide_transfer`) | Cadena de comprobaciones con `u128` para límite y desbordamiento | `DT01`, `DT02` y `lemma_allowed_iff_no_error` | - | Se añadió `MAX_BALANCE = i64::MAX` al descubrir el límite de SQLite (D2) | `results/verify.json` |
| 3 | **Transferencia, depósito, retiro, búsqueda** (`ops.rs`) | `transfer` con 16 cláusulas; `deposit`/`withdraw`; `find_account` con invariante de bucle | `T01..T16`, `D01..D06`, `W01..W06`, `F01..F02` | Pruebas de ejemplo (7) y de propiedades con 10 000 casos (7 propiedades, oráculo independiente) | Se quitaron aserciones de prueba redundantes para que cada mutante muera por **su** cláusula | `verified/tests`, `results/tests.json` |
| 4 | **Handler y contrato `Env`** (`handler.rs`) | `handle_transfer<E: Env>`: autenticar, cargar, núcleo, persistir | `H01..H06` | Existencial de `H03` resuelto con testigos (`find_account`) | El orden de las operaciones queda demostrado; el contrato de `Env` es lo que se asume | `results/verify.json` |
| 5 | **Piezas confiables** (`backend/src/trusted/*`) | SQLite (`store.rs`), sesiones (`auth.rs`), reloj, ids, mapeo HTTP y de errores | Verus **no** las comprueba | 20 pruebas unitarias Given/When/Then (`05-trust-cards.md`) + 2 000 casos aleatorios por la tubería `SqliteEnv` + `handle_transfer` | Bug encontrado por las pruebas: el tope `u64::MAX` no cabía en SQLite -> `MAX_BALANCE` (D2) | `results/tests.json` |
| 6 | **API, semilla y frontend** (`routes.rs`, `seed.rs`, `frontend/`) | Endpoints, usuarios semilla, UI en español | - | 17 pruebas de integración HTTP; 4 pruebas de montos en el navegador (`node:test`) | Sin pruebas de extremo a extremo del navegador (limitación) | `results/tests.json` |
| 7 | **Mutación, línea base y recibo** | `scripts/mutants.py` (57 mutantes), `baseline_bugs.py` (7 errores), `pdd_stats.py` | Cada mutante debe ser rechazado por Verus | Se comprueba que la versión sin mutar verifica | Cada cláusula fue violada por >= 1 mutante (cobertura de cláusulas) | `results/mutation.json`, `results/baseline.json`, `results/summary.json` |

## Honestidad sobre el orden real

- Antes de la tarea 1 se hizo un **prototipo de viabilidad** (para saber si esta versión de Verus soportaba traits con `spec fn` abstractas y `final()/old()`). Ese prototipo escribió código antes de que existieran los documentos 01-06, es decir, **el orden del flujo PDD no se respetó estrictamente**. Los documentos 01-06 se redactaron después y recogen las decisiones realmente tomadas.
- La repetición del flujo es manual: no hay agentes PDD Kit; un único agente actuó como autor y como revisor (véase `06-spec-review.md`).

## Reglas que se respetaron

1. Ninguna cláusula `ensures` se debilitó para lograr que una demostración pasara. Cuando una demostración falló, se cambió el código, el lema o la estructura de la demostración.
2. El código de `verified/src` es el **mismo** que ejecuta el servidor (dependencia por ruta).
3. Todo lo asumido está en `05-trust-cards.md`.
