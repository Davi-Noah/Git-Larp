import assert from "node:assert/strict";
import { test } from "node:test";
import { gerarPlano } from "../src/nucleo/plano.js";
import { personas } from "../src/personas/index.js";
import { configExemplo, dias } from "./apoio.js";

const ANO = dias("2027-01-01", 365);

/** "YYYY-MM-DD HH:MM:SS" no relógio do fuso. */
function relogio(instante: Date, fuso: string): string {
  return instante.toLocaleString("sv-SE", { timeZone: fuso });
}

test("a mesma config e a mesma data geram o mesmo plano", () => {
  for (const data of ANO) {
    assert.deepEqual(gerarPlano(configExemplo(), data), gerarPlano(configExemplo(), data));
  }
});

test("o algoritmo não mudou: plano fixo de referência", () => {
  const plano = gerarPlano(configExemplo({ folga: 0, min: 3, max: 3 }), "2027-01-01");
  assert.deepEqual(
    plano.map((i) => [i.id, i.horario.toISOString()]),
    [
      ["2027-01-01#1", "2027-01-01T13:22:46.000Z"],
      ["2027-01-01#2", "2027-01-01T16:37:49.000Z"],
      ["2027-01-01#3", "2027-01-01T23:48:30.000Z"],
    ],
  );
});

test("datas e seeds diferentes geram planos diferentes", () => {
  const config = configExemplo({ folga: 0, min: 5, max: 5 });
  const horarios = (seed: string, data: string) =>
    gerarPlano({ ...config, seed }, data).map((i) => relogio(i.horario, config.fuso).slice(11));
  assert.notDeepEqual(horarios("a", "2027-01-01"), horarios("a", "2027-01-02"));
  assert.notDeepEqual(horarios("a", "2027-01-01"), horarios("b", "2027-01-01"));
});

test("a quantidade cobre de min a max, sem sair da faixa", () => {
  const vistas = new Set(
    ANO.map((data) => gerarPlano(configExemplo({ folga: 0, min: 2, max: 5 }), data).length),
  );
  assert.deepEqual([...vistas].sort(), [2, 3, 4, 5]);
});

test("a folga segue a porcentagem", () => {
  const folgas = (folga: number) =>
    dias("2027-01-01", 5000).filter((d) => gerarPlano(configExemplo({ folga }), d).length === 0)
      .length / 5000;
  assert.equal(folgas(0), 0);
  assert.equal(folgas(100), 1);
  assert.ok(Math.abs(folgas(15) - 0.15) < 0.02);
});

test("horários ficam no dia, na janela e no fuso, distintos e em ordem", () => {
  for (const fuso of [
    "America/Fortaleza",
    "America/New_York",
    "Asia/Kolkata",
    "Pacific/Kiritimati",
    "Pacific/Pago_Pago",
  ]) {
    const config = configExemplo({ fuso, folga: 0, min: 30, max: 30, inicio: "09:15", fim: "10:45" });
    // Um dia a cada nove: pega todos os meses sem deixar o teste lento.
    for (const data of ANO.filter((_, i) => i % 9 === 0)) {
      const plano = gerarPlano(config, data);
      assert.equal(plano.length, 30);
      plano.forEach((item, i) => {
        const local = relogio(item.horario, fuso);
        assert.ok(local >= `${data} 09:15:00` && local < `${data} 10:45:00`, `${fuso} ${local}`);
        assert.equal(item.id, `${data}#${i + 1}`);
        if (i > 0) assert.ok(item.horario > plano[i - 1]!.horario);
      });
    }
  }
});

test("cabem 30 commits na menor janela", () => {
  const config = configExemplo({ folga: 0, min: 30, max: 30, inicio: "09:00", fim: "09:01" });
  assert.equal(new Set(gerarPlano(config, "2027-01-01").map((i) => +i.horario)).size, 30);
});

test("horário de verão: hora que não existe não gera commit, hora repetida gera uma vez", () => {
  const base = { fuso: "America/New_York", folga: 0, min: 30, max: 30 };
  // 14/03/2027: o relógio pula de 02:00 para 03:00.
  assert.deepEqual(
    gerarPlano(configExemplo({ ...base, inicio: "02:00", fim: "03:00" }), "2027-03-14"),
    [],
  );
  const parcial = gerarPlano(configExemplo({ ...base, inicio: "01:00", fim: "04:00" }), "2027-03-14");
  assert.ok(parcial.length > 0 && parcial.length < 30);
  assert.deepEqual(
    parcial.map((i) => i.id),
    parcial.map((_, n) => `2027-03-14#${n + 1}`),
  );
  // 07/11/2027: o relógio volta de 02:00 para 01:00.
  const repetida = gerarPlano(configExemplo({ ...base, inicio: "01:00", fim: "02:00" }), "2027-11-07");
  assert.equal(repetida.length, 30);
  for (const { horario } of repetida) {
    assert.ok(horario.toISOString() < "2027-11-07T06:00:00", "usa a primeira ocorrência");
  }
});

test("as mensagens vêm da persona escolhida", () => {
  for (const persona of Object.keys(personas) as (keyof typeof personas)[]) {
    for (const data of ANO.slice(0, 30)) {
      for (const item of gerarPlano(configExemplo({ persona }), data)) {
        assert.ok(personas[persona].includes(item.mensagem));
      }
    }
  }
});

test("mensagens não repetem no mesmo dia, mesmo no máximo de commits", () => {
  for (const persona of Object.keys(personas) as (keyof typeof personas)[]) {
    const config = configExemplo({ persona, folga: 0, min: 30, max: 30 });
    for (const data of ANO.slice(0, 30)) {
      assert.equal(new Set(gerarPlano(config, data).map((i) => i.mensagem)).size, 30);
    }
  }
});

test("toda persona tem 40 mensagens ou mais, distintas e de uma linha curta", () => {
  for (const [nome, lista] of Object.entries(personas)) {
    assert.ok(lista.length >= 40, `${nome}: ${lista.length}`);
    assert.equal(new Set(lista).size, lista.length, nome);
    for (const m of lista) assert.ok(m === m.trim() && m && m.length <= 72 && !/[\r\n]/.test(m), m);
  }
});

test("recusa data inválida", () => {
  for (const data of ["", "2027-1-1", "2027-02-30", "2027-13-01", "01/01/2027"]) {
    assert.throws(() => gerarPlano(configExemplo(), data), RangeError);
  }
});
