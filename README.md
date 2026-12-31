<p align="center">
  <img src="imagens/capa.png" alt="Git Larp: pareça um dev assíduo. Seu gráfico fica verde. Você continua igual." width="100%">
</p>

O Git Larp é um app pequeno que faz commits automáticos em um repositório só para isso, nos dias e horários que você escolher. Funciona com GitHub, GitLab e qualquer outro remoto git.

**Confissão:** nenhum desses commits representa trabalho. As mensagens são sorteadas de uma lista de piadas, e cada commit acrescenta uma linha a um arquivo chamado `LARP.md`, que admite tudo logo no começo.

<p align="center">
  <img src="imagens/janela.png" alt="Janela do Git Larp, com o gráfico do próximo ano, o ritmo dos commits e a lista dos próximos" width="820">
</p>

## Baixar

Os instaladores ficam na [página de versões](https://github.com/Davi-Noah/Git-Larp/releases/latest).

| Sistema | Arquivo | Como instalar |
|---|---|---|
| **Windows** 10 e 11 | `Git-Larp-…-Instalador.exe` | Abra e siga os passos. Não pede senha de administrador. |
| **macOS** 11 ou mais novo | `Git-Larp-….dmg` | Arraste o app para Aplicativos. |
| **Ubuntu, Mint, Debian** | `git-larp_…_amd64.deb` | Dois cliques, ou `sudo apt install ./git-larp_*.deb` |
| **Outros Linux** | `Git-Larp-…-x86_64.AppImage` | Marque como executável e abra. |

Você também precisa do [git](https://git-scm.com/downloads) instalado e já autenticado: se `git push` funciona no seu terminal, está pronto.

<details>
<summary><b>O Windows ou o macOS disse que não reconhece o app</b></summary>
<br>

O app não tem o certificado pago que esses sistemas esperam, então eles avisam na primeira vez.

- **Windows:** clique em "Mais informações" e em "Executar assim mesmo".
- **macOS:** tente abrir uma vez, vá em Ajustes do Sistema, "Privacidade e Segurança", e clique em "Abrir Mesmo Assim".

Se preferir não confiar, o código está todo aqui e dá para [compilar você mesmo](#compilar).
</details>

## Começar a fingir

<p align="center">
  <img src="imagens/demonstracao.gif" alt="Escolhendo a persona, aumentando os commits, tirando o domingo e arrastando no gráfico para marcar férias" width="820">
</p>

1. Crie um repositório **público e vazio**, só para isso, e clone na sua máquina.
2. No app, clique em **Procurar** e escolha a pasta dele.
3. Confira o **email**. Ele precisa estar cadastrado na sua conta, ou os commits não contam.
4. Ajuste o ritmo e clique em **Começar a fingir**.

Pode fechar a janela. O app continua ao lado do relógio e abre junto com o computador, se você quiser. Entre um commit e outro, ele usa de 2 a 5 MB de memória no Windows e no Linux, e cerca de 50 MB no macOS.

| | |
|:-:|---|
| <img src="imagens/bandeja-ativo.png" width="40" alt="Ícone verde"> | Fingindo. Passe o mouse para ver a hora do próximo commit. |
| <img src="imagens/bandeja-pausado.png" width="40" alt="Ícone cinza"> | Pausado, ou com algum problema. Abra a janela para ver qual. |

### Dias sem commit

Ninguém trabalha todo dia, nem de mentira.

- **Dia da semana:** desligue os que quiser em "Dias da semana".
- **Feriado ou férias:** clique em um dia do gráfico, ou arraste sobre vários.
- **Digitando:** `25/12` ou `20/12 a 05/01`.
- **Folga surpresa:** a chance de um dia qualquer ficar vazio, no sorteio.

## Quem você quer fingir que é?

| Persona | Um dia típico |
|---|---|
| **Estagiário** | `fix` · `fix 2` · `agora vai` · `desfaz o agora vai` |
| **Sênior** | `depende` · `não era bug, era decisão arquitetural` · `era DNS` |
| **Dev com IA** | `a IA disse que funciona` · `remove 400 linhas que ninguém pediu` |
| **Dev na sexta-feira** | `deploy e fui` · `17h59` · `segunda eu vejo` |

## O que ele faz com o seu repositório

- Só altera e commita o **`LARP.md`**. Outros arquivos, mesmo modificados, ficam como estão.
- Nunca usa `push --force`. Em caso de conflito, desfaz e avisa.
- Não pede nem guarda senha ou token. Usa o git que já está na sua máquina.
- Guarda o email só naquele repositório, sem mexer na sua configuração global.
- **Computador desligado?** Ao voltar, recupera no máximo o dia anterior. O passado fica como está.
- **Sem internet?** Os commits saem na hora certa e são enviados quando ela voltar.

## Os commits não aparecem no gráfico

| Confira | Por quê |
|---|---|
| **O email** | Precisa ser igual, letra por letra, a um dos cadastrados na sua conta. No GitHub, eles ficam em [Settings, Emails](https://github.com/settings/emails). |
| **A branch** | Só contam commits na branch principal do repositório. |
| **O repositório** | Forks não contam. Privados só aparecem com "Private contributions" ligado no seu perfil. |
| **O relógio** | O GitHub pode levar até 24 horas para atualizar o gráfico. |

Se o app mostrar um erro ao enviar, o git não conseguiu se autenticar sozinho. Com chave SSH, ela precisa estar no ssh-agent ou não ter senha. Com HTTPS, a credencial precisa estar salva, por exemplo com `gh auth setup-git`. O histórico completo fica em `~/.config/git-larp/larp.log`.

## Compilar

Com o [Rust](https://rustup.rs) instalado:

```sh
git clone https://github.com/Davi-Noah/Git-Larp.git
cd Git-Larp
cargo run --release
```

A interface é feita com [egui](https://github.com/emilk/egui), sem navegador embutido. Os scripts que montam os instaladores estão em [`instaladores/`](instaladores), e o [GitHub Actions](.github/workflows/instaladores.yml) compila e testa nos três sistemas a cada push.

## Contribuir

A melhor contribuição é uma mensagem de commit ruim. Cada persona é um arquivo de texto em [`personas/`](personas), com uma mensagem por linha. Elas precisam ser distintas e ter até 72 caracteres, e o `cargo test` confere isso.

## Licença

[MIT](LICENSE). A fonte da interface é a [Atkinson Hyperlegible Next](https://www.brailleinstitute.org/freefont/), sob a [Open Font License](fontes/OFL.txt).
