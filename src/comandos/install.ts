import { accessSync, constants } from "node:fs";
import { homedir, userInfo } from "node:os";
import { delimiter, dirname, join } from "node:path";
import { INTERVALO_MIN, type Agendador, type Tarefa } from "../agendador/comum.js";
import { lerConfig } from "../nucleo/config.js";
import { ErroLarp } from "../nucleo/erros.js";
import { ErroGit, Repo, type Ambiente } from "../nucleo/git.js";
import { caminhoLog } from "../nucleo/log.js";

export interface OpcoesInstall {
  agendador: Agendador;
  /** Caminho absoluto do cli.js em uso. */
  cli: string;
  dizer: (linha: string) => void;
}

export function install(pasta: string, { agendador, cli, dizer }: OpcoesInstall): void {
  const config = lerConfig(pasta);
  const repo = Repo.abrir(config.repo);

  if (temporario(cli)) {
    throw new ErroLarp(
      "Você está rodando pelo npx, que usa uma pasta temporária: o agendamento pararia de " +
        "funcionar quando ela fosse apagada. Instale antes com `npm install -g github-larp` e " +
        "depois rode `larp install`.",
    );
  }

  const tarefa: Tarefa = { node: process.execPath, cli, log: caminhoLog(pasta), path: pathMinimo() };
  agendador.instalar(tarefa);
  dizer(`Agendado: \`larp run\` a cada ${INTERVALO_MIN} minutos. Log em ${tarefa.log}`);

  if (!repo.destino()) {
    dizer("Atenção: o repo não tem remoto. Os commits vão ficar só na sua máquina.");
    return;
  }
  const falha = testarAcesso(repo, tarefa.path);
  if (falha === null) {
    dizer("Acesso ao remoto sem interação: tudo certo.");
  } else {
    dizer(
      "Atenção: o agendador não vai conseguir dar push sozinho. Os commits vão ficar na sua " +
        "máquina até isso ser resolvido.\n" +
        "  - Com SSH: use uma chave sem senha para esse repo. O agendador não enxerga o ssh-agent.\n" +
        "  - Com HTTPS: guarde a credencial, por exemplo com `gh auth setup-git`.\n" +
        `Depois rode \`larp install\` de novo para testar. Resposta do git:\n${falha}`,
    );
  }
}

export function temporario(cli: string): boolean {
  return /[/\\](_npx|dlx|dlx-[^/\\]*|bunx-[^/\\]*)[/\\]/.test(cli);
}

/** Pasta do git em uso, mais as pastas comuns do sistema. */
function pathMinimo(): string {
  const doGit = (process.env.PATH ?? "").split(delimiter).find((pasta) => {
    try {
      accessSync(join(pasta, "git"), constants.X_OK);
      return pasta.startsWith("/");
    } catch {
      return false;
    }
  });
  const pastas = [doGit, dirname(process.execPath), "/usr/local/bin", "/usr/bin", "/bin"];
  return [...new Set(pastas.filter((p) => p !== undefined))].join(delimiter);
}

/**
 * Simula um push sem ninguém no teclado. Devolve o erro do git, ou `null` se deu
 * certo. No Linux, usa só as variáveis que o cron define. O launchd e o Agendador
 * de Tarefas preservam o ambiente da sessão.
 */
function testarAcesso(repo: Repo, path: string): string | null {
  const { remoto } = repo.destino()!;
  const usuario = userInfo().username;
  const base: Ambiente =
    process.platform === "linux"
      ? { HOME: homedir(), USER: usuario, LOGNAME: usuario, SHELL: "/bin/sh", PATH: path }
      : { ...process.env };
  const ssh = repo.tentar(["config", "core.sshCommand"]) || "ssh";
  const env: Ambiente = {
    ...base,
    GIT_SSH_COMMAND: `${ssh} -o BatchMode=yes -o ConnectTimeout=15`,
    GIT_ASKPASS: "",
    SSH_ASKPASS: "",
    GCM_INTERACTIVE: "never",
  };
  // O dry-run autentica como um push de verdade, mas não cria a branch. Testar só a
  // leitura não serve: em repo público por HTTPS, ela funciona até sem credencial.
  const commit = repo.temCommits() ? "HEAD" : repo.criarCommitSolto();
  const args = ["push", "--dry-run", "--no-verify", "--quiet", remoto];
  args.push(`${commit}:refs/heads/larp-teste-de-acesso`);
  try {
    repo.git(args, { env, limiteMs: 30_000 });
    return null;
  } catch (erro) {
    if (erro instanceof ErroGit) return erro.message;
    throw erro;
  }
}
