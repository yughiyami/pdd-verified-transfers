# 08 - Informe de mutación (`pdd-mutate`)

Pregunta que responde: **¿las cláusulas `ensures` realmente detectan errores, o son vacuas?**

## Método

- `scripts/mutants.py` define mutantes: cada uno cambia **solo código ejecutable** de `verified/src` (nunca debilita un contrato) para introducir un error realista (omitir una comprobación, `>` por `>=`, olvidar actualizar un campo, etc.).
- `scripts/mutate.py` copia el código a `.mutants/<id>`, ejecuta Verus y **exige que lo rechace**. Un mutante que Verus acepta es un **superviviente** y señalaría una especificación demasiado débil.
- Se registra, además, qué cláusula `ensures` exacta fue violada (según el mensaje de Verus), para comprobar que cada cláusula tiene al menos un mutante que la viola.
- Resultado completo en `results/mutation.json`. Para reproducir: `bash scripts/mutate.sh`.

## Resultados (generado)

<!-- GENERATED:mutation:BEGIN -->
- Mutantes plantados: **57**; muertos (Verus rechaza): **57**; sobrevivientes: **0**; inválidos: **0**.
- Puntaje de mutación: **100.0 %**. Cláusulas `ensures` con al menos una violación observada: **38/38**.

| Mutante | Bug plantado | Cláusulas objetivo | Violadas (observado) | Otros rechazos de Verus | Resultado |
|---|---|---|---|---|---|
| M01 | frozen destination is not checked in the decision | DT01, T01 | DT01, DT02 | — | killed |
| M02 | daily limit off by one (exact limit rejected) | DT01, T01 | DT01, DT02 | — | killed |
| M03 | self-transfer allowed (no from != to check) | DT01, T01, T13 | DT01, DT02 | — | killed |
| M04 | ownership is not checked: anyone can send from any account | DT01, T01 | DT01, DT02 | — | killed |
| M05 | frozen source account can still send | DT01, T01 | DT01, DT02 | — | killed |
| M06 | destination overflow is not checked | DT01, T01 | DT01 | — | killed |
| M07 | insufficient-funds check off by one (cannot send the full balance) | DT01, T01 | DT01, DT02 | — | killed |
| M08 | zero-amount transfers are accepted | DT01, T01 | DT01, DT02 | — | killed |
| M09 | wrong error variant for a non-owner | DT02, T02 | DT02 | — | killed |
| M10 | wrong error variant for insufficient funds | DT02, T02 | DT02 | — | killed |
| M11 | bounds check uses && instead of || (out-of-range index) | DT01, DT02, T01 | DT01, DT02 | precondition not satisfied | killed |
| M12 | error precedence swapped: destination frozen reported before source frozen | DT02, T02 | DT02 | — | killed |
| M13 | transfer overwrites the daily limit | T03 | T03 | — | killed |
| M14 | error path partially mutates the source account | T04 | T04 | — | killed |
| M15 | error path appends a ledger entry for a failed transfer | T05 | T05 | — | killed |
| M16 | a phantom account is appended on success | T06, T12 | T06, T13 | — | killed |
| M17 | source is never debited (money created) | T07, T13 | T07 | precondition not satisfied | killed |
| M18 | destination is never credited (money destroyed) | T08, T13 | T08 | precondition not satisfied | killed |
| M19 | daily counter not updated (limit can be bypassed by repetition) | T09 | T09 | — | killed |
| M20 | source account takes the destination's id | T10 | T10 | — | killed |
| M21 | destination's daily counter is reset by an incoming transfer | T11 | T11 | — | killed |
| M22 | receiving money freezes the destination account | T11 | T11 | — | killed |
| M23 | collateral damage: a bystander account's counter is reset | T12 | T12, T13 | possible arithmetic underflow/overflow | killed |
| M24 | one-cent fee silently skimmed from every transfer | T13, T08 | T08 | precondition not satisfied | killed |
| M25 | ledger entry is never appended | T14, T15, T16 | T14, T16 | — | killed |
| M26 | ledger entry appended twice | T14 | T14 | — | killed |
| M27 | history is rewritten: first ledger entry amount is zeroed | T15 | T15 | — | killed |
| M28 | ledger entry records a zero timestamp | T16 | T16 | — | killed |
| M29 | ledger entry has source and destination swapped | T16 | T16 | — | killed |
| M30 | ledger entry records the wrong amount | T16 | T16 | — | killed |
| M31 | deposit into a frozen account is allowed | D01 | D01, D02 | — | killed |
| M32 | deposit reports the wrong error variant for a frozen account | D02 | D02 | — | killed |
| M33 | deposit overflow path wipes the balance before failing | D03 | D03 | — | killed |
| M34 | deposit silently writes a ledger entry | D04 | D04 | — | killed |
| M35 | deposit credits nothing | D05, D06 | D05, D06 | — | killed |
| M36 | deposit skims one cent | D06, D05 | D05, D06 | — | killed |
| M37 | deposit overflow is not checked | D01 | D01 | possible arithmetic underflow/overflow | killed |
| M38 | withdraw does not check the owner | W01 | W01, W02 | — | killed |
| M39 | withdraw cannot take the full balance (off by one) | W01 | W01, W02 | — | killed |
| M40 | withdraw reports the wrong error variant for a frozen account | W02 | W02 | — | killed |
| M41 | withdraw insufficient-funds path zeroes the balance before failing | W03 | W03 | — | killed |
| M42 | withdraw silently writes a ledger entry | W04 | W04 | — | killed |
| M43 | withdraw debits nothing | W05, W06 | W05, W06 | — | killed |
| M44 | withdraw refunds one cent too many | W06, W05 | W05, W06 | — | killed |
| M45 | lookup returns position 0 instead of the matching position | F01 | F01 | — | killed |
| M46 | lookup never inspects the last account | F02 | F02 | possible arithmetic underflow/overflow | killed |
| M47 | handler reports failure although the transaction was committed | H01 | H01 | — | killed |
| M48 | unauthenticated requests proceed as anonymous user 0 | H02, H03 | H02, H03 | — | killed |
| M49 | handler passes the source account id as the caller | H03 | H03 | — | killed |
| M50 | handler returns a receipt with a wrong amount | H05, H06 | H05, H06 | — | killed |
| M51 | handler returns a receipt with source and destination swapped | H05, H06 | H05, H06 | — | killed |
| M52 | destination resolved with the source id | H03 | — | assertion failed | killed |
| M53 | source resolved with the destination id | H04, H03 | — | assertion failed | killed |
| M54 | transfer validates a hard-coded amount of 1 cent instead of the requested amount | T01 | T01, T02 | possible arithmetic underflow/overflow | killed |
| M56 | transfer skips the decision entirely and always moves money | T01, T02 | T01, T07, T08, T09, T10, T11 | possible arithmetic underflow/overflow, precondition not satisfied | killed |
| M55 | transfer maps every refusal to InsufficientFunds | T02 | T02 | — | killed |
| M57 | handler zeroes the source balance after the verified transfer, before committing | H04 | H04 | — | killed |

