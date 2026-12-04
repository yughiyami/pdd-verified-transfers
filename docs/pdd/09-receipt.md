# 09 - Recibo PDD (`pdd-ship`)

> Generado automáticamente por `scripts/pdd_stats.py docs` a partir de ejecuciones reales. No editar a mano.

**Rama:** `pdd/verified-transfers`  |  **Verus:** `0.2026.11.29.f823b28`  |  **Generado:** 2026-12-04T06:42:17Z

## Resumen

- Requisitos **formalmente verificados**: 14
- Requisitos **probados empíricamente**: 4
- Requisitos fallidos: 0
- Verus: 23 ítems verificados, 0 errores; 1368 ms (una ejecución); media 1.3147 s, desv. est. 0.086 s (tiempo total reportado por Verus, 10 ejecuciones).
- Mutación: 57/57 mutantes muertos (100.0 %), 38/38 cláusulas con violación observada.
- Pruebas: 60 pasan, 0 fallan; 12000 casos de proptest ejecutados.

## Requisitos

| Req | Título | Estado | Depende de (TCB) |
|---|---|---|---|
| R1 | El dinero solo se mueve si y solo si se cumplen las condiciones de negocio | **FORMALLY VERIFIED** | — |
| R2 | Fondos suficientes: el origen nunca queda en negativo | **FORMALLY VERIFIED** | — |
| R3 | El dinero total del banco nunca cambia en una transferencia | **FORMALLY VERIFIED** | TC-STORE |
| R4 | Solo el dueño de una cuenta activa puede enviar desde ella | **FORMALLY VERIFIED** | TC-AUTH |
| R5 | Un rechazo no deja rastro (atomicidad lógica) | **FORMALLY VERIFIED** | TC-STORE |
| R6 | Cada transferencia aceptada deja exactamente un asiento correcto | **FORMALLY VERIFIED** | TC-IDGEN, TC-CLOCK, TC-STORE |
| R7 | No se permiten montos nulos ni auto-transferencias | **FORMALLY VERIFIED** | — |
| R8 | Las cuentas congeladas no envían ni reciben | **FORMALLY VERIFIED** | — |
| R9 | Límite diario inclusivo y contador exacto | **FORMALLY VERIFIED** | TC-CLOCK |
| R10 | El saldo del destino nunca desborda | **FORMALLY VERIFIED** | TC-STORE |
| R11 | El error devuelto es la primera condición que falla (precedencia) | **FORMALLY VERIFIED** | TC-ERRMAP |
| R12 | Solo cambian las dos cuentas involucradas | **FORMALLY VERIFIED** | — |
| R13 | Depósito y retiro: el total cambia exactamente en el monto | **FORMALLY VERIFIED** | — |
| R14 | La búsqueda de cuenta por id es correcta | **FORMALLY VERIFIED** | — |
| R15 | Las sesiones: solo un token vigente emitido a un usuario lo autentica | **EMPIRICALLY TESTED** | TC-AUTH |
| R16 | La persistencia en SQLite es atómica y fiel | **EMPIRICALLY TESTED** | TC-STORE |
| R17 | Reloj, ventana diaria e ids de asiento | **EMPIRICALLY TESTED** | TC-CLOCK, TC-IDGEN |
| R18 | Mapeo HTTP/JSON y de errores fiel e inyectivo | **EMPIRICALLY TESTED** | TC-HTTP, TC-ERRMAP |

## Piezas de confianza (TCB)

| Tarjeta | Pieza | Estado | Pruebas |
|---|---|---|---|
| TC-STORE | SQLite load/persist (transacción atómica) | TESTED | 4 pruebas |
| TC-AUTH | Autenticación y sesiones | TESTED | 8 pruebas |
| TC-CLOCK | Reloj y ventana diaria | TESTED | 5 pruebas |
| TC-IDGEN | Generación de ids de asiento | TESTED | 5 pruebas |
| TC-HTTP | Mapeo HTTP/JSON | TESTED | 5 pruebas |
| TC-ERRMAP | Mapeo de errores | TESTED | 5 pruebas |

## Supuestos y límites

- Los resultados formales valen **bajo los contratos del entorno confiable** (`Env`): sesión, reloj, ids, SQLite atómico. Esos contratos se prueban, no se demuestran.
- La interfaz web (HTML/CSS/JS) no está verificada ni cubierta por pruebas de extremo a extremo automatizadas; solo la lógica pura de formato de montos tiene pruebas unitarias.
- Las contraseñas de demostración usan SHA-256 con sal: no es almacenamiento apto para producción.
- El saldo máximo es `i64::MAX` centavos (límite del almacén), decisión registrada en `02-decisions.md`.
