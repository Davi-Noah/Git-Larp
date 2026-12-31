import { randomBytes } from "node:crypto";
import { existsSync, mkdirSync, realpathSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import {
  caminhoConfig,
  ErroConfig,
  lerConfigSeExistir,
  salvarConfig,
  validarConfig,
  type Config,
} from "../nucleo/config.js";
import { ErroLarp } from "../nucleo/erros.js";
import { ARQUIVO, git, Repo } from "../nucleo/git.js";
import { repoDoGitHub, type InfoGitHub } from "../nucleo/github.js";
import { isoLocal } from "../nucleo/tempo.js";
import { personas, type Persona } from "../personas/index.js";

export interface Terminal {
  dizer: (texto: string) => void;
  perguntar: (texto: string) => Promise<string>;
}

export interface OpcoesInit extends Terminal {
  consultarGitHub: (repo: string) => Promise<InfoGitHub | null>;
  fusoPadrao: string;
  agora?: () => Date;
}

/** Arquivos comuns em um repo recém-criado, que não indicam um projeto de verdade. */
const ARQUIVOS_NEUTROS = /^(LARP\.md|README(\.\w+)?|LICENSE(\.\w+)?|\.gitignore|\.gitattributes)$/i;

export async function init(pasta: string, opcoes: OpcoesInit): Promise<void> {
  const { dizer, agora = () => new Date() } = opcoes;

  if (existsSync(caminhoConfig(pasta))) {
    avisarConfigExistente(pasta, dizer);
    if (!(await confirmar(opcoes, "Criar outra no lugar?", false))) return cancelar();
  }

  dizer("Vamos configurar sua produtividade imaginária.\n");
  const repo = await escolherRepo(opcoes);
  const url = await conferirRemoto(repo, opcoes);
  await conferirNome(repo, opcoes);
  const email = await escolherEmail(repo, opcoes);
  const ritmo = await escolherRitmo({ repo: repo.caminho, email }, opcoes);

  const config: Config = {
    ...ritmo,
    seed: randomBytes(16).toString("hex"),
    criadoEm: isoLocal(agora(), ritmo.fuso),
  };
  repo.git(["config", "--local", "user.email", email]);
  salvarConfig(pasta, validarConfig(config));

  dizer(`\nConfig salva em ${caminhoConfig(pasta)}`);
  if (!url) {
    dizer(
      "\nO repo ainda não tem remoto. Crie um repo público e vazio em https://github.com/new e rode:\n" +
        `  git -C "${repo.caminho}" remote add origin <url>`,
    );
  }
  dizer(
    "\nPróximos passos:\n" +
      "  larp preview              veja o futuro do seu gráfico\n" +
      "  npm install -g github-larp\n" +
      "  larp install              agende e esqueça",
  );
}

function avisarConfigExistente(pasta: string, dizer: Terminal["dizer"]): void {
  try {
    dizer(`Já existe uma config para o repo ${lerConfigSeExistir(pasta)?.repo}.`);
  } catch (erro) {
    if (!(erro instanceof ErroConfig)) throw erro;
    dizer(`Já existe uma config, mas ela está com problema.\n${erro.message}`);
  }
}

function cancelar(): never {
  throw new ErroLarp("Cancelado. Nenhuma config foi salva.");
}

async function escolherRepo(t: Terminal): Promise<Repo> {
  t.dizer(
    "Use um repositório só para o larp, de preferência público.\n" +
      "Se ele ainda não existe na sua máquina, eu crio a pasta.",
  );
  const padrao = join(homedir(), "larp");
  for (;;) {
    const resposta = (await t.perguntar(`Pasta do repo [${padrao}]: `)) || padrao;
    if (/^(https?:|ssh:|git@)/.test(resposta)) {
      t.dizer("Isso é uma URL. Informe a pasta: a URL eu pergunto em seguida.");
      continue;
    }
    const caminho = resolve(resposta.replace(/^~(?=$|[/\\])/, homedir()));
    if (existsSync(caminho) && !statSync(caminho).isDirectory()) {
      t.dizer("Isso é um arquivo, não uma pasta.");
      continue;
    }

    const raiz = raizDoRepo(caminho);
    if (raiz === null) {
      const acao = existsSync(caminho) ? "Essa pasta não é um repo git." : "Essa pasta não existe.";
      if (!(await confirmar(t, `${acao} Criar um repo em ${caminho}?`, true))) continue;
      mkdirSync(caminho, { recursive: true });
      git(["init", "--quiet", "--initial-branch=main"], { cwd: caminho });
    } else if (!existsSync(caminho) || raiz !== realpathSync(caminho)) {
      t.dizer(`Essa pasta fica dentro de outro repo (${raiz}). Escolha uma pasta fora dele.`);
      continue;
    }

    const repo = Repo.abrir(realpathSync(caminho));
    repo.exigirLivre();
    const outros = outrosArquivos(repo);
    if (outros.length > 0) {
      const amostra = outros.slice(0, 3).join(", ") + (outros.length > 3 ? "..." : "");
      t.dizer(
        `Atenção: esse repo já tem outros arquivos (${amostra}). O larp só mexe no ${ARQUIVO}, ` +
          "mas o histórico vai ficar cheio de commits de mentira.",
      );
      if (!(await confirmar(t, "Usar esse repo mesmo assim?", false))) continue;
    }
    return repo;
  }
}

function raizDoRepo(caminho: string): string | null {
  // A pasta pode não existir ainda: vale o repo da pasta mais próxima que existe.
  let base = caminho;
  while (!existsSync(base)) base = resolve(base, "..");
  try {
    return realpathSync(git(["rev-parse", "--show-toplevel"], { cwd: base }));
  } catch (erro) {
    if (erro instanceof ErroLarp) return null;
    throw erro;
  }
}

function outrosArquivos(repo: Repo): string[] {
  return repo
    .git(["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
    .split("\0")
    .filter((arquivo) => arquivo && !ARQUIVOS_NEUTROS.test(arquivo));
}

/** Garante um remoto, se a pessoa quiser, e avisa quando os commits não vão contar. */
async function conferirRemoto(repo: Repo, opcoes: OpcoesInit): Promise<string | null> {
  const { dizer, perguntar } = opcoes;
  let destino = repo.destino();
  if (!destino) {
    dizer("\nEsse repo não tem remoto. Você pode criar um, público e vazio, em https://github.com/new");
    const url = await perguntar("URL do repo no GitHub (Enter para deixar para depois): ");
    if (!url) return null;
    repo.git(["remote", "add", "--", "origin", url]);
    destino = repo.destino()!;
  }

  const url = repo.git(["remote", "get-url", destino.remoto]);
  const avisos: string[] = [];

  const cabeca = repo.tentar(["ls-remote", "--symref", destino.remoto, "HEAD"], 60_000);
  const padrao = /^ref: (refs\/heads\/\S+)\tHEAD$/m.exec(cabeca ?? "")?.[1];
  if (cabeca === null) dizer("Não consegui acessar o remoto. Confira a URL e o seu acesso a ele.");
  if (padrao && padrao !== destino.ref) {
    const nome = (ref: string) => ref.replace("refs/heads/", "");
    avisos.push(
      `a branch atual é "${nome(destino.ref)}", mas a padrão do repo é "${nome(padrao)}"`,
    );
  }

  const noGitHub = repoDoGitHub(url);
  const info = noGitHub ? await opcoes.consultarGitHub(noGitHub) : null;
  if (info?.fork) avisos.push("esse repo é um fork");

  if (avisos.length > 0) {
    dizer(`Atenção: ${avisos.join(" e ")}. Nesse caso os commits não contam no gráfico.`);
    if (!(await confirmar(opcoes, "Continuar mesmo assim?", false))) cancelar();
  }
  if (info?.privado) {
    dizer(
      "Esse repo parece ser privado. Para os commits aparecerem no gráfico, abra o seu perfil no " +
        'GitHub, clique em "Contribution settings", acima do gráfico, e ligue "Private contributions".',
    );
  }
  return url;
}

async function conferirNome(repo: Repo, t: Terminal): Promise<void> {
  if (repo.tentar(["config", "user.name"])) return;
  for (;;) {
    const nome = await t.perguntar("\nO git não sabe seu nome. Como assinar os commits? ");
    if (!nome) continue;
    repo.git(["config", "--local", "user.name", nome]);
    return;
  }
}

async function escolherEmail(repo: Repo, t: Terminal): Promise<string> {
  t.dizer(
    "\nO GitHub só conta commits feitos com um email vinculado à sua conta.\n" +
      "Confira os seus em https://github.com/settings/emails",
  );
  const atual = repo.tentar(["config", "user.email"]);
  if (atual && problemaDe({ email: atual }) === null) {
    if (await confirmar(t, `O git usa ${atual}. Ele está vinculado à conta certa?`, true)) {
      return atual;
    }
  }
  return perguntarCampo(t, "email", "Email vinculado à sua conta", null, String);
}

async function escolherRitmo(
  base: Pick<Config, "repo" | "email">,
  t: OpcoesInit,
): Promise<Omit<Config, "seed" | "criadoEm">> {
  const inteiro = (texto: string) => (/^\d+$/.test(texto) ? Number(texto) : NaN);

  t.dizer("");
  const min = await perguntarCampo(t, "min", "Mínimo de commits por dia", "1", inteiro);
  const maxPadrao = String(Math.max(8, min));
  const max = await perguntarCampo(t, "max", "Máximo de commits por dia", maxPadrao, inteiro, { min });
  const inicio = await perguntarCampo(t, "inicio", "Começar a partir de", "09:00", String);
  const fimPadrao = inicio < "23:00" ? "23:00" : "23:59";
  const fim = await perguntarCampo(t, "fim", "Parar às", fimPadrao, String, { inicio });
  const folga = await perguntarCampo(t, "folga", "Chance de folga em cada dia, em %", "15", (r) =>
    inteiro(r.replace(/\s*%$/, "")),
  );
  const fuso = await perguntarCampo(t, "fuso", "Fuso horário", t.fusoPadrao, String);

  const nomes = Object.keys(personas) as Persona[];
  t.dizer("\nQuem você quer fingir que é?");
  nomes.forEach((nome, i) => t.dizer(`  ${i + 1}. ${nome}: "${personas[nome][0]}"`));
  const persona = await perguntarCampo(
    t,
    "persona",
    "Persona",
    "1",
    (r) => nomes[inteiro(r) - 1] ?? (r as Persona),
  );

  return { ...base, min, max, inicio, fim, folga, fuso, persona };
}

/** Pergunta até a resposta passar na validação da config, junto com os campos já respondidos. */
async function perguntarCampo<C extends keyof Config>(
  t: Terminal,
  campo: C,
  texto: string,
  padrao: string | null,
  converter: (resposta: string) => Config[C],
  respondidos: Partial<Config> = {},
): Promise<Config[C]> {
  for (;;) {
    const resposta = await t.perguntar(padrao === null ? `${texto}: ` : `${texto} [${padrao}]: `);
    const valor = converter(resposta || (padrao ?? ""));
    const problema = problemaDe({ ...respondidos, [campo]: valor });
    if (problema === null) return valor;
    t.dizer(`  ${problema}`);
  }
}

/** Valida só os campos dados, completando o resto com valores que sempre passam. */
function problemaDe(campos: Partial<Config>): string | null {
  const valida: Config = {
    repo: homedir(),
    email: "a@b",
    min: 0,
    max: 30,
    inicio: "00:00",
    fim: "23:59",
    folga: 0,
    fuso: "UTC",
    persona: "estagiario",
    seed: "x",
    criadoEm: "2027-01-01T00:00:00Z",
  };
  try {
    validarConfig({ ...valida, ...campos });
    return null;
  } catch (erro) {
    if (erro instanceof ErroConfig) return erro.problemas.join("; ");
    throw erro;
  }
}

async function confirmar(t: Terminal, texto: string, padrao: boolean): Promise<boolean> {
  for (;;) {
    const r = (await t.perguntar(`${texto} [${padrao ? "S/n" : "s/N"}] `)).toLowerCase();
    if (r === "") return padrao;
    if (["s", "sim"].includes(r)) return true;
    if (["n", "nao", "não"].includes(r)) return false;
    t.dizer("Responda com s ou n.");
  }
}
