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
(se genera con `scripts/run-all.sh`)
<!-- GENERATED:intent-map:END -->

## Cómo leer la tabla

- **FORMALLY VERIFIED**: la cláusula existe, Verus la demuestra, las pruebas asociadas pasan y al menos un mutante viola exactamente esa cláusula (no es vacua).
- **EMPIRICALLY TESTED**: no hay cláusula; la propiedad depende de una pieza confiable y se cubre con pruebas.
- Un requisito formal puede **depender** de piezas confiables (columna "Depende de" en `09-receipt.md`): la demostración vale bajo sus contratos.
