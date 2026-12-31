# github-larp

Uma CLI que faz commits automáticos em um repositório só para isso, para você parecer um dev assíduo.

**Confissão:** nenhum commit feito por ela representa trabalho. As mensagens são sorteadas de uma lista de piadas, e cada commit acrescenta uma linha a um arquivo chamado `LARP.md`. O gráfico fica verde. Você continua igual.

```
fix 2: agora vai

Larp-Id: 2027-01-01#3
```

## Como usar

Você precisa do Node.js 20 ou mais novo, e do git instalado e autenticado.

1. Crie um repositório **público e vazio** em <https://github.com/new>. Use um só para o larp.
2. Instale e configure:

   ```sh
   npm install -g github-larp
   larp init
   ```

3. Veja o seu futuro e agende:

   ```sh
   larp preview
   larp install
   ```

Para só experimentar, sem instalar: `npx github-larp init`. O `larp install` exige a instalação global, porque a pasta do `npx` é temporária.

## Comandos

| Comando | O que faz |
|---|---|
| `larp init` | Pergunta tudo e cria a config |
| `larp run` | Faz os commits que já deveriam ter saído e dá push |
| `larp run --dry-run` | Mostra o que faria, sem alterar nada |
| `larp preview` | Mostra o gráfico das próximas semanas |
| `larp status` | Commits de hoje, horário do próximo e se o agendamento está ativo |
| `larp install` | Agenda o `larp run` a cada 30 minutos |
| `larp uninstall` | Remove o agendamento |

## Configuração

Fica em `~/.config/github-larp/config.json`, fora do repositório.

| Campo | O que é |
|---|---|
| `min`, `max` | Quantos commits por dia, de 0 a 30 |
| `inicio`, `fim` | Janela de horário, como `"09:00"` e `"23:00"` |
| `folga` | Chance, em %, de um dia não ter nenhum commit |
| `fuso` | Fuso horário, como `"America/Fortaleza"` |
| `persona` | `estagiario`, `senior`, `dev-ia` ou `sexta-feira` |
| `email` | Precisa estar vinculado à sua conta do GitHub |
| `seed` | Define o sorteio: a mesma seed gera sempre os mesmos dias |
| `criadoEm` | Nada é criado com data anterior a esta |

Se o computador passar dias desligado, o larp recupera no máximo o dia anterior. O passado fica como está.

## Os commits não aparecem no gráfico

- **Email:** precisa ser um dos listados em <https://github.com/settings/emails>.
- **Branch:** só contam commits na branch padrão do repositório.
- **Fork:** commits em forks não contam.
- **Repositório privado:** no seu perfil, abra "Contribution settings", acima do gráfico, e ligue "Private contributions".
- **Demora:** o GitHub pode levar até 24 horas para atualizar o gráfico.

## O agendamento não funciona

Rode `larp status` para ver onde está o log. As causas mais comuns:

- **Chave SSH com senha:** o agendador não enxerga o seu ssh-agent. Use uma chave sem senha para esse repositório, ou HTTPS com a credencial salva (`gh auth setup-git`). O `larp install` testa isso e avisa.
- **Você atualizou o Node:** o agendamento guarda o caminho do Node e da CLI. Rode `larp install` de novo.

O agendamento usa crontab no Linux, launchd no macOS e o Agendador de Tarefas no Windows.

## O que ela não faz

- Não pede nem guarda token ou senha. Usa o git da sua máquina.
- Não mexe em nenhum arquivo além do `LARP.md`, mesmo que haja outros modificados.
- Não usa `push --force`. Em caso de conflito, desfaz o rebase e avisa.
- Não altera a sua configuração global do git.

## Contribuindo

A melhor contribuição é uma mensagem de commit ruim. Cada persona é um arquivo em `src/personas/` com uma lista de textos. Para criar uma nova, adicione o arquivo e registre em `src/personas/index.ts`. Os testes pedem pelo menos 40 mensagens, distintas e com até 72 caracteres.

```sh
npm install
npm test
```

## Licença

[MIT](LICENSE)
