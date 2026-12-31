/** Erro esperado: a CLI mostra só a mensagem, sem stack trace. */
export class ErroLarp extends Error {
  constructor(mensagem: string) {
    super(mensagem);
    this.name = new.target.name;
  }
}
