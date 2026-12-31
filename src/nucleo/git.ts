import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ErroLarp } from "./erros.js";

export const ARQUIVO = "LARP.md";

const CABECALHO = `# LARP

Nenhum trabalho foi feito neste repositório. Cada linha abaixo é um commit
automático do [github-larp](https://www.npmjs.com/package/github-larp).

`;

/** Um acesso travado à rede não pode segurar o lock para sempre. */
const LIMITE_REDE_MS = 2 * 60 * 1000;

export class ErroGit extends ErroLarp {}

export type Ambiente = Record<string, string | undefined>;

/** Para onde a branch atual sincroniza. */
export interface Destino {
  remoto: string;
  /** Ref no servidor, como "refs/heads/main". */
  ref: string;
  /** Cópia local dessa ref, como "refs/remotes/origin/main". */
  rastreio: string;
}

export interface NovoCommit {
  id: string;
  mensagem: string;
  /** ISO 8601 com fuso. */
  data: string;
  email: string;
}

/** Roda o git sem nunca pedir senha no terminal. Lança `ErroGit` se ele falhar. */
export function git(
  args: string[],
  opcoes: { cwd?: string; env?: Ambiente; limiteMs?: number } = {},
): string {
  const env: Ambiente = { ...(opcoes.env ?? process.env), GIT_TERMINAL_PROMPT: "0" };
  // Definidas dentro de hooks do git, apontariam para outro repo.
  for (const nome of ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"]) delete env[nome];

  const r = spawnSync("git", args, {
    cwd: opcoes.cwd,
    env,
    encoding: "utf8",
    timeout: opcoes.limiteMs,
    maxBuffer: 256 * 1024 * 1024,
    windowsHide: true,
    stdio: ["ignore", "pipe", "pipe"],
  });
  const codigo = (r.error as NodeJS.ErrnoException | undefined)?.code;
  if (codigo === "ENOENT" && (!opcoes.cwd || existsSync(opcoes.cwd))) {
    throw new ErroGit("O git não foi encontrado. Instale o git e tente de novo.");
  }
  if (codigo === "ETIMEDOUT") throw new ErroGit(`O git demorou demais: git ${args[0]}`);
  if (r.error) throw r.error;
  if (r.status !== 0) {
    throw new ErroGit(r.stderr.trim() || r.stdout.trim() || `git ${args[0]} saiu com ${r.status}`);
  }
  return r.stdout.trimEnd();
}

export class Repo {
  /** Confere que `caminho` é a raiz de um repo, e não uma pasta dentro de outro. */
  static abrir(caminho: string): Repo {
    if (!existsSync(caminho)) throw new ErroLarp(`O repo não existe: ${caminho}`);
    const repo = new Repo(caminho);
    if (repo.tentar(["rev-parse", "--is-inside-work-tree"]) !== "true") {
      throw new ErroLarp(`Não é um repositório git: ${caminho}`);
    }
    if (repo.git(["rev-parse", "--show-prefix"]) !== "") {
      throw new ErroLarp(`Não é a raiz de um repositório git: ${caminho}`);
    }
    return repo;
  }

  private constructor(readonly caminho: string) {}

  git(args: string[], opcoes: { env?: Ambiente; limiteMs?: number } = {}): string {
    return git(args, { cwd: this.caminho, ...opcoes });
  }

  /** Como `git`, mas devolve `null` se o comando falhar. */
  tentar(args: string[], limiteMs?: number): string | null {
    try {
      return this.git(args, { limiteMs });
    } catch (erro) {
      if (erro instanceof ErroGit) return null;
      throw erro;
    }
  }

  temCommits(): boolean {
    return this.tentar(["rev-parse", "--verify", "-q", "HEAD"]) !== null;
  }

  branch(): string {
    const branch = this.tentar(["symbolic-ref", "--short", "-q", "HEAD"]);
    if (!branch) {
      throw new ErroLarp(
        `O repo não está em uma branch (HEAD solto ou rebase em andamento): ${this.caminho}`,
      );
    }
    return branch;
  }

  /** Impede de mexer no repo no meio de uma operação da própria pessoa. */
  exigirLivre(): void {
    this.branch();
    for (const ref of ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD"]) {
      if (this.tentar(["rev-parse", "--verify", "-q", ref]) !== null) {
        throw new ErroLarp(`Há um merge, cherry-pick ou revert pela metade em ${this.caminho}.`);
      }
    }
  }

  /** `null` se o repo não tem remoto. */
  destino(): Destino | null {
    const branch = this.branch();
    const remotos = this.git(["remote"]).split("\n").filter(Boolean);
    const configurado = this.tentar(["config", `branch.${branch}.remote`]);
    const remoto = [configurado, "origin", remotos[0]].find((r) => r && remotos.includes(r));
    if (!remoto) return null;
    const ref =
      (remoto === configurado && this.tentar(["config", `branch.${branch}.merge`])) ||
      `refs/heads/${branch}`;
    const nome = ref.replace(/^refs\/heads\//, "");
    return { remoto, ref, rastreio: `refs/remotes/${remoto}/${nome}` };
  }

  buscar({ remoto }: Destino): void {
    this.git(["fetch", "--quiet", remoto], { limiteMs: LIMITE_REDE_MS });
  }

  /**
   * Traz para a branch atual o que `buscar` baixou. Equivale a `git pull --rebase`,
   * mas só faz rebase quando os dois lados andaram, para não mexer à toa nos
   * arquivos modificados. Em conflito, desfaz tudo e lança erro.
   */
  sincronizar({ rastreio }: Destino, email: string): void {
    if (!this.existe(rastreio)) return;
    if (this.temCommits()) {
      if (this.contar(`HEAD..${rastreio}`) === 0) return;
      if (this.contar(`${rastreio}..HEAD`) > 0) return this.rebase(rastreio, email);
    }
    try {
      this.git(["merge", "--quiet", "--ff-only", rastreio]);
    } catch (erro) {
      if (!(erro instanceof ErroGit)) throw erro;
      throw new ErroLarp(
        `Não deu para trazer os commits do remoto para ${this.caminho}. Nada foi alterado.\n${erro.message}`,
      );
    }
  }

  private rebase(rastreio: string, email: string): void {
    const stash = () => this.tentar(["rev-parse", "--verify", "-q", "refs/stash"]);
    const stashAntes = stash();
    try {
      this.git(["-c", "commit.gpgSign=false", "rebase", "--quiet", "--autostash", rastreio], {
        env: { ...process.env, GIT_COMMITTER_EMAIL: email },
      });
    } catch (erro) {
      if (!(erro instanceof ErroGit)) throw erro;
      // `exigirLivre` já garantiu que não havia rebase antes: se há um, é o nosso.
      this.tentar(["rebase", "--abort"]);
      throw new ErroLarp(
        `Os commits locais conflitam com os do remoto em ${this.caminho}. ` +
          "O rebase foi desfeito e o repo está como antes. " +
          `Resolva com \`git pull --rebase\` e rode \`larp run\` de novo.\n${erro.message}`,
      );
    }
    if (stash() !== stashAntes) {
      throw new ErroLarp(
        `Suas alterações não salvas em ${this.caminho} conflitam com o remoto. ` +
          "Elas estão guardadas: recupere com `git stash pop`.",
      );
    }
  }

  /** IDs dos trailers `Larp-Id` de todo o histórico da branch atual. */
  idsFeitos(): Set<string> {
    if (!this.temCommits()) return new Set();
    const saida = this.git([
      "-c",
      "log.showSignature=false",
      "log",
      "--format=%(trailers:key=Larp-Id,valueonly)",
    ]);
    return new Set(saida.split("\n").filter(Boolean));
  }

  /** Acrescenta uma linha ao LARP.md e commita só ele, mesmo que haja outros arquivos no stage. */
  commitar({ id, mensagem, data, email }: NovoCommit): void {
    const arquivo = join(this.caminho, ARQUIVO);
    const antes = existsSync(arquivo) ? readFileSync(arquivo) : null;
    let texto = antes?.toString("utf8") || CABECALHO;
    if (!texto.endsWith("\n")) texto += "\n";
    writeFileSync(arquivo, `${texto}- ${data.slice(0, 16).replace("T", " ")} ${mensagem}\n`);

    try {
      this.git(["add", "--", ARQUIVO]);
      this.git(
        // Sem hooks nem assinatura: ninguém está lá para digitar a senha do GPG.
        ["commit", "--quiet", "--no-verify", "--no-gpg-sign", "--only"].concat(
          ["-m", mensagem, "-m", `Larp-Id: ${id}`, "--", ARQUIVO],
        ),
        {
          env: {
            ...process.env,
            GIT_AUTHOR_DATE: data,
            GIT_COMMITTER_DATE: data,
            GIT_AUTHOR_EMAIL: email,
            GIT_COMMITTER_EMAIL: email,
          },
        },
      );
    } catch (erro) {
      if (antes) writeFileSync(arquivo, antes);
      else rmSync(arquivo, { force: true });
      this.tentar(["reset", "--quiet", "--", ARQUIVO]);
      throw erro;
    }
  }

  /** Commit vazio que não pertence a nenhuma branch. O git o apaga sozinho depois de um tempo. */
  criarCommitSolto(): string {
    const arvore = this.git(["mktree"]);
    const [nome, email] = ["larp", "larp@localhost"];
    return this.git(["commit-tree", "--no-gpg-sign", "-m", "teste de acesso", arvore], {
      env: {
        ...process.env,
        GIT_AUTHOR_NAME: nome,
        GIT_AUTHOR_EMAIL: email,
        GIT_COMMITTER_NAME: nome,
        GIT_COMMITTER_EMAIL: email,
      },
    });
  }

  temParaEnviar({ rastreio }: Destino): boolean {
    if (!this.temCommits()) return false;
    return !this.existe(rastreio) || this.contar(`${rastreio}..HEAD`) > 0;
  }

  enviar({ remoto, ref }: Destino): void {
    this.git(["push", "--quiet", remoto, `HEAD:${ref}`], { limiteMs: LIMITE_REDE_MS });
  }

  private existe(ref: string): boolean {
    return this.tentar(["rev-parse", "--verify", "-q", ref]) !== null;
  }

  private contar(faixa: string): number {
    return Number(this.git(["rev-list", "--count", faixa]));
  }
}
