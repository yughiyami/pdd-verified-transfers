# 10 - Antes y después

Comparación entre la implementación **ingenua v0** (la que escribiría alguien con prisa, con siete errores realistas) y la versión **verificada**. Pregunta: ¿qué detectan las pruebas de ejemplo, las pruebas de propiedades y Verus?

## Método

- `baseline/src/naive.rs` es la transferencia ingenua, escrita en el subconjunto de Rust que Verus acepta y con **exactamente las mismas cláusulas `ensures`** (`T01..T16`) que la versión verificada.
- `scripts/baseline_bugs.py` define siete errores (B1..B7). Cada variante `only-Bn` se obtiene a partir del texto **corregido** reintroduciendo un solo error, de modo que cada detección se atribuye a un único error.
- Para cada variante se ejecutan: (1) la suite de **ejemplos** de la línea base (10 pruebas), (2) las **propiedades** con 10 000 casos y el mismo generador que el núcleo verificado, (3) **Verus**.
- Resultado completo en `results/baseline.json`. Para reproducir: `bash scripts/baseline.sh`.

## Resultados (generado)

<!-- GENERATED:before-after:BEGIN -->
- `naive v0` (los 7 bugs juntos) pasa **10/10** pruebas de ejemplo.
- Verus rechaza `naive v0` (cláusulas violadas: T01, T02, T04, T07, T08, T09, T13; otras obligaciones: possible arithmetic underflow/overflow).
- La variante corregida (`reference-fixed`) es **accepted** por Verus y no viola ninguna propiedad.

| Bug | Descripción | Pruebas de ejemplo | Pruebas de propiedades (10 000 casos) | Verus | Cláusulas violadas / obligación |
|---|---|---|---|---|---|
| B1 | Silent wrap-around when crediting the destination | no | SÍ (caso 1) | SÍ | T01, T08, precondition not satisfied |
| B2 | Self-transfer creates money (read-compute-write on the same account) | no | SÍ (caso 1) | SÍ | T01, T02, T07, T09, precondition not satisfied |
| B3 | Daily-limit error is detected AFTER the source was already debited (no rollback) | no | SÍ (caso 4) | SÍ | T02, T04, possible arithmetic underflow/overflow |
| B4 | Daily limit off by one (a transfer reaching exactly the limit is rejected) | no | SÍ (caso 2) | SÍ | T01, T02 |
| B5 | Frozen destination account is never checked | no | SÍ (caso 2) | SÍ | T01, T02 |
| B6 | Daily counter is never updated (limit can be bypassed by repetition) | no | SÍ (caso 1) | SÍ | T09 |
| B7 | Unchecked addition daily_sent + amount can overflow (panic in debug, wrap in release) | no | no | SÍ | possible arithmetic underflow/overflow |

**Totales:** pruebas de ejemplo 0/7, propiedades 6/7, Verus 7/7.
<!-- GENERATED:before-after:END -->

## Lectura honesta

- Los siete errores los eligió el mismo agente que escribió las especificaciones; no es una muestra aleatoria de errores reales.
- Las pruebas de propiedades dependen de los generadores. Un error que el generador casi nunca produce puede escaparse (véase la tabla: no todos los errores se detectan con propiedades); Verus no tiene ese punto ciego porque razona sobre **todas** las entradas.
- Que las pruebas de ejemplo pasen sobre `naive v0` no significa que estuvieran mal escritas: eran las pruebas razonables que se escriben primero. Ese es precisamente el punto.
