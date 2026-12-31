import { ErroLarp } from "../nucleo/erros.js";
import type { Agendador } from "./comum.js";
import { agendadorLinux } from "./linux.js";
import { agendadorMac } from "./mac.js";
import { agendadorWindows } from "./windows.js";

export function agendadorDoSistema(): Agendador {
  switch (process.platform) {
    case "linux":
      return agendadorLinux;
    case "darwin":
      return agendadorMac;
    case "win32":
      return agendadorWindows;
    default:
      throw new ErroLarp(`Ainda não sei agendar tarefas neste sistema (${process.platform}).`);
  }
}
