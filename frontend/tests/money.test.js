import test from "node:test";
import assert from "node:assert/strict";
import { formatCents, parseMoneyToCents } from "../js/money.js";

test("formatCents groups thousands and keeps two decimals", () => {
  assert.equal(formatCents(0), "S/ 0.00");
  assert.equal(formatCents(5), "S/ 0.05");
  assert.equal(formatCents(123456), "S/ 1,234.56");
  assert.equal(formatCents(100000000), "S/ 1,000,000.00");
});

test("parseMoneyToCents reads plain, dotted and comma decimals", () => {
  assert.equal(parseMoneyToCents("1250"), 125000);
  assert.equal(parseMoneyToCents("1250.5"), 125050);
  assert.equal(parseMoneyToCents("1,250.50"), 125050);
  assert.equal(parseMoneyToCents("1250,5"), 125050);
  assert.equal(parseMoneyToCents("S/ 10.00"), 1000);
  assert.equal(parseMoneyToCents("0.01"), 1);
  assert.equal(parseMoneyToCents("12.345,6"), 1234560);
});

test("parseMoneyToCents rejects invalid text without floating point surprises", () => {
  for (const bad of ["", "abc", "-5", "1.234", "1..2", "1e3", null, undefined]) {
    assert.equal(parseMoneyToCents(bad), null, String(bad));
  }
  assert.equal(parseMoneyToCents("0.29"), 29);
  assert.equal(parseMoneyToCents("19.99"), 1999);
});

test("format and parse round-trip for many amounts", () => {
  for (let c = 0; c < 250000; c += 7919) {
    const text = formatCents(c).replace("S/ ", "");
    assert.equal(parseMoneyToCents(text), c);
  }
});
