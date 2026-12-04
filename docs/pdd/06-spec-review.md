# 06 - Revisión de la especificación

Quinto paso del flujo: antes de demostrar nada, una persona revisora debe poder leer **qué dicen** las cláusulas `ensures` y compararlas con la intención. Aquí se imprimen en lenguaje natural junto al código y se registran dos pasadas de revisión independientes.

> **Honestidad sobre el proceso:** las dos pasadas las realizó el mismo agente en dos sesiones de trabajo con instrucciones distintas (no hubo una segunda persona ni un segundo modelo). Sirven para detectar huecos, no sustituyen la revisión humana, que queda **pendiente**.

## 1. Cláusulas en lenguaje natural

Convención: `old(x)` es el valor al entrar, `final(x)` el valor al salir; `r` es el resultado. Líneas: `verified/src/ops.rs` y `verified/src/handler.rs` (las líneas exactas están en `03-intent-map.md`).

### Decisión pura: `decide_transfer`

| Cláusula | Código (resumen) | En español |
|---|---|---|
| **DT01** | `r is Ok <==> spec_allowed(...)` | La decisión es "sí" exactamente cuando se cumplen *todas* estas condiciones: monto > 0, ambos índices válidos, origen ≠ destino, el invocador es dueño del origen, origen y destino activos, saldo origen ≥ monto, `enviado_hoy + monto ≤ límite`, `saldo_destino + monto ≤ MAX_BALANCE`. |
| **DT02** | `r is Err ==> Some(err) == spec_first_error(...)` | Si dice "no", el error es la **primera** condición que falla según la precedencia fija de D10. |

### Transferencia: `transfer`

| Cláusula | Código (resumen) | En español |
|---|---|---|
| **T01** | `r is Ok <==> spec_allowed(old...)` | Igual que DT01, ahora para la operación completa. |
| **T02** | `r is Err ==> Some(err) == spec_first_error(old...)` | El error es el primero que falla. |
| **T03** | `final(bank).daily_limit == old(bank).daily_limit` | El límite diario nunca cambia. |
| **T04** | `r is Err ==> final.accounts == old.accounts` | Si falla, **todas** las cuentas quedan idénticas. |
| **T05** | `r is Err ==> final.ledger == old.ledger` | Si falla, el libro mayor queda idéntico. |
| **T06** | `r is Ok ==> final.accounts.len() == old.accounts.len()` | Si tiene éxito, no aparecen ni desaparecen cuentas. |
| **T07** | `final[from].balance == old[from].balance - amount` | El origen pierde exactamente el monto. |
| **T08** | `final[to].balance == old[to].balance + amount` | El destino gana exactamente el monto. |
| **T09** | `final[from].daily_sent == old[from].daily_sent + amount` | El contador diario del origen crece exactamente el monto. |
| **T10** | `final[from].{id, owner, active} == old[from].{...}` | El origen conserva identidad, titular y estado. |
| **T11** | `final[to].{id, owner, active, daily_sent} == old[to].{...}` | El destino conserva todo salvo el saldo. |
| **T12** | `forall i ∉ {from, to}: final[i] == old[i]` | Ninguna otra cuenta se toca. |
| **T13** | `total(final.accounts) == total(old.accounts)` | La suma de todos los saldos no cambia (se apoya en `lemma_total_conserved_by_transfer`). |
| **T14** | `final.ledger.len() == old.ledger.len() + 1` | Se agrega exactamente una entrada al libro mayor. |
| **T15** | `final.ledger.take(old.len) == old.ledger` | Las entradas anteriores no se alteran (solo se agrega). |
| **T16** | `final.ledger.last() == LedgerEntry {entry_id, from_id, to_id, amount, timestamp}` | La entrada nueva registra exactamente esta transferencia. |

### Depósito, retiro y búsqueda

| Cláusula | En español |
|---|---|
| **D01-D02** | Depositar tiene éxito si y solo si monto > 0, cuenta existente, activa y sin desbordar; el error es el primero que falla. |
| **D03-D04** | En error nada cambia; el libro y el límite nunca se tocan. |
| **D05-D06** | En éxito cambia exactamente una cuenta, por exactamente el monto; el total del banco crece exactamente el monto. |
| **W01-W06** | Equivalentes para retirar (exige titular, cuenta activa y saldo suficiente); el total decrece exactamente el monto. |
| **F01** | Si `find_account` devuelve una posición, ahí hay una cuenta con ese id. |
| **F02** | Si devuelve `None`, ninguna cuenta tiene ese id. |

