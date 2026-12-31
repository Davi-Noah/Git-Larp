import { personas } from "../personas/index.js";
import { criarAleatorio, inteiroEntre, type Aleatorio } from "./aleatorio.js";
import type { Config } from "./config.js";
import { dataValida, instanteLocal } from "./tempo.js";

export interface ItemPlano {
  /** "YYYY-MM-DD#n", com n a partir de 1, em ordem de horário. */
  id: string;
  horario: Date;
  mensagem: string;
}

/**
 * Plano de um dia ("YYYY-MM-DD" no fuso da config). Função pura: a mesma config
 * e a mesma data geram sempre o mesmo plano.
 *
 * A ordem dos sorteios faz parte do contrato. Mudar a ordem muda os planos de
 * quem já usa a CLI.
 */
export function gerarPlano(config: Config, data: string): ItemPlano[] {
  if (!dataValida(data)) throw new RangeError(`Data inválida: ${data}`);

  const aleatorio = criarAleatorio(`${config.seed}|${data}`);

  if (aleatorio() * 100 < config.folga) return [];
  const quantidade = inteiroEntre(aleatorio, config.min, config.max);
  const horarios = sortearHorarios(config, data, quantidade, aleatorio);
  const mensagens = sortearMensagens(personas[config.persona], horarios.length, aleatorio);

  return horarios.map((horario, i) => ({
    id: `${data}#${i + 1}`,
    horario,
    mensagem: mensagens[i]!,
  }));
}

/**
 * Segundos distintos dentro de [inicio, fim), em ordem. A menor janela possível
 * tem 60 segundos e o máximo é de 30 commits, então sempre cabem todos.
 */
function sortearHorarios(
  config: Config,
  data: string,
  quantidade: number,
  aleatorio: Aleatorio,
): Date[] {
  const inicio = segundoDoDia(config.inicio);
  const fim = segundoDoDia(config.fim);

  const segundos = new Set<number>();
  while (segundos.size < quantidade) segundos.add(inteiroEntre(aleatorio, inicio, fim - 1));

  // Horários que o horário de verão pulou naquele dia não existem: ficam de fora.
  return [...segundos]
    .sort((a, b) => a - b)
    .map((segundo) => instanteLocal(data, segundo, config.fuso))
    .filter((horario) => horario !== null);
}

function segundoDoDia(hora: string): number {
  const [h, m] = hora.split(":").map(Number);
  return h! * 3600 + m! * 60;
}

/** Mensagens distintas. Os testes garantem que toda persona tem mais do que o máximo diário. */
function sortearMensagens(
  lista: readonly string[],
  quantidade: number,
  aleatorio: Aleatorio,
): string[] {
  const restantes = [...lista];
  return Array.from({ length: quantidade }, () => {
    const i = inteiroEntre(aleatorio, 0, restantes.length - 1);
    return restantes.splice(i, 1)[0]!;
  });
}
