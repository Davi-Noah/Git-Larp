import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Config } from "../src/nucleo/config.js";

export function configExemplo(mudancas: Partial<Config> = {}): Config {
  return {
    repo: "/home/fulano/larp",
    email: "fulano@exemplo.com",
    min: 1,
    max: 8,
    inicio: "09:00",
    fim: "23:00",
    folga: 15,
    fuso: "America/Fortaleza",
    persona: "estagiario",
    seed: "seed-de-teste",
    criadoEm: "2027-01-01T10:00:00-03:00",
    ...mudancas,
  };
}

/** `quantos` dias seguidos a partir de `inicio`, em "YYYY-MM-DD". */
export function dias(inicio: string, quantos: number): string[] {
  const base = Date.parse(`${inicio}T00:00:00Z`);
  return Array.from({ length: quantos }, (_, i) =>
    new Date(base + i * 86_400_000).toISOString().slice(0, 10),
  );
}

/** Isola os testes da config de git da máquina. */
export function isolarGit(): void {
  const arquivo = join(mkdtempSync(join(tmpdir(), "larp-git-")), "gitconfig");
  writeFileSync(
    arquivo,
    "[user]\n\tname = Fulano\n\temail = global@exemplo.com\n[init]\n\tdefaultBranch = main\n",
  );
  process.env.GIT_CONFIG_GLOBAL = arquivo;
  process.env.GIT_CONFIG_NOSYSTEM = "1";
}
