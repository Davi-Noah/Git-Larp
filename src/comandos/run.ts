import { lerConfig, type Config } from "../nucleo/config.js";
import { ErroLarp } from "../nucleo/erros.js";
import { ErroGit, Repo } from "../nucleo/git.js";
import { comLock } from "../nucleo/lock.js";
import { gerarPlano, type ItemPlano } from "../nucleo/plano.js";
import { dataLocal, isoLocal, somarDias } from "../nucleo/tempo.js";

export interface OpcoesRun {
  dizer: (linha: string) => void;
  agora?: Date;
  dryRun?: boolean;
}

export function run(pasta: string, { dizer, agora = new Date(), dryRun = false }: OpcoesRun): void {
  const config = lerConfig(pasta);

  if (dryRun) {
    // Sem lock e sem fetch: o dry-run não altera nada, nem dentro do .git.
    const pendentes = itensPendentes(config, Repo.abrir(config.repo).idsFeitos(), agora);
    dizer(`Faria ${contagem(pendentes.length)}${pendentes.length > 0 ? ":" : "."}`);
    for (const item of pendentes) dizer(descrever(item, config));
    return;
  }

  comLock(pasta, () => {
    const repo = Repo.abrir(config.repo);
    repo.exigirLivre();
    const destino = repo.destino();

    let falhaDeRede: ErroGit | null = null;
    const usarRede = (acao: () => void) => {
      try {
        acao();
      } catch (erro) {
        if (!(erro instanceof ErroGit)) throw erro;
        falhaDeRede = erro;
      }
    };

    // Sem rede, os commits do dia ainda saem e ficam guardados até a próxima execução.
    if (destino) {
      usarRede(() => repo.buscar(destino));
      if (!falhaDeRede) repo.sincronizar(destino, config.email);
    }

    const pendentes = itensPendentes(config, repo.idsFeitos(), agora);
    for (const item of pendentes) {
      repo.commitar({
        id: item.id,
        mensagem: item.mensagem,
        data: isoLocal(item.horario, config.fuso),
        email: config.email,
      });
      dizer(descrever(item, config));
    }

    let enviou = false;
    if (destino && !falhaDeRede && repo.temParaEnviar(destino)) {
      usarRede(() => {
        repo.enviar(destino);
        enviou = true;
      });
    }

    if (falhaDeRede) {
      throw new ErroLarp(
        `${maiuscula(contagem(pendentes.length))} agora, mas não deu para falar com o remoto. ` +
          `Os commits estão salvos e vão na próxima execução.\n${(falhaDeRede as ErroGit).message}`,
      );
    }
    if (pendentes.length === 0 && !enviou) dizer("Nada a fazer por enquanto.");
    else if (enviou) dizer(`${maiuscula(contagem(pendentes.length))}. Push feito.`);
    else dizer(`${maiuscula(contagem(pendentes.length))}. O repo não tem remoto, então não houve push.`);
  });
}

/** Itens de ontem e de hoje, entre `criadoEm` e agora, que ainda não viraram commit. */
export function itensPendentes(config: Config, feitos: Set<string>, agora: Date): ItemPlano[] {
  const hoje = dataLocal(agora, config.fuso);
  const criadoEm = new Date(config.criadoEm);
  return [somarDias(hoje, -1), hoje]
    .flatMap((data) => gerarPlano(config, data))
    .filter(({ id, horario }) => horario >= criadoEm && horario <= agora && !feitos.has(id));
}

function descrever(item: ItemPlano, config: Config): string {
  return `  ${isoLocal(item.horario, config.fuso).slice(0, 16).replace("T", " ")}  ${item.mensagem}`;
}

function contagem(n: number): string {
  if (n === 0) return "nenhum commit novo";
  return n === 1 ? "1 commit novo" : `${n} commits novos`;
}

function maiuscula(texto: string): string {
  return texto.charAt(0).toUpperCase() + texto.slice(1);
}
