import { ErroLarp } from "../nucleo/erros.js";
import { executar, INTERVALO_MIN, type Agendador, type Tarefa } from "./comum.js";

/** Comentário no fim da linha que identifica a entrada do larp. */
const MARCA = "# github-larp";

export const agendadorLinux: Agendador = {
  ativo: () => ler().some(ehDoLarp),

  instalar(tarefa) {
    gravar([...ler().filter((l) => !ehDoLarp(l)), linhaCrontab(tarefa)]);
  },

  remover() {
    const linhas = ler();
    const restantes = linhas.filter((l) => !ehDoLarp(l));
    if (restantes.length === linhas.length) return false;
    gravar(restantes);
    return true;
  },
};

export function linhaCrontab({ node, cli, log, path }: Tarefa): string {
  const comando =
    `PATH=${aspas(path)} ${aspas(node)} ${aspas(cli)} run --agendado ` +
    `>> ${aspas(log)} 2>&1 ${MARCA}`;
  if (/[\r\n]/.test(comando)) throw new ErroLarp("Há uma quebra de linha no caminho da CLI.");
  // No crontab, um % sem barra vira quebra de linha.
  return `*/${INTERVALO_MIN} * * * * ${comando.replaceAll("%", "\\%")}`;
}

function aspas(texto: string): string {
  return `'${texto.replaceAll("'", `'\\''`)}'`;
}

function ehDoLarp(linha: string): boolean {
  return !linha.startsWith("#") && linha.endsWith(MARCA);
}

function ler(): string[] {
  const r = executar("crontab", ["-l"]);
  if (r.ok) return r.saida.replace(/\n$/, "").split("\n");
  // Só trata como vazio quando é isso mesmo. Outra falha faria o `gravar` apagar o crontab.
  if (/no crontab for|no such file/i.test(r.erro)) return [];
  throw new ErroLarp(`Não consegui ler o crontab: ${r.erro}`);
}

function gravar(linhas: string[]): void {
  const vazio = linhas.every((l) => l === "");
  const r = vazio
    ? executar("crontab", ["-r"])
    : executar("crontab", ["-"], `${linhas.join("\n")}\n`);
  if (!r.ok) throw new ErroLarp(`Não consegui gravar o crontab: ${r.erro}`);
}
