# 05 - Tarjetas de confianza (Trusted Computing Base)

Todo lo que Verus **asume** y no demuestra. La frontera es el `trait Env` de `verified/src/handler.rs`: sus contratos `ensures` son el supuesto formal; `backend/src/trusted/*.rs` es la implementación confiable. Cada tarjeta tiene una prueba Given/When/Then; el estado pasa de *planned* a *passed* solo cuando la ejecución real lo confirma (tabla generada al final).

**Estado de firma de todas las tarjetas:** pendiente de la persona responsable (revisión humana no simulada).

---

## TC-STORE - SQLite load / persist (transacción atómica)

- **Código:** `backend/src/trusted/store.rs` (`load_bank`, `persist_bank`, `SqliteEnv::{load, persist}`).
- **Contrato asumido (en `Env`):**
  - `load`: `r is Ok ==> r->Ok_0@ == committed()` y no cambia `committed()`.
  - `persist`: `r is Ok ==> committed() == b@`; `r is Err ==> committed() == old(committed())`.
- **Supuestos adicionales documentados:** (1) el servidor mantiene un cerrojo exclusivo entre `load` y `persist`; (2) `accounts.id` es `PRIMARY KEY` (ids únicos: el núcleo no exige unicidad, la búsqueda devuelve la primera coincidencia); (3) todo saldo cabe en `i64` (`CHECK balance >= 0`; el núcleo ya impone `MAX_BALANCE = i64::MAX`).
- **Riesgo si se rompe:** pérdida o duplicación de dinero tras un fallo parcial.
- **Given/When/Then:**
  - *Given* un estado confirmado, *When* se hace `load`, *Then* devuelve exactamente ese estado (`given_committed_state_when_load_then_returns_exactly_it`).
  - *Given* un banco modificado, *When* `persist` y luego `load`, *Then* se obtiene el mismo banco (`given_modified_bank_when_persist_then_load_returns_the_same_bank`).
  - *Given* un fallo a mitad de la transacción (trigger que aborta el INSERT del asiento tras actualizar cuentas), *When* `persist`, *Then* no queda nada confirmado (`given_failure_midway_when_persist_then_nothing_is_committed`).
  - *Given* una cuenta desconocida, *When* `persist`, *Then* error y rollback (`given_unknown_account_when_persist_then_error_and_rollback`).

## TC-AUTH - Autenticación y sesiones

- **Código:** `backend/src/trusted/auth.rs` (`verify_credentials`, `create_session`, `lookup_session`).
- **Contrato asumido (en `Env`):** `authenticate(token) == session_user(token@)`; `session_user` es `Some(u)` solo para un token emitido a `u` y vigente. Falla cerrado: cualquier error de BD produce "sin sesión".
- **Riesgo si se rompe:** suplantación; el núcleo confiaría en un `caller` falso.
- **Given/When/Then:** credenciales válidas/incorrectas, token emitido, desconocido, expirado, cerrado (logout), y esquema roto (falla cerrado) en `trusted::auth::tests`; `given_expired_session_when_transfer_then_401` en la API.
- **Límite:** contraseñas con SHA-256 + sal, solo de demostración.

## TC-CLOCK - Reloj y ventana diaria

- **Código:** `backend/src/trusted/clock.rs`, `SqliteEnv::rollover_daily_counters`.
- **Contrato asumido:** `now()` es la hora real en ms; el contador `daily_sent` se reinicia cuando cambia el día UTC. El núcleo recibe el `timestamp` como dato.
- **Riesgo si se rompe:** el límite diario no se renueva o se renueva antes de tiempo.
- **Given/When/Then:** reloj de sistema monótono; reloj fijo que cruza medianoche; `given_new_day_when_rollover_then_daily_counters_reset`; `given_daily_limit_boundary_when_transfer_then_exact_limit_ok_and_one_more_cent_rejected` (incluye el cambio de día).

## TC-IDGEN - Generación de ids de asiento

- **Código:** `backend/src/trusted/idgen.rs`.
- **Contrato asumido (en `Env`):** `next_entry_id` devuelve un id distinto de todo `entry_id` confirmado y no cambia `committed()`.
- **Riesgo si se rompe:** asientos con ids repetidos (la columna es `UNIQUE`: el INSERT fallaría y `persist` revertiría).
- **Given/When/Then:** libro vacío -> 1; libro con ids 1, 5, 9 -> 10 y no usado; transferencias concurrentes producen ids únicos.

## TC-HTTP - Mapeo HTTP/JSON

- **Código:** `backend/src/trusted/http_map.rs` (`parse_transfer`, DTOs con `deny_unknown_fields`) y `backend/src/routes.rs`.
- **Contrato asumido:** los números que recibe el handler verificado son exactamente los del JSON; se rechazan negativos, decimales, cadenas, campos extra y enteros > `u64::MAX`.
- **Riesgo si se rompe:** el servidor transfiere un monto distinto del pedido.
- **Given/When/Then:** `given_wellformed_json_when_parsed_then_numbers_are_preserved`, `given_negative_float_string_or_extra_field_when_parsed_then_rejected`, `given_malformed_body_when_transfer_then_400`.

## TC-ERRMAP - Mapeo de errores