### Handler verificado: `handle_transfer<E: Env>`

| Cláusula | En español |
|---|---|
| **H01** | Si algo falla (sesión, almacén, núcleo), el estado **persistido** queda exactamente como estaba. |
| **H02** | Con un token sin usuario no se mueve dinero: el resultado es `Unauthenticated`. |
| **H03** | Si hay éxito, había un usuario autenticado `u` y existen dos posiciones con los ids pedidos para las que se cumplen todas las condiciones de negocio con `caller = u` (en particular, `u` es dueño del origen). |
| **H04** | La suma de saldos persistida no cambia. |
| **H05** | El almacén gana exactamente una entrada: la que se devuelve. |
| **H06** | La entrada devuelta registra el monto y las cuentas pedidos. |

## 2. Pasada A: de la especificación hacia la intención

Instrucción: "leer solo las cláusulas, sin mirar el código, y decir qué comportamiento permiten".

| Observación | Veredicto | Resolución |
|---|---|---|
| A-1. `T01` incluye `saldo_destino + monto ≤ MAX_BALANCE` con `MAX_BALANCE = i64::MAX`, no `u64::MAX`. | **Desacuerdo con la intención literal** ("no desborda"). | Aceptado y documentado: D2. Es la lectura correcta cuando el almacén guarda enteros con signo. |
| A-2. Ninguna cláusula exige que los `id` de cuenta sean únicos. Con ids repetidos, "la cuenta con ese id" sería ambigua. | **Hueco.** | No se añade una precondición (cargaría a todos los llamadores); se registra como supuesto de TC-STORE (`PRIMARY KEY`) y se comprueba con la restricción de SQLite. |
| A-3. `deposit` no recibe `caller`: cualquiera podría acreditar. | **Hueco de alcance.** | D13: no se expone por HTTP; solo se usa para sembrar datos. |
| A-4. `T09` fija el contador pero nada dice cuándo se reinicia. | **Hueco de alcance.** | TC-CLOCK (probado, no demostrado). |
| A-5. `T01` implica que enviar exactamente el saldo completo es válido. | OK con la intención. | Probado con un mutante (`M07`: rechazar saldo == monto). |

## 3. Pasada B: de la intención hacia la especificación

Instrucción: "a partir de `01-intent.md` y `02-decisions.md`, escribir primero la lista de propiedades esperadas y luego marcar cuáles cubren las cláusulas".

| Propiedad esperada | ¿Cubierta? | Observación |
|---|---|---|
| El dinero solo se mueve con fondos suficientes | Sí (`T01`, `T07`) | |
| El total nunca cambia | Sí (`T13`, `H04`) | |
| Solo el titular de una cuenta activa envía | Sí (`T01`, `H02`, `H03`) | |
| Un rechazo no deja rastro | Sí (`T04`, `T05`, `H01`) | La parte *física* depende de `persist` (TC-STORE). |
| El asiento del libro es único e inmutable | Sí (`T14`-`T16`, `H05`) | La unicidad de `entry_id` depende de TC-IDGEN. |
| **Una transferencia aceptada nunca deja un saldo negativo** | **No explícita** | Se deduce: `T07` + `saldo ≥ monto` en `T01`; los saldos son `u64`, no hay negativos posibles. Se acepta sin cláusula nueva. |
| **El estado "congelado" no cambia por una transferencia** | Sí (`T10`, `T11`) | |

## 4. Desacuerdos entre pasadas y resolución

| # | Pasada A | Pasada B | Resolución |
|---|---|---|---|
| 1 | Marca el tope `i64::MAX` como desviación de la intención. | Lo considera implícito en "no desborda". | Se mantiene `MAX_BALANCE` y se documenta (D2); la prueba de integración de desbordamiento lo fija. |
| 2 | Señala unicidad de ids como hueco. | No la había listado como propiedad esperada. | Se registra como supuesto del almacén (TC-STORE), no como cláusula. |
| 3 | `deposit` sin autorización es un hueco. | `deposit` ni siquiera estaba en la intención. | Se mantiene verificado pero fuera de la API (D13). |

**Aprobación de la especificación:** *pendiente de la persona responsable* (no simulada). Ninguna cláusula se debilitó para lograr que las demostraciones pasaran: ver el historial de `git log -- verified/src` y `07-build-plan.md`.
