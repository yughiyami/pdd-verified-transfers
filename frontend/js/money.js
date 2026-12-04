// Pure money helpers (integer cents only; no floating point arithmetic on money).

/** Formats integer cents as "S/ 1,234.56". */
export function formatCents(cents) {
  const n = Number(cents);
  const negative = n < 0;
  const abs = Math.abs(Math.trunc(n));
  const units = Math.floor(abs / 100);
  const rest = String(abs % 100).padStart(2, "0");
  const grouped = String(units).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return `${negative ? "-" : ""}S/ ${grouped}.${rest}`;
}

/**
 * Parses what a person types ("1250", "1,250.50", "1250,5") into integer cents.
 * Returns null when the text is not a valid positive amount with at most 2 decimals.
 */
export function parseMoneyToCents(text) {
  if (typeof text !== "string") return null;
  let s = text.trim().replace(/^S\/\s*/i, "").replace(/\s/g, "");
  if (!s) return null;
  // A comma followed by exactly 1-2 digits at the end is a decimal comma; otherwise commas group thousands.
  const decimalComma = /^\d+(?:\.\d{3})*,\d{1,2}$/.test(s);
  if (decimalComma) s = s.replace(/\./g, "").replace(",", ".");
  else s = s.replace(/,/g, "");
  const m = /^(\d+)(?:\.(\d{1,2}))?$/.exec(s);
  if (!m) return null;
  const units = Number(m[1]);
  if (!Number.isSafeInteger(units * 100 + 99)) return null;
  const frac = (m[2] ?? "").padEnd(2, "0");
  return units * 100 + Number(frac || "0");
}
