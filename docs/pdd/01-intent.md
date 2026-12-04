# 01 - Intención (`pdd-plan`: preguntas antes del código)

Primer paso del flujo Proof-Driven Development (PDD): la persona desarrolladora expresa la intención en lenguaje natural y el agente **pregunta antes de escribir código**.

> Nota de procedencia: PDD Kit (Microsoft Research, noviembre de 2026) no está publicado. Este repositorio replica el método **a mano** con Rust + Verus. No usamos ni afirmamos usar PDD Kit.

## Solicitud original (dos oraciones)

1. *"Money only moves when the source account has enough funds, and the total money in the bank never changes."*
   (El dinero solo se mueve cuando la cuenta de origen tiene fondos suficientes, y el dinero total del banco nunca cambia.)
2. *"Only the owner of an active account can send money from it."*
   (Solo el titular de una cuenta activa puede enviar dinero desde ella.)

## Ambigüedades detectadas en la solicitud

| # | Frase ambigua | Por qué importa | Se resuelve en |
|---|---|---|---|
| A1 | "solo se mueve **cuando** hay fondos" | ¿es "solo si" (necesario) o "si y solo si" (necesario y suficiente)? | D1 |
| A2 | "fondos suficientes" | ¿qué pasa con el saldo del destino al recibir? ¿desbordamiento? | D2 |
| A3 | "el dinero total nunca cambia" | ¿incluye depósitos y retiros? ¿qué pasa en un error a mitad de la operación? | D3, D9 |
| A4 | "cuenta activa" | ¿"activa" aplica también al destino? ¿qué significa congelada? | D6 |
| A5 | "titular" | ¿cómo se determina quién invoca? ¿la sesión es parte de lo verificado? | D8 |
| A6 | (no dicho) | ¿se puede transferir a la misma cuenta? ¿monto cero? ¿límite diario? | D4, D5, D7 |
| A7 | (no dicho) | Si fallan varias condiciones, ¿qué error se informa? | D10 |

## Preguntas formuladas (y respuesta adoptada)

Las respuestas quedan registradas como tarjetas de decisión en [`02-decisions.md`](02-decisions.md). En este experimento las respuestas las propone el agente con el criterio "lo más estricto que sea defendible"; **la confirmación humana de cada tarjeta está pendiente** (véase "Estado de firma" en cada tarjeta).

1. ¿"Cuando" significa "si y solo si"? -> Sí (D1).
2. ¿Hay un tope de saldo? -> Sí, el máximo representable por el almacén, `i64::MAX` centavos (D2).
3. ¿Se permite origen = destino o monto 0? -> No (D4, D5).
4. ¿Una cuenta congelada puede recibir? -> No (D6).
5. ¿Existe límite diario? -> Sí, inclusivo, por cuenta de origen (D7).
6. ¿Qué garantiza la atomicidad? -> Un rechazo no cambia nada; la persistencia es una transacción (D9).
7. ¿Qué error se devuelve si fallan varias condiciones? -> Precedencia fija (D10).
