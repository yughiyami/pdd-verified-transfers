# 03 - Mapa de intención

Cada requisito `R1..R18` se enlaza con (a) la cláusula Verus `ensures` que lo expresa (archivo:línea), (b) las pruebas que lo ejercitan y (c) los mutantes (errores plantados) que demuestran que la cláusula no es vacua. La tabla se **regenera** desde los resultados reales con `scripts/pdd_stats.py docs`; las fuentes de verdad son `docs/pdd/requirements.json` y las etiquetas `// [Txx]` del código.

```mermaid
flowchart LR
    I1["Intención 1<br/>fondos suficientes +<br/>total constante"] --> R1 & R2 & R3 & R5 & R6 & R7 & R9 & R10 & R11 & R12 & R13 & R14
    I2["Intención 2<br/>solo el titular de una<br/>cuenta activa envía"] --> R4 & R8 & R15

    R1 --> C1["DT01 / T01<br/>ops.rs"]
    R2 --> C2["T01, T07"]
    R3 --> C3["T13, H04<br/>lema de conservación"]
    R4 --> C4["T01, H02, H03"]
    R5 --> C5["T04, T05, H01"]
    R6 --> C6["T14-T16, H05, H06"]
    R7 & R8 & R10 & R11 --> C7["T01, T02, DT02"]
    R9 --> C9["T01, T09"]
    R12 --> C12["T06, T10-T12"]
    R13 --> C13["D01-D06, W01-W06"]
    R14 --> C14["F01, F02"]

    C1 & C2 & C3 & C4 & C5 & C6 & C7 & C9 & C12 & C13 & C14 --> V(["Verus: verificado"])
    V --> M{{"Mutación: cada cláusula<br/>violada por >= 1 mutante"}}

    R15 --> T15["TC-AUTH: pruebas Given/When/Then"]
    R16 --> T16["TC-STORE: rollback probado"]
    R17 --> T17["TC-CLOCK, TC-IDGEN"]
    R18 --> T18["TC-HTTP, TC-ERRMAP"]
    T15 & T16 & T17 & T18 --> E(["Probado empíricamente"])
```