Cobertura por cláusula:

| Cláusula | Mutantes que violan la cláusula |
|---|---|
| `DT01` | M01, M02, M03, M04, M05, M06, M07, M08, M11 |
| `DT02` | M01, M02, M03, M04, M05, M07, M08, M09, M10, M11, M12 |
| `T01` | M54, M56 |
| `T02` | M54, M55 |
| `T03` | M13 |
| `T04` | M14 |
| `T05` | M15 |
| `T06` | M16 |
| `T07` | M17, M56 |
| `T08` | M18, M24, M56 |
| `T09` | M19, M56 |
| `T10` | M20, M56 |
| `T11` | M21, M22, M56 |
| `T12` | M23 |
| `T13` | M16, M23 |
| `T14` | M25, M26 |
| `T15` | M27 |
| `T16` | M25, M28, M29, M30 |
| `D01` | M31, M37 |
| `D02` | M31, M32 |
| `D03` | M33 |
| `D04` | M34 |
| `D05` | M35, M36 |
| `D06` | M35, M36 |
| `W01` | M38, M39 |
| `W02` | M38, M39, M40 |
| `W03` | M41 |
| `W04` | M42 |
| `W05` | M43, M44 |
| `W06` | M43, M44 |
| `F01` | M45 |
| `F02` | M46 |
| `H01` | M47 |
| `H02` | M48 |
| `H03` | M48, M49 |
| `H04` | M57 |
| `H05` | M50, M51 |
| `H06` | M50, M51 |
<!-- GENERATED:mutation:END -->

## Lectura honesta de los resultados

- Un puntaje del 100 % **no prueba que la especificación sea completa**: solo prueba que ningún error de los 57 que se nos ocurrió plantar sobrevive. Un error que no imaginamos puede seguir sin cobertura.
- Los mutantes los diseñó el mismo agente que escribió las cláusulas. Un mutante independiente (otra persona, o una herramienta de mutación automática) aportaría más confianza.
- Dos mutantes (`M52`, `M53`) mueren por una aserción de la demostración (el testigo del existencial de `H03`) y no por una postcondición: se ven en la columna "Otros rechazos de Verus". Verus los rechaza igualmente, pero no atribuyen la muerte a una cláusula `ensures`.
- Los mutantes de las piezas confiables (SQLite, reloj, etc.) **no** aplican: Verus no las comprueba. Su equivalente son las pruebas Given/When/Then de `05-trust-cards.md`.
