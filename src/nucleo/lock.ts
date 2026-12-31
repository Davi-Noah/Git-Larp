import { mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ErroLarp } from "./erros.js";

/** Depois disso o lock é abandonado, mesmo que outro processo tenha herdado o PID. */
const VALIDADE_MS = 60 * 60 * 1000;

/** Executa `acao` garantindo que nenhuma outra execução esteja em andamento. */
export function comLock<T>(pasta: string, acao: () => T): T {
  mkdirSync(pasta, { recursive: true });
  const arquivo = join(pasta, "larp.lock");
  if (!criar(arquivo)) {
    if (!abandonado(arquivo)) throw ocupado();
    rmSync(arquivo, { force: true });
    if (!criar(arquivo)) throw ocupado();
  }
  try {
    return acao();
  } finally {
    rmSync(arquivo, { force: true });
  }
}

function ocupado(): ErroLarp {
  return new ErroLarp("Já existe um `larp run` em andamento.");
}

function criar(arquivo: string): boolean {
  try {
    writeFileSync(arquivo, String(process.pid), { flag: "wx" });
    return true;
  } catch (erro) {
    if ((erro as NodeJS.ErrnoException).code === "EEXIST") return false;
    throw erro;
  }
}

function abandonado(arquivo: string): boolean {
  try {
    if (Date.now() - statSync(arquivo).mtimeMs > VALIDADE_MS) return true;
    const pid = Number(readFileSync(arquivo, "utf8"));
    // Vazio: o outro processo acabou de criar o arquivo e ainda não gravou o PID.
    return pid > 0 && !vivo(pid);
  } catch (erro) {
    // Sumiu entre uma chamada e outra: a outra execução terminou.
    if ((erro as NodeJS.ErrnoException).code === "ENOENT") return true;
    throw erro;
  }
}

function vivo(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (erro) {
    return (erro as NodeJS.ErrnoException).code === "EPERM";
  }
}
