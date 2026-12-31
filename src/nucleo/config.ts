import { mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { isAbsolute, join } from "node:path";
import { ehPersona, personas, type Persona } from "../personas/index.js";
import { ErroLarp } from "./erros.js";
import { dataValida, fusoValido } from "./tempo.js";

export const MAX_COMMITS_POR_DIA = 30;

export interface Config {
  repo: string;
  email: string;
  min: number;
  max: number;
  /** Início da janela, "HH:MM", inclusivo. */
  inicio: string;
  /** Fim da janela, "HH:MM", exclusivo. */
  fim: string;
  /** Chance, em %, de um dia não ter nenhum commit. */
  folga: number;
  fuso: string;
  persona: Persona;
  seed: string;
  /** ISO 8601 com fuso explícito. */
  criadoEm: string;
}

export class ErroConfig extends ErroLarp {
  constructor(readonly problemas: string[]) {
    super(`Config inválida:\n${problemas.map((p) => `- ${p}`).join("\n")}`);
  }
}

const HORA = /^([01]\d|2[0-3]):[0-5]\d$/;
const EMAIL = /^[^\s@<>]+@[^\s@<>]+$/;
const INSTANTE =
  /^(\d{4}-\d{2}-\d{2})T\d{2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}:\d{2})$/;

function ehHora(valor: unknown): valor is string {
  return typeof valor === "string" && HORA.test(valor);
}

function ehInstante(valor: unknown): boolean {
  if (typeof valor !== "string") return false;
  const data = INSTANTE.exec(valor)?.[1];
  return data !== undefined && dataValida(data) && !Number.isNaN(Date.parse(valor));
}

/** Confere tudo de uma vez e lança `ErroConfig` com a lista completa de problemas. */
export function validarConfig(valor: unknown): Config {
  if (typeof valor !== "object" || valor === null || Array.isArray(valor)) {
    throw new ErroConfig(["a config precisa ser um objeto JSON"]);
  }

  const c = valor as Record<string, unknown>;
  const problemas: string[] = [];
  const exigir = (ok: boolean, problema: string) => {
    if (!ok) problemas.push(problema);
  };

  exigir(typeof c.repo === "string" && isAbsolute(c.repo), "repo: use um caminho absoluto");
  exigir(typeof c.email === "string" && EMAIL.test(c.email), "email: endereço inválido");

  const { min, max } = c;
  const minOk = Number.isInteger(min) && (min as number) >= 0;
  const maxOk = Number.isInteger(max) && (max as number) <= MAX_COMMITS_POR_DIA;
  exigir(minOk, "min: use um número inteiro a partir de 0");
  exigir(maxOk, `max: use um número inteiro até ${MAX_COMMITS_POR_DIA}`);
  if (minOk && maxOk) {
    exigir((min as number) <= (max as number), "min não pode ser maior que max");
  }

  const { inicio, fim } = c;
  exigir(ehHora(inicio), 'inicio: use o formato "HH:MM"');
  exigir(ehHora(fim), 'fim: use o formato "HH:MM"');
  if (ehHora(inicio) && ehHora(fim)) {
    exigir(inicio < fim, "inicio precisa ser antes de fim");
  }

  exigir(
    typeof c.folga === "number" && c.folga >= 0 && c.folga <= 100,
    "folga: use um número de 0 a 100",
  );
  exigir(
    typeof c.fuso === "string" && fusoValido(c.fuso),
    'fuso: use um nome como "America/Fortaleza"',
  );
  exigir(ehPersona(c.persona), `persona: escolha entre ${Object.keys(personas).join(", ")}`);
  exigir(typeof c.seed === "string" && c.seed.trim() !== "", "seed: não pode ficar vazia");
  exigir(
    ehInstante(c.criadoEm),
    'criadoEm: use data e hora com fuso, como "2027-01-01T10:00:00-03:00"',
  );

  if (problemas.length > 0) throw new ErroConfig(problemas);
  return valor as Config;
}

/**
 * Pasta da config, do lock e do log. Não segue XDG_CONFIG_HOME de propósito: o
 * agendador roda sem essa variável e procuraria a config em outro lugar.
 */
export function pastaPadrao(): string {
  return join(homedir(), ".config", "github-larp");
}

export function caminhoConfig(pasta: string): string {
  return join(pasta, "config.json");
}

/** Lê e valida a config. Devolve `null` se ela ainda não existe. */
export function lerConfigSeExistir(pasta: string): Config | null {
  let texto: string;
  try {
    texto = readFileSync(caminhoConfig(pasta), "utf8");
  } catch (erro) {
    if ((erro as NodeJS.ErrnoException).code === "ENOENT") return null;
    throw erro;
  }
  let valor: unknown;
  try {
    valor = JSON.parse(texto);
  } catch {
    throw new ErroConfig([`${caminhoConfig(pasta)} não é um JSON válido`]);
  }
  return validarConfig(valor);
}

export function lerConfig(pasta: string): Config {
  const config = lerConfigSeExistir(pasta);
  if (!config) throw new ErroLarp("Nenhuma config encontrada. Rode `larp init` primeiro.");
  return config;
}

export function salvarConfig(pasta: string, config: Config): void {
  mkdirSync(pasta, { recursive: true });
  const temporario = `${caminhoConfig(pasta)}.tmp`;
  writeFileSync(temporario, `${JSON.stringify(config, null, 2)}\n`);
  renameSync(temporario, caminhoConfig(pasta));
}
