#!/usr/bin/env node
import { readFileSync } from "node:fs";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { agendadorDoSistema } from "./agendador/index.js";
import { init, type Terminal } from "./comandos/init.js";
import { install } from "./comandos/install.js";
import { desenharPreview } from "./comandos/preview.js";
import { run } from "./comandos/run.js";
import { descreverStatus } from "./comandos/status.js";
import { uninstall } from "./comandos/uninstall.js";
import { lerConfig, pastaPadrao } from "./nucleo/config.js";
import { ErroLarp } from "./nucleo/erros.js";
import { consultarGitHub } from "./nucleo/github.js";
import { caminhoLog, registrar } from "./nucleo/log.js";

const AJUDA = `github-larp: pareça um dev assíduo sem o incômodo de programar.

Uso: larp <comando>

  init              pergunta tudo e cria a config
  run               faz os commits que já deveriam ter saído e dá push
  run --dry-run     mostra o que faria, sem alterar nada
  preview           mostra o gráfico das próximas semanas
  status            commits de hoje, próximo horário e agendamento
  install           agenda o \`larp run\` a cada 30 minutos
  uninstall         remove o agendamento

  --help, --version`;

const pasta = pastaPadrao();
const dizer = (texto: string) => console.log(texto);

async function principal(): Promise<void> {
  const { values: opcoes, positionals } = lerArgumentos();
  if (opcoes.version) return dizer(versao());
  const [comando, ...sobra] = positionals;
  if (opcoes.help || comando === undefined || comando === "help") return dizer(AJUDA);
  if (sobra.length > 0) throw new ErroLarp(`Não entendi "${sobra.join(" ")}". Veja \`larp --help\`.`);
  if (comando !== "run" && (opcoes["dry-run"] || opcoes.agendado)) {
    throw new ErroLarp("--dry-run só funciona com `larp run`.");
  }

  switch (comando) {
    case "init":
      return comTerminal((terminal) =>
        init(pasta, {
          ...terminal,
          consultarGitHub,
          fusoPadrao: Intl.DateTimeFormat().resolvedOptions().timeZone,
        }),
      );
    case "run":
      if (opcoes.agendado) return runAgendado();
      return run(pasta, { dizer, dryRun: opcoes["dry-run"] });
    case "preview":
      return dizer(desenharPreview(lerConfig(pasta), new Date(), usarCor()));
    case "status": {
      const config = lerConfig(pasta);
      const agendado = agendadorDoSistema().ativo();
      return dizer(
        descreverStatus(config, { agora: new Date(), agendado, log: caminhoLog(pasta) }),
      );
    }
    case "install":
      return install(pasta, {
        agendador: agendadorDoSistema(),
        cli: fileURLToPath(import.meta.url),
        dizer,
      });
    case "uninstall":
      return uninstall(agendadorDoSistema(), dizer);
    default:
      throw new ErroLarp(`Comando desconhecido: ${comando}. Veja \`larp --help\`.`);
  }
}

function lerArgumentos() {
  try {
    return parseArgs({
      allowPositionals: true,
      options: {
        "dry-run": { type: "boolean" },
        // Uso interno do agendador: manda a saída para o log.
        agendado: { type: "boolean" },
        help: { type: "boolean", short: "h" },
        version: { type: "boolean", short: "v" },
      },
    });
  } catch {
    throw new ErroLarp("Opção desconhecida. Veja `larp --help`.");
  }
}

function runAgendado(): void {
  const linhas: string[] = [];
  try {
    run(pasta, { dizer: (linha) => linhas.push(linha) });
  } catch (erro) {
    linhas.push(`ERRO: ${textoDoErro(erro)}`);
    process.exitCode = 1;
  }
  registrar(pasta, linhas.join("\n"));
}

function textoDoErro(erro: unknown): string {
  if (erro instanceof ErroLarp) return erro.message;
  return erro instanceof Error ? (erro.stack ?? erro.message) : String(erro);
}

function versao(): string {
  const pacote = readFileSync(new URL("../../package.json", import.meta.url), "utf8");
  return (JSON.parse(pacote) as { version: string }).version;
}

function usarCor(): boolean {
  return process.stdout.isTTY === true && !process.env.NO_COLOR;
}

/** Lê linha a linha, para funcionar tanto no terminal quanto com a entrada vinda de um pipe. */
async function comTerminal(acao: (terminal: Terminal) => Promise<void>): Promise<void> {
  const leitor = createInterface({ input: process.stdin, output: process.stdout });
  const linhas = leitor[Symbol.asyncIterator]();
  leitor.on("SIGINT", () => leitor.close());
  try {
    await acao({
      dizer,
      perguntar: async (texto) => {
        leitor.setPrompt(texto);
        leitor.prompt();
        const { value, done } = await linhas.next();
        if (done) {
          dizer("");
          throw new ErroLarp("Cancelado. Nenhuma config foi salva.");
        }
        return (value as string).trim();
      },
    });
  } finally {
    leitor.close();
  }
}

principal().catch((erro: unknown) => {
  console.error(textoDoErro(erro));
  process.exitCode = 1;
});
