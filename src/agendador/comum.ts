import { spawnSync } from "node:child_process";
import { ErroLarp } from "../nucleo/erros.js";

export const INTERVALO_MIN = 30;

/** O que o agendador do sistema precisa executar. Todos os caminhos são absolutos. */
export interface Tarefa {
  node: string;
  cli: string;
  log: string;
  /** PATH mínimo para achar o git e os helpers de credencial. */
  path: string;
}

export interface Agendador {
  ativo(): boolean;
  /** Cria a entrada do larp, ou substitui a que já existe. */
  instalar(tarefa: Tarefa): void;
  /** Remove só a entrada do larp. Devolve `false` se ela não existia. */
  remover(): boolean;
}

export function executar(comando: string, args: string[], entrada?: string) {
  const r = spawnSync(comando, args, {
    input: entrada ?? "",
    encoding: "utf8",
    env: { ...process.env, LC_ALL: "C" },
    windowsHide: true,
  });
  if ((r.error as NodeJS.ErrnoException | undefined)?.code === "ENOENT") {
    throw new ErroLarp(`Não encontrei o comando \`${comando}\` neste sistema.`);
  }
  if (r.error) throw r.error;
  return { ok: r.status === 0, saida: r.stdout, erro: r.stderr.trim() || r.stdout.trim() };
}

export function escaparXml(texto: string): string {
  return texto
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}
