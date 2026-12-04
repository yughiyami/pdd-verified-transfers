// End-user copy (Spanish) for every error code the backend can return.
// Each entry says what happened and what the person can do about it.
export const ERRORS = {
  zero_amount: ["El monto debe ser mayor que cero", "Ingresa un monto de al menos S/ 0.01."],
  account_not_found: ["No encontramos esa cuenta", "Revisa el número de cuenta de destino."],
  same_account: ["El origen y el destino son la misma cuenta", "Elige una cuenta de destino distinta."],
  not_owner: ["No eres el titular de la cuenta de origen", "Solo el titular puede enviar dinero desde una cuenta."],
  source_frozen: ["La cuenta de origen está congelada", "Una cuenta congelada no puede enviar dinero. Usa otra cuenta."],
  destination_frozen: ["La cuenta de destino está congelada", "Esa cuenta no puede recibir dinero por ahora."],
  insufficient_funds: ["Saldo insuficiente", "El monto supera el saldo disponible de la cuenta de origen."],
  daily_limit_exceeded: ["Superaste el límite diario de envíos", "Reduce el monto o inténtalo mañana: el límite se renueva cada día."],
  destination_overflow: ["La cuenta de destino no puede recibir ese monto", "El saldo resultante superaría el máximo permitido."],
  unauthenticated: ["Tu sesión terminó", "Inicia sesión de nuevo para continuar."],
  invalid_credentials: ["Usuario o contraseña incorrectos", "Revisa los datos o elige un usuario de demostración."],
  storage_unavailable: ["No pudimos guardar la operación", "No se movió dinero. Inténtalo otra vez en unos segundos."],
  bad_request: ["Los datos del formulario no son válidos", "Revisa las cuentas y el monto."],
  network: ["No hay conexión con el servidor", "Comprueba que el servidor esté en marcha e inténtalo otra vez."],
};

export function describeError(code) {
  const [title, hint] = ERRORS[code] ?? ["Ocurrió un error inesperado", "Inténtalo de nuevo."];
  return { title, hint };
}
