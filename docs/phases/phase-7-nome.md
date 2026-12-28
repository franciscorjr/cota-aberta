# Fase 7.1: novo nome

> **O executável e o pacote do Cargo continuam `cota-aberta`, de propósito.** A decisão é de 28/12/2026 e vale sobre o que este documento diz: o Laravel Cloud chama o executável por esse nome, e a troca poderia deixar o site fora do ar. O nome não aparece para o público.

O projeto passa a se chamar **Linceu Parlamentar**. "Cota Aberta" sai de tudo o que o público vê. Complementa `docs/spec.md`.

**Só comece depois que o domínio estiver registrado e a pesquisa de marca no INPI não mostrar problema.** O responsável pelo projeto confirma.

## Muda

| Lugar | Como fica |
|---|---|
| `APP_NAME`, topo, rodapé, títulos, `og:site_name`, páginas de erro e Metodologia | "Linceu Parlamentar" |
| Cartões de compartilhamento | O nome novo e o endereço de `APP_URL`. Nomes de arquivo com `linceu-parlamentar-` |
| Chat | O nome na primeira linha das instruções e no texto de privacidade |
| MCP | `server_info` com `linceu-parlamentar` e "Linceu Parlamentar", e as instruções |
| Pacote do Cargo, executável, `package.json` e `USER_AGENT` | `linceu-parlamentar` e `LinceuParlamentar` |
| README, AGENTS, PRODUCT, DESIGN e `docs/spec.md` | O nome novo. Tire "o nome é provisório" |
| Ícones | Os três arquivos de `icone/`, em `public/` |

- O nome vem de um lugar só sempre que possível. Se hoje estiver repetido no código, centralize.
- O nome tem 18 letras. Confira o topo em 320 px com "Abrir menu" e o botão de tema, com letra normal e a 200%. Se não couber, ele quebra em duas linhas, "Linceu" e "Parlamentar", sem diminuir a letra.
- Confira também a largura do nome nos cartões.

## Por que Linceu

No Início, depois de "O que é a cota parlamentar?", uma seção curta:

> **Por que Linceu?** Na mitologia grega, Linceu era o vigia dos argonautas, famoso por enxergar o que ninguém via. Aqui, a ideia é parecida: iluminar dados que já são públicos, para que qualquer pessoa possa ver e conferir.

Na Metodologia, uma entrada "O nome do site", antes de "Privacidade":

> Linceu é um personagem da mitologia grega. Ele viajou no navio Argo como vigia, porque se dizia que o olhar dele atravessava tudo, até a terra. Uma explicação antiga para o mito é que ele descia ao subsolo levando lâmpadas, para iluminar o que estava escondido no escuro. O nome lembra que os dados já existem e são públicos. O site só ajuda a enxergar.

Não use palavras como "desmascarar", "flagrar" ou "revelar segredos". O site não faz acusações.

## Não muda

- Banco, tabelas, cálculos, endereços das páginas, nomes das variáveis de ambiente e nomes das ferramentas do MCP.
- `tests/fixtures`, textos das fases antigas em `docs/phases/` e cores.
- Nome do repositório no GitHub e do app no Laravel Cloud. Isso é feito depois, com o domínio. Por isso, os links para o repositório continuam iguais.

## Atenção na publicação

O executável muda de nome. No Laravel Cloud, o comando de início, a migração, a fila e as tarefas agendadas chamam `/var/www/bin/cota-aberta`. Liste no relatório cada lugar que depende desse nome, para as configurações serem trocadas junto com a publicação. Se isso puder deixar o site fora do ar entre uma etapa e outra, mantenha o nome antigo do executável e me diga.

## Dois ajustes do chat, no mesmo lote

1. `LONGEST_CALL` passa de 8 para 10 segundos, e `LONGEST_REQUEST`, de 18 para 19. A soma das esperas continua cabendo, abaixo dos 20 segundos da hospedagem. A primeira chamada do dia chegou a 7,8 segundos.
2. A explicação de que meses não têm percentual só aparece quando a pergunta escrita fala em percentual, porcentagem, "por cento" ou "%". Nos outros casos, a resposta usa o total sem explicar.

## Pronto quando

- [ ] Uma busca por "Cota Aberta" e "cota-aberta" só encontra os links do repositório, os documentos das fases antigas e o que este arquivo manda manter.
- [ ] Todos os testes passam, e os números do MCP e das verificações continuam idênticos. Nele, só mudam o nome e as instruções.
- [ ] Capturas do Início, do Ranking, do Perguntar, da Metodologia e de um cartão, em 320, 390 e 1.280 px, nos dois temas.

Um commit para o nome e outro para os ajustes do chat, sem push. Pare e mostre o relatório. Não chame a API de verdade.
