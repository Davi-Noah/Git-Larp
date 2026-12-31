import assert from "node:assert/strict";
import { test } from "node:test";
import { ErroConfig, validarConfig } from "../src/nucleo/config.js";
import { configExemplo } from "./apoio.js";

function problemas(valor: unknown): string[] {
  try {
    validarConfig(valor);
  } catch (erro) {
    assert.ok(erro instanceof ErroConfig);
    return erro.problemas;
  }
  return [];
}

test("aceita a config de exemplo", () => {
  const config = configExemplo();
  assert.deepEqual(validarConfig(config), config);
});

test("aceita os limites", () => {
  for (const mudancas of [
    { min: 0, max: 0 },
    { min: 30, max: 30 },
    { folga: 0 },
    { folga: 100 },
    { inicio: "00:00", fim: "23:59" },
    { inicio: "09:00", fim: "09:01" },
    { fuso: "UTC" },
    { criadoEm: "2027-01-01T13:00:00.123Z" },
  ]) {
    assert.deepEqual(problemas(configExemplo(mudancas)), [], JSON.stringify(mudancas));
  }
});

test("recusa cada campo inválido com um problema sobre ele", () => {
  const casos: [campo: string, valores: unknown[]][] = [
    ["repo", ["", "larp", "./larp", 1, undefined]],
    ["email", ["", "fulano", "a b@c.com", "a@b\n", undefined]],
    ["min", [-1, 1.5, "1", NaN, undefined]],
    ["max", [31, 2.5, "8", Infinity, undefined]],
    ["inicio", ["9:00", "24:00", "09:60", "09:00\n", 9, undefined]],
    ["fim", ["23h", "24:00", "", undefined]],
    ["folga", [-1, 101, "15", NaN, undefined]],
    ["fuso", ["", "America/Sobral", 3, undefined]],
    ["persona", ["", "junior", "toString", undefined]],
    ["seed", ["", "  ", 42, undefined]],
    ["criadoEm", ["", "ontem", "2027-01-01", "2027-01-01T10:00:00", "2027-02-30T10:00:00Z", undefined]],
  ];
  for (const [campo, valores] of casos) {
    for (const valor of valores) {
      const achados = problemas({ ...configExemplo(), [campo]: valor });
      assert.equal(achados.length, 1, `${campo}=${String(valor)}: ${achados.join("; ")}`);
      assert.match(achados[0]!, new RegExp(`^${campo}\\b`));
    }
  }
});

test("recusa min maior que max e janela vazia ou invertida", () => {
  assert.deepEqual(problemas(configExemplo({ min: 9, max: 8 })), ["min não pode ser maior que max"]);
  for (const fim of ["09:00", "08:59"]) {
    assert.deepEqual(problemas(configExemplo({ fim })), ["inicio precisa ser antes de fim"]);
  }
});

test("lista todos os problemas de uma vez", () => {
  assert.equal(problemas({}).length, 11);
});

test("recusa o que não é objeto", () => {
  for (const valor of [null, undefined, "x", 1, []]) assert.equal(problemas(valor).length, 1);
});
