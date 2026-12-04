# 02 - Tarjetas de decisión

Cada tarjeta responde una pregunta de [`01-intent.md`](01-intent.md). Formato: pregunta, opciones, respuesta elegida y justificación. **Estado de firma:** las respuestas fueron propuestas y aplicadas por el agente; queda pendiente la confirmación de la persona responsable del proyecto (no se simula ninguna firma humana).

## D1 - "solo si" o "si y solo si"

- **Pregunta:** ¿la transferencia puede rechazarse aunque se cumplan todas las condiciones de negocio?
- **Opciones:** (a) *solo si*: éxito implica condiciones, pero puede haber rechazos arbitrarios; (b) *si y solo si*: éxito equivale a condiciones.
- **Elegida:** **(b) si y solo si.**
- **Justificación:** con (a), una implementación que rechaza todo cumpliría la especificación (trivialmente "segura"). Con (b) se prohíben tanto los falsos positivos (mover dinero sin permiso) como los falsos negativos (negar una transferencia legítima, p. ej. enviar exactamente el saldo completo o llegar exactamente al límite). Es la cláusula `T01`/`DT01`.

## D2 - Desbordamiento del saldo del destino

- **Pregunta:** ¿qué ocurre si `saldo_destino + monto` no cabe?
- **Opciones:** (a) aritmética con envoltura (`wrapping_add`); (b) saturar; (c) rechazar con error `Overflow`; (d) rechazar con tope en `u64::MAX`; (e) rechazar con tope en `i64::MAX`.
- **Elegida:** **(c)+(e): rechazar con `Overflow` si el saldo resultante supera `MAX_BALANCE = i64::MAX` centavos.**
- **Justificación:** (a) y (b) violan la conservación del dinero (es el bug B1 de la línea base). El tope no es `u64::MAX` porque SQLite guarda enteros con signo de 64 bits: lo descubrimos al escribir las pruebas de integración (un saldo entre `i64::MAX` y `u64::MAX` habría pasado el núcleo y fallado al persistir). Se movió el tope al **contrato verificado** (`MAX_BALANCE` en `verified/src/model.rs`) para que lo que el núcleo acepta sea siempre representable por el almacén.

## D3 - Conservación del dinero total

- **Pregunta:** ¿qué significa "el dinero total del banco nunca cambia"?
- **Elegida:** `total(cuentas)` (suma de saldos, en enteros ilimitados) es idéntica antes y después de **toda transferencia aceptada**; deposit/withdraw cambian el total exactamente en `+monto` / `-monto` (dinero que entra o sale del banco, no se expone por la API).
- **Justificación:** definir `total` como función recursiva sobre `Seq<Account>` y demostrar un lema sobre secuencias actualizadas (`lemma_total_update`, `lemma_total_conserved_by_transfer`) evita confiar en aritmética con desbordamiento. Cláusulas `T13`, `H04`, `D06`, `W06`.

## D4 - Transferencia a la misma cuenta

- **Elegida:** rechazar con `SameAccount`.
- **Justificación:** es inofensiva económicamente, pero un patrón "leer-calcular-escribir" ingenuo **crea dinero** al auto-transferirse (bug B2 de la línea base). Prohibirla elimina la clase de errores y simplifica la demostración (índices distintos).

## D5 - Monto cero

- **Elegida:** rechazar con `ZeroAmount`.
- **Justificación:** un asiento de contabilidad de monto cero no tiene significado y ensucia el historial; además la restricción `CHECK (amount > 0)` del almacén lo rechazaría de todos modos.

## D6 - Cuentas congeladas

- **Pregunta:** ¿una cuenta inactiva puede enviar? ¿recibir?
- **Elegida:** una cuenta congelada **no envía** (`SourceFrozen`) y **no recibe** (`DestinationFrozen`).
- **Justificación:** la intención (frase 2) dice "cuenta activa" solo para el origen; ampliar al destino es la lectura conservadora de un congelamiento (p. ej. orden judicial). Es el bug B5 si se omite.

## D7 - Límite diario

- **Elegida:** por cuenta de origen, inclusivo (`enviado_hoy + monto <= límite`), solo cuentan envíos (no recibos); el contador crece exactamente en `monto`; la **ventana diaria** (reinicio a medianoche UTC) la ejecuta una pieza confiable (TC-CLOCK).
- **Justificación:** *inclusivo* evita el off-by-one B4. El reinicio depende del reloj, que no se puede verificar formalmente, por eso es parte del TCB y no del núcleo.

## D8 - Quién es el "titular" que invoca

- **Elegida:** el handler verificado recibe un token; la autenticación (`token -> usuario`) es una pieza confiable (TC-AUTH) con contrato explícito en el trait `Env`; el núcleo exige `cuenta.owner == usuario autenticado`.
- **Justificación:** formalizar contraseñas/sesiones no aporta al método; lo valioso es demostrar que **dado** un usuario autenticado correcto, nunca se mueve dinero de una cuenta ajena (`H02`, `H03`, `T01`).

## D9 - Atomicidad

- **Elegida:** (1) lógica: toda ruta de error deja `cuentas` y `libro mayor` idénticos (`T04`, `T05`, `H01`); (2) física: `persist` es **una** transacción SQLite y el servidor serializa `load -> núcleo -> persist` con un cerrojo exclusivo (TC-STORE).
- **Justificación:** el estado parcial es el modo de fallo más caro en un banco (bug B3). La parte física no es demostrable en Verus: se asume por contrato y se prueba (rollback a mitad de transacción).

## D10 - Precedencia de errores

- **Elegida:** `ZeroAmount` > `AccountNotFound` > `SameAccount` > `NotOwner` > `SourceFrozen` > `DestinationFrozen` > `InsufficientFunds` > `DailyLimitExceeded` > `Overflow`.
- **Justificación:** determinista y verificable (`DT02`, `T02`). La autorización (`NotOwner`) se evalúa antes de revelar el estado de congelamiento o el saldo.

## D11 - Unidades y tipos

- **Elegida:** montos y saldos en **centavos** como `u64`; en la interfaz se convierten con aritmética entera (sin `float`).
- **Justificación:** evita redondeos; el cálculo de montos en el navegador está cubierto por pruebas unitarias (`frontend/tests`).

## D12 - Idempotencia y reintentos

- **Elegida:** **fuera de alcance** (sin claves de idempotencia). Un reintento tras una respuesta perdida duplicaría la transferencia.
- **Justificación:** se registra como limitación conocida; añadirlo requeriría ampliar el modelo (ids de petición) y no cambia lo que se demuestra.

## D13 - Alcance de depósito y retiro

- **Elegida:** `deposit`/`withdraw` se verifican (barato, ejercitan el mismo lema), pero **no se exponen por HTTP**; `deposit` se usa para sembrar los saldos iniciales.
- **Justificación:** demostrar que el total cambia exactamente en el monto; la autorización de un cajero queda fuera del alcance.