- **Código:** `backend/src/trusted/http_map.rs` (`error_code`, `error_status`, `error_message`) y `frontend/js/messages.js`.
- **Contrato asumido:** cada variante de error del núcleo se traduce a **un** código estable y distinto; el `match` es exhaustivo (el compilador obliga a cubrir variantes nuevas).
- **Riesgo si se rompe:** la persona ve un mensaje equivocado (el dinero no se ve afectado).
- **Given/When/Then:** `given_every_error_variant_when_mapped_then_codes_are_distinct`, `given_every_error_variant_when_mapped_then_status_is_a_client_or_server_error`, `given_each_rejection_when_transfer_then_expected_status_code_and_state_untouched`.

---

## Contratos formales asumidos (copiados del código)

Los 5 métodos del trait `Env` (`authenticate`, `now`, `next_entry_id`, `load`, `persist`) están en `verified/src/handler.rs`; allí se marcan con el prefijo `TCB-n`. Si se cambia la implementación en `backend/src/trusted/`, hay que volver a revisar este documento.

## Estado de las pruebas de cada tarjeta (generado)

<!-- GENERATED:trust-cards:BEGIN -->
| Tarjeta | Pieza | Prueba Given/When/Then | Plan | Resultado real |
|---|---|---|---|---|
| TC-STORE | SQLite load/persist (transacción atómica) | `given_committed_state_when_load_then_returns_exactly_it` | planned | **passed** |
| TC-STORE | SQLite load/persist (transacción atómica) | `given_failure_midway_when_persist_then_nothing_is_committed` | planned | **passed** |
| TC-STORE | SQLite load/persist (transacción atómica) | `given_modified_bank_when_persist_then_load_returns_the_same_bank` | planned | **passed** |
| TC-STORE | SQLite load/persist (transacción atómica) | `given_unknown_account_when_persist_then_error_and_rollback` | planned | **passed** |
| TC-AUTH | Autenticación y sesiones | `given_closed_schema_when_lookup_then_fails_closed` | planned | **passed** |
| TC-AUTH | Autenticación y sesiones | `given_expired_session_when_transfer_then_401` | planned | **passed** |
| TC-AUTH | Autenticación y sesiones | `given_expired_token_when_lookup_then_none` | planned | **passed** |
| TC-AUTH | Autenticación y sesiones | `given_issued_token_when_lookup_then_returns_its_user` | planned | **passed** |
| TC-AUTH | Autenticación y sesiones | `given_logged_out_token_when_lookup_then_none` | planned | **passed** |
| TC-AUTH | Autenticación y sesiones | `given_unknown_token_when_lookup_then_none` | planned | **passed** |
| TC-AUTH | Autenticación y sesiones | `given_valid_credentials_when_verify_then_returns_user` | planned | **passed** |
| TC-AUTH | Autenticación y sesiones | `given_wrong_password_when_verify_then_none` | planned | **passed** |
| TC-CLOCK | Reloj y ventana diaria | `given_empty_ledger_when_next_id_then_returns_one` | planned | **passed** |
| TC-CLOCK | Reloj y ventana diaria | `given_fixed_clock_when_advanced_past_midnight_then_day_increments` | planned | **passed** |
| TC-CLOCK | Reloj y ventana diaria | `given_ledger_with_entries_when_next_id_then_id_is_unused` | planned | **passed** |
| TC-CLOCK | Reloj y ventana diaria | `given_new_day_when_rollover_then_daily_counters_reset` | planned | **passed** |
| TC-CLOCK | Reloj y ventana diaria | `given_system_clock_when_read_twice_then_time_does_not_go_backwards` | planned | **passed** |
| TC-IDGEN | Generación de ids de asiento | `given_empty_ledger_when_next_id_then_returns_one` | planned | **passed** |
| TC-IDGEN | Generación de ids de asiento | `given_fixed_clock_when_advanced_past_midnight_then_day_increments` | planned | **passed** |
| TC-IDGEN | Generación de ids de asiento | `given_ledger_with_entries_when_next_id_then_id_is_unused` | planned | **passed** |
| TC-IDGEN | Generación de ids de asiento | `given_new_day_when_rollover_then_daily_counters_reset` | planned | **passed** |
| TC-IDGEN | Generación de ids de asiento | `given_system_clock_when_read_twice_then_time_does_not_go_backwards` | planned | **passed** |
| TC-HTTP | Mapeo HTTP/JSON | `given_every_error_variant_when_mapped_then_codes_are_distinct` | planned | **passed** |
| TC-HTTP | Mapeo HTTP/JSON | `given_every_error_variant_when_mapped_then_status_is_a_client_or_server_error` | planned | **passed** |
| TC-HTTP | Mapeo HTTP/JSON | `given_malformed_body_when_transfer_then_400` | planned | **passed** |
| TC-HTTP | Mapeo HTTP/JSON | `given_negative_float_string_or_extra_field_when_parsed_then_rejected` | planned | **passed** |
| TC-HTTP | Mapeo HTTP/JSON | `given_wellformed_json_when_parsed_then_numbers_are_preserved` | planned | **passed** |
| TC-ERRMAP | Mapeo de errores | `given_every_error_variant_when_mapped_then_codes_are_distinct` | planned | **passed** |
| TC-ERRMAP | Mapeo de errores | `given_every_error_variant_when_mapped_then_status_is_a_client_or_server_error` | planned | **passed** |
| TC-ERRMAP | Mapeo de errores | `given_malformed_body_when_transfer_then_400` | planned | **passed** |
| TC-ERRMAP | Mapeo de errores | `given_negative_float_string_or_extra_field_when_parsed_then_rejected` | planned | **passed** |
| TC-ERRMAP | Mapeo de errores | `given_wellformed_json_when_parsed_then_numbers_are_preserved` | planned | **passed** |
<!-- GENERATED:trust-cards:END -->
