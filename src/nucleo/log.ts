import { appendFileSync, mkdirSync, renameSync, statSync } from "node:fs";
import { join } from "node:path";
import { isoLocal } from "./tempo.js";

const TAMANHO_MAXIMO = 1024 * 1024;

export function caminhoLog(pasta: string): string {
  return join(pasta, "larp.log");
}

/** Acrescenta ao log com data e hora. Ao passar de 1 MB, guarda o antigo em larp.log.1. */
export function registrar(pasta: string, texto: string): void {
  mkdirSync(pasta, { recursive: true });
  const arquivo = caminhoLog(pasta);
  const tamanho = statSync(arquivo, { throwIfNoEntry: false })?.size ?? 0;
  if (tamanho > TAMANHO_MAXIMO) renameSync(arquivo, `${arquivo}.1`);
  const fuso = Intl.DateTimeFormat().resolvedOptions().timeZone;
  appendFileSync(arquivo, `${isoLocal(new Date(), fuso)} ${texto}\n`);
}
