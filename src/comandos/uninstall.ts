import type { Agendador } from "../agendador/comum.js";

export function uninstall(agendador: Agendador, dizer: (linha: string) => void): void {
  dizer(
    agendador.remover()
      ? "Agendamento removido. A config e o repo continuam onde estavam."
      : "Não havia nada agendado.",
  );
}
