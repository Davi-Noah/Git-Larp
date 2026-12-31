import type { Config } from "../nucleo/config.js";
import { Repo } from "../nucleo/git.js";
import { gerarPlano, type ItemPlano } from "../nucleo/plano.js";
import { dataLocal, isoLocal, somarDias } from "../nucleo/tempo.js";

/** Com folga alta, o próximo commit pode estar longe. Depois disso, desiste. */
const DIAS_DE_BUSCA = 365;

export function descreverStatus(
  config: Config,
  { agora, agendado, log }: { agora: Date; agendado: boolean; log: string },
): string {
  const hoje = dataLocal(agora, config.fuso);
  const feitos = Repo.abrir(config.repo).idsFeitos();
  const plano = planoValido(config, hoje);
  const deHoje = [...feitos].filter((id) => id.startsWith(`${hoje}#`)).length;
  const atrasados = plano.filter((i) => i.horario <= agora && !feitos.has(i.id)).length;

  const linhas = [
    `Hoje:         ${textoDeHoje(deHoje, plano.length)}`,
    `Próximo:      ${textoDoProximo(config, agora, hoje)}`,
    `Agendamento:  ${agendado ? "ativo, a cada 30 minutos" : "inativo (ative com `larp install`)"}`,
    `Repo:         ${config.repo}`,
    `Log:          ${log}`,
  ];
  if (atrasados > 0) {
    const quem = atrasados === 1 ? "1 commit já deveria" : `${atrasados} commits já deveriam`;
    linhas.push("", `${quem} ter saído. ${agendado ? "Vai na próxima execução" : "Rode `larp run`"}.`);
  }
  return linhas.join("\n");
}

function planoValido(config: Config, data: string): ItemPlano[] {
  const criadoEm = new Date(config.criadoEm);
  return gerarPlano(config, data).filter((i) => i.horario >= criadoEm);
}

function textoDeHoje(feitos: number, planejados: number): string {
  if (planejados === 0 && feitos === 0) return "folga, nenhum commit planejado";
  return `${feitos} de ${Math.max(planejados, feitos)} commits feitos`;
}

function textoDoProximo(config: Config, agora: Date, hoje: string): string {
  for (let d = 0; d < DIAS_DE_BUSCA; d++) {
    const data = somarDias(hoje, d);
    const item = planoValido(config, data).find((i) => i.horario > agora);
    if (!item) continue;
    const [ano, mes, dia] = data.split("-");
    const quando = d === 0 ? "hoje" : d === 1 ? "amanhã" : `${dia}/${mes}/${ano}`;
    return `${quando} às ${isoLocal(item.horario, config.fuso).slice(11, 16)}, "${item.mensagem}"`;
  }
  return "nenhum previsto";
}