<!-- GENERATED:intent-map:BEGIN -->
| Req | Estado | Cláusulas ensures (archivo:línea) | Pruebas | Mutantes que la matan |
|---|---|---|---|---|
| **R1** | FORMALLY VERIFIED | `DT01` verified/src/ops.rs:95<br>`T01` verified/src/ops.rs:155 | `given_funds_when_transfer_then_money_moves_and_ledger_has_one_entry`<br>`given_each_failing_condition_when_transfer_then_matching_error_and_no_change`<br>`random_operation_sequences_preserve_every_invariant` | M01, M02, M03, M04, M05, M06, M07, M08, M11, M54, M56 |
| **R2** | FORMALLY VERIFIED | `T01` verified/src/ops.rs:155<br>`T07` verified/src/ops.rs:181 | `given_each_failing_condition_when_transfer_then_matching_error_and_no_change`<br>`given_each_rejection_when_transfer_then_expected_status_code_and_state_untouched` | M01, M02, M03, M04, M05, M06, M07, M08, M11, M17, M54, M56 |
| **R3** | FORMALLY VERIFIED | `T13` verified/src/ops.rs:203<br>`H04` verified/src/handler.rs:103<br>`T08` verified/src/ops.rs:184 | `random_operation_sequences_preserve_every_invariant`<br>`pipeline_conserves_money_and_errors_change_nothing`<br>`given_funds_when_transfer_then_balances_move_and_total_is_conserved`<br>`given_concurrent_transfers_when_all_complete_then_total_is_conserved_and_ledger_matches` | M03, M16, M17, M18, M23, M24, M53, M56, M57 |
| **R4** | FORMALLY VERIFIED | `T01` verified/src/ops.rs:155<br>`H02` verified/src/handler.rs:82<br>`H03` verified/src/handler.rs:86 | `given_each_failing_condition_when_transfer_then_matching_error_and_no_change`<br>`given_unauthenticated_caller_when_transfer_then_401_and_nothing_moves`<br>`given_each_rejection_when_transfer_then_expected_status_code_and_state_untouched` | M01, M02, M03, M04, M05, M06, M07, M08, M11, M48, M49, M52, M53, M54, M56 |
| **R5** | FORMALLY VERIFIED | `T04` verified/src/ops.rs:175<br>`T05` verified/src/ops.rs:177<br>`H01` verified/src/handler.rs:80 | `given_each_failing_condition_when_transfer_then_matching_error_and_no_change`<br>`pipeline_conserves_money_and_errors_change_nothing`<br>`given_each_rejection_when_transfer_then_expected_status_code_and_state_untouched` | M14, M15, M47 |
| **R6** | FORMALLY VERIFIED | `T14` verified/src/ops.rs:205<br>`T15` verified/src/ops.rs:207<br>`T16` verified/src/ops.rs:209<br>`H05` verified/src/handler.rs:105<br>`H06` verified/src/handler.rs:108 | `given_funds_when_transfer_then_money_moves_and_ledger_has_one_entry`<br>`given_transfer_when_listing_history_then_both_parties_see_it_with_direction` | M25, M26, M27, M28, M29, M30, M50, M51 |
| **R7** | FORMALLY VERIFIED | `T01` verified/src/ops.rs:155<br>`T02` verified/src/ops.rs:164 | `given_each_failing_condition_when_transfer_then_matching_error_and_no_change` | M01, M02, M03, M04, M05, M06, M07, M08, M09, M10, M11, M12, M54, M55, M56 |
| **R8** | FORMALLY VERIFIED | `T01` verified/src/ops.rs:155<br>`T02` verified/src/ops.rs:164 | `given_each_failing_condition_when_transfer_then_matching_error_and_no_change`<br>`given_each_rejection_when_transfer_then_expected_status_code_and_state_untouched` | M01, M02, M03, M04, M05, M06, M07, M08, M09, M10, M11, M12, M54, M55, M56 |
| **R9** | FORMALLY VERIFIED | `T01` verified/src/ops.rs:155<br>`T09` verified/src/ops.rs:187 | `given_daily_limit_boundary_when_transfer_then_limit_is_inclusive`<br>`given_daily_limit_boundary_when_transfer_then_exact_limit_ok_and_one_more_cent_rejected` | M01, M02, M03, M04, M05, M06, M07, M08, M11, M19, M54, M56 |
| **R10** | FORMALLY VERIFIED | `T01` verified/src/ops.rs:155<br>`T02` verified/src/ops.rs:164 | `given_destination_near_maximum_when_transfer_then_overflow_error_and_no_change` | M01, M02, M03, M04, M05, M06, M07, M08, M09, M10, M11, M12, M54, M55, M56 |
| **R11** | FORMALLY VERIFIED | `DT02` verified/src/ops.rs:97<br>`T02` verified/src/ops.rs:164 | `given_precedence_conflicts_when_transfer_then_first_failing_condition_wins` | M01, M02, M03, M04, M05, M07, M08, M09, M10, M11, M12, M54, M55, M56 |
| **R12** | FORMALLY VERIFIED | `T06` verified/src/ops.rs:179<br>`T10` verified/src/ops.rs:190<br>`T11` verified/src/ops.rs:194<br>`T12` verified/src/ops.rs:199 | `random_operation_sequences_preserve_every_invariant` | M16, M20, M21, M22, M23, M56 |
| **R13** | FORMALLY VERIFIED | `D01` verified/src/ops.rs:293<br>`D02` verified/src/ops.rs:295<br>`D03` verified/src/ops.rs:297<br>`D04` verified/src/ops.rs:299<br>`D05` verified/src/ops.rs:301<br>`D06` verified/src/ops.rs:309<br>`W01` verified/src/ops.rs:369<br>`W02` verified/src/ops.rs:371<br>`W03` verified/src/ops.rs:378<br>`W04` verified/src/ops.rs:380<br>`W05` verified/src/ops.rs:382<br>`W06` verified/src/ops.rs:390 | `given_deposit_and_withdraw_when_applied_then_total_changes_by_exactly_the_amount` | M31, M32, M33, M34, M35, M36, M37, M38, M39, M40, M41, M42, M43, M44 |
| **R14** | FORMALLY VERIFIED | `F01` verified/src/ops.rs:431<br>`F02` verified/src/ops.rs:433 | `given_ids_when_find_account_then_position_or_none` | M45, M46 |
| **R15** | EMPIRICALLY TESTED | — (confianza TCB) | `given_valid_credentials_when_verify_then_returns_user`<br>`given_wrong_password_when_verify_then_none`<br>`given_issued_token_when_lookup_then_returns_its_user`<br>`given_unknown_token_when_lookup_then_none`<br>`given_expired_token_when_lookup_then_none`<br>`given_logged_out_token_when_lookup_then_none`<br>`given_closed_schema_when_lookup_then_fails_closed`<br>`given_expired_session_when_transfer_then_401` | — |
| **R16** | EMPIRICALLY TESTED | — (confianza TCB) | `given_committed_state_when_load_then_returns_exactly_it`<br>`given_modified_bank_when_persist_then_load_returns_the_same_bank`<br>`given_failure_midway_when_persist_then_nothing_is_committed`<br>`given_unknown_account_when_persist_then_error_and_rollback` | — |
| **R17** | EMPIRICALLY TESTED | — (confianza TCB) | `given_system_clock_when_read_twice_then_time_does_not_go_backwards`<br>`given_fixed_clock_when_advanced_past_midnight_then_day_increments`<br>`given_new_day_when_rollover_then_daily_counters_reset`<br>`given_empty_ledger_when_next_id_then_returns_one`<br>`given_ledger_with_entries_when_next_id_then_id_is_unused` | — |
| **R18** | EMPIRICALLY TESTED | — (confianza TCB) | `given_every_error_variant_when_mapped_then_codes_are_distinct`<br>`given_every_error_variant_when_mapped_then_status_is_a_client_or_server_error`<br>`given_wellformed_json_when_parsed_then_numbers_are_preserved`<br>`given_negative_float_string_or_extra_field_when_parsed_then_rejected`<br>`given_malformed_body_when_transfer_then_400` | — |
<!-- GENERATED:intent-map:END -->

## Cómo leer la tabla

- **FORMALLY VERIFIED**: la cláusula existe, Verus la demuestra, las pruebas asociadas pasan y al menos un mutante viola exactamente esa cláusula (no es vacua).
- **EMPIRICALLY TESTED**: no hay cláusula; la propiedad depende de una pieza confiable y se cubre con pruebas.
- Un requisito formal puede **depender** de piezas confiables (columna "Depende de" en `09-receipt.md`): la demostración vale bajo sus contratos.
