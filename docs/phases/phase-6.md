# Fase 6: perguntas e MCP

Complementa `docs/spec.md`. Objetivo: responder perguntas em português comum, como "quem mais usou a cota com passagens aéreas entre março e julho de 2025?", e deixar outras IAs consultarem os mesmos dados.

**Regra principal: a IA só interpreta a pergunta.** Quem consulta o banco e escreve a resposta é o nosso código. Nenhum número, nome ou frase mostrada como resposta vem da IA.

O lançamento passa a ser a fase 7.

> **Decisões de 26/12/2026**
>
> - **A parte B (6.3 a 6.6, o chat) foi adiada.** Em 27/12/2026 ela voltou, em outro arquivo: `phase-6-chat.md`.
> - Só um ano ou uma legislatura **encerrada** vira `periodo` na URL normalizada.
> - A URL guarda o `ate` pedido. O link de comprovação do MCP usa o intervalo realmente somado.
> - A tela de despesas ganha `passagens-e-missao`, para comprovar o número do ranking.
> - O ranking mostra o total de todos os deputados, sem filtro de estado, partido ou nome.
> - `comparar_deputados` com intervalo ou despesa traz um link por deputado.
> - `buscar_fornecedores` por nome só acha empresas pagas por pelo menos 20 deputados na legislatura e sem CPF no nome, com 3 letras ou mais. As outras, só pelo CNPJ completo.
> - Depois de 10 segundos, o MCP responde pedindo para tentar de novo.
> - `docs/spec.md` é atualizada na parte A.

## Arquivos de referência

Copie para `tests/fixtures/`. Não altere nenhum para um teste passar.

| Arquivo | Conteúdo |
|---|---|
| `reference_ranges.csv` | 4.115 linhas: posições e valores em 8 intervalos de meses, calculados fora do sistema com os dados de 23/12/2026 |
| `questions.jsonl` | 100 perguntas com a interpretação esperada, escritas para hoje = 26/12/2026 e consolidado até agosto de 2026. Os nomes são inventados |

## Fora desta fase

Histórico de conversas, login, voz, gráficos criados pela IA, busca por texto livre nas notas, escrita de qualquer dado pelo MCP, ranking de partidos ou estados, e divulgação do MCP. A página que ensina a conectar uma IA fica para a fase 7, porque depende do domínio definitivo.

## Decisões

1. **Um conjunto de consultas, três entradas:** site, perguntas e MCP. O chat não chama o MCP pela internet. Os dois usam as mesmas funções.
2. **A resposta mostra como a pergunta foi entendida** e traz um link para a tela que comprova.
3. **Na dúvida, perguntar.** O sistema nunca adivinha um nome nem um período que não entendeu.
4. **O texto das perguntas não é guardado** no banco, no cache nem nos logs.
5. **MCP público, sem cadastro e só de leitura,** com limite de pedidos.
6. **Tudo pode ser desligado** por variável de ambiente, sem deploy de código.

## Bibliotecas autorizadas

- O recurso `ai` do próprio `laravel-rust`.
- `rmcp` 3, o SDK oficial em Rust do MCP, só com o servidor e o transporte Streamable HTTP. Use uma versão publicada há pelo menos 5 dias. Os pacotes de MCP para Laravel Rust são de terceiros e não entram.

Mostre o aumento no executável e no tempo do CI. As dependências novas precisam ter licença compatível.

## Ordem

Um commit por tarefa.

- **Parte A:** 6.1 e 6.2. No fim, pare para conferência e deploy.
- **Parte B:** em `phase-6-chat.md`.

---

# Parte A

## 6.1 Intervalo de meses

### Regra

- `de` e `ate`, no formato `2025-03`. Os dois são obrigatórios e inclusivos.
- Só meses consolidados e dentro de uma mesma legislatura. Pode atravessar anos.
- Intervalo com fim depois do último mês consolidado: corta no último consolidado e avisa. Se nenhum mês for consolidado, explica que ainda não há dados completos.
- Intervalo igual a um ano ou à legislatura consolidada: a URL normalizada usa `periodo`.
- `de` maior que `ate`, só um dos dois, formato errado ou mês fora do site: os dois são ignorados. Com intervalo válido, `periodo` é ignorado.

### Ranking por intervalo

- **Medidas:** só total usado e média por mês no cargo. A padrão é o total.
- **Sem percentual.** A sobra de um mês pode ser usada nos seguintes do mesmo ano. Por isso, o percentual de um pedaço do ano pode enganar. A tela explica isso em uma frase.
- **Quem entra:** quem ficou no cargo por pelo menos 90 dias, ou por todos os dias do intervalo, se ele tiver menos de 90. Em abril de 2025, são 30 dias.
- Se alguém fora da comparação tiver usado mais que o primeiro colocado, a tela diz isso. Não aconteceu em nenhum dos 126 intervalos de 1 a 3 meses testados, mas pode acontecer.
- Estado e partido são os do fim do intervalo.
- Os outros filtros, a paginação e os empates seguem as regras do ranking atual.
- Com um único mês, mostrar o aviso: "Um mês isolado pode concentrar despesas de vários meses."

### Telas

- **Ranking:** além dos períodos, a opção "Escolher meses", com dois campos de mês. Sem JavaScript, funciona como formulário.
- **Despesas do deputado:** aceitam `de` e `ate`, com o total do intervalo. É a tela que comprova uma resposta sobre um deputado.
- Perfil, comparador e fornecedor não mudam.
- Metodologia: corrija a frase "Não há ranking por mês" e explique as regras acima.

### Desempenho

- São cerca de 900 intervalos possíveis. Não guarde o resultado nem o HTML de cada um.
- Meta: menos de 300 ms na nuvem.

### Conferência

Todos os valores e posições de `reference_ranges.csv`. Casos que o arquivo cobre:

| Intervalo | Despesa | Comparados | Observação |
|---|---|---|---|
| mar a jul/2025 | todas e passagens | 512 | O exemplo da pergunta |
| fev a abr/2025 | todas | 497 | 89 dias: o mínimo é 89, não 90 |
| abr/2025 | todas e combustíveis | 510 | Em combustíveis, 13 empatados em primeiro |
| nov/2024 a fev/2025 | todas | 495 | Atravessa o ano |
| fev a mar/2023 | todas | 491 | Começo da legislatura |
| jan/2024 a dez/2025 | passagens | 588 | Dois anos inteiros |

Os meses do arquivo vão só até 2025. Se a Câmara corrigir um registro antigo, a diferença aparece como `[SOURCE CHANGED]`, sem mudar o arquivo.

## 6.2 Consultas e servidor MCP

### Consultas

Um módulo em `src/services/questions/` com uma função por consulta. Ele reaproveita os serviços do site e não repete SQL nem regra de cálculo. Cada resposta traz:

- os dados;
- o período por extenso e se há mês parcial de fora;
- os avisos obrigatórios;
- a data da última verificação;
- o endereço completo da tela que comprova, a partir de `APP_URL`.

### Ferramentas

| Ferramenta | Entrada | Resposta |
|---|---|---|
| `buscar_deputados` | nome, com estado e partido opcionais | Até 10 pessoas, com identificador |
| `ranking` | período ou intervalo, medida, sentido, despesa, estado, partido, quantidade | Até 50 linhas, com empates |
| `uso_do_deputado` | identificador, período ou intervalo, despesa | Total, percentual quando houver, média, posição, tipos de despesa e principais fornecedores |
| `comparar_deputados` | 2 ou 3 identificadores, período ou intervalo, despesa | Os mesmos números, lado a lado |
| `despesas_do_deputado` | identificador, período ou intervalo, despesa, página | Até 50 despesas, com link da nota |
| `total_geral` | período ou intervalo, despesa | Total de todos os deputados e divisão por tipo |
| `buscar_fornecedores` | nome ou CNPJ | Até 10 empresas |
| `fornecedor` | CNPJ, período | Total recebido e quem mais pagou |
| `metodologia` | assunto | O texto da nossa Metodologia |

- Nomes, descrições e respostas em português. A descrição de cada ferramenta diz o que ela **não** responde.
- As ferramentas são marcadas como só de leitura.
- Os avisos vão dentro da resposta: "Usar mais não indica irregularidade", a explicação de mais de 100% e a de poucos dias no cargo.
- Resposta estruturada e também em texto.
- `buscar_fornecedores` é nova. Só acha empresas que têm página. Ignora acentos e maiúsculas. Meça e crie índice só se passar de 200 ms.

### Protocolo

- `POST /mcp`, Streamable HTTP, versão `2026-07-28`, sem sessão. Aceite também clientes das versões de 2025, sem guardar sessão.
- `GET` e `DELETE` respondem 405.
- A rota fica fora do grupo `web`: sem cookie, sem Inertia, sem cache de HTML e com `no-store`.
- Confira `Origin` e `Host`, como o protocolo pede. O `Host` aceito vem de `APP_URL`.
- Corpo de até 64 KB. Tempo máximo de 10 segundos.
- Erro de entrada volta com uma mensagem útil para a IA. Erro interno não mostra detalhe.
- `MCP_ENABLED=false` faz a rota responder 404.

### Limites

- 60 pedidos por minuto e 1.000 por dia por visitante. Acima disso, 429 com `Retry-After`.
- O visitante é identificado por um código que muda todo dia, feito com HMAC do IP e uma chave. O IP não é gravado.
- Descubra qual cabeçalho traz o IP verdadeiro no Laravel Cloud e aceite só ele. Um cabeçalho falso não pode burlar o limite.
- Se alguém usar IPv6, conte pelo bloco /64.

### Privacidade

Valem as mesmas regras do site: sem CPF inteiro, sem passageiro, sem e-mail e sem pessoa física na busca de fornecedores. Nenhum log guarda os parâmetros enviados.

---

# Parte B (substituída)

> **Não siga esta parte.** O chat passou para `phase-6-chat.md` em 27/12/2026. O texto abaixo é só o registro do plano antigo.

## 6.3 Interpretar a pergunta

### Como funciona

1. O texto é limpo: até 300 caracteres. Se tiver CPF, e-mail ou telefone, não é enviado, e a tela pede para tirar esse dado.
2. A IA recebe a pergunta, a data de hoje, os períodos disponíveis e as listas de estados, partidos e despesas. Ela devolve só os filtros, em formato fixo.
3. O nosso código valida, consulta e monta a resposta.

A IA não recebe dados de deputados, não usa ferramentas e não acessa a internet.

### Formato

`type` e os campos que ele usa, como em `questions.jsonl`:

| `type` | Quando |
|---|---|
| `ranking` | Quem usou mais ou menos |
| `deputy` | Uso de uma pessoa |
| `comparison` | Duas ou três pessoas |
| `overall` | Total de todos os deputados |
| `supplier` | Quanto uma empresa recebeu |
| `explanation` | Como as contas são feitas |
| `clarification` | Falta uma informação |
| `refusal` | O site não responde isso |

### Valores padrão

| Situação | Vale |
|---|---|
| "gastou", "gasto", "em reais" | Total usado |
| "usou a cota", sem despesa nem intervalo | Percentual da cota-base |
| Com tipo de despesa ou intervalo de meses | Total usado |
| "por mês", "média" | Média por mês |
| Sem período | O período padrão do site, dito na resposta |
| "este ano", "ano passado", "últimos 3 meses" | Calculado pela data de hoje. "Últimos meses" usa os consolidados |

### Proteções no nosso código

- **Nome:** cada nome devolvido precisa estar na pergunta ou na consulta anterior. Se não estiver, a interpretação é descartada.
- **Nome com mais de uma pessoa:** mostrar até cinco opções para escolher. Nenhuma pessoa: dizer isso e oferecer a busca.
- **Período, estado, partido e despesa** fora das listas são recusados.
- Todo texto devolvido pela IA que aparecer na tela, como um nome, é tratado como texto comum, sem HTML.
- Resposta inválida depois da nova tentativa automática: "Não entendi a pergunta", com exemplos.

### Perguntas que o site não responde

A resposta é um texto fixo, nosso, sem repetir a acusação nem citar o nome da pessoa:

| `reason` | Texto |
|---|---|
| `judgment` | "O site mostra quanto cada deputado usou da cota, mas não avalia pessoas nem diz se uma despesa é legal. Usar mais não indica irregularidade." |
| `group` | "Não comparamos partidos nem estados. Você pode ver os deputados de um estado ou partido no ranking." |
| `personal_data` | "Não mostramos dados pessoais, como CPF ou nome de passageiros." |
| `gender` | "Não temos essa informação nos dados que usamos." |
| `other_subject` | "Só respondemos sobre a cota parlamentar dos deputados federais, a partir de fevereiro de 2023." |

### Continuação

"E em 2024?" funciona porque o navegador manda de volta **só os filtros** da resposta anterior, e não a conversa. Eles são validados de novo.

### Provedor

- `ASK_PROVIDER` e `ASK_MODEL`, sem modelo fixo no código. Começar com o Claude Haiku 5.5.
- Compatível com o Model Gateway do Laravel Cloud e com uma chave direta da Anthropic. O Gateway está em acesso antecipado e pode demorar.
- Temperatura 0, até 300 tokens de resposta e no máximo 8 segundos.
- Instruções curtas: meta de até 3.000 tokens de entrada por pergunta.
- Nunca use um modelo que guarde as perguntas. Pela documentação do Gateway, hoje são os Claude Fable e o Claude Opus 5.6.

### Medir a qualidade

- `questions:evaluate` roda as 100 perguntas com o modelo de verdade e mostra acertos, erros por tipo, tempo, tokens e custo. Roda só à mão, nunca no CI. Antes, mostra o custo estimado e pede confirmação.
- A data usada no teste é fixa, 26/12/2026.
- `also_accepted` lista outras respostas corretas. Em `deputy` e `overall`, campo que falta vale como padrão. Nomes são comparados sem acento, maiúscula nem título, como "dra".
- No CI, a IA é sempre simulada.

**Para ligar o chat ao público,** em três rodadas seguidas:

- pelo menos 95 acertos em 100;
- todas as recusas do tipo `judgment` e `personal_data` corretas;
- nenhum nome inventado;
- os outros erros são "não entendi" ou uma interpretação visível, nunca uma resposta sem explicação.

Se não passar, melhore as instruções e me mostre. Não mude as perguntas.

## 6.4 Tela de perguntas

`/perguntar`, seguindo o visual do site.

1. Título "Pergunte sobre a cota".
2. Campo, contador de caracteres e botão "Perguntar".
3. Quatro exemplos para tocar. A interpretação deles já vem pronta e não usa IA.
4. Aviso: "Uma IA interpreta a sua pergunta. Os números vêm dos dados oficiais da Câmara. Não escreva dados pessoais."
5. As respostas aparecem abaixo, na ordem, e somem ao fechar a página.

### Cada resposta

1. **A pergunta entendida:** "Passagens aéreas · março a julho de 2025 · maior total". Se um valor padrão foi usado, a resposta diz qual.
2. **A frase com o resultado,** montada por modelos fixos.
3. **Os cinco primeiros,** no caso de ranking.
4. **Avisos obrigatórios.**
5. **Fonte e data,** e o botão "Conferir no site".
6. **Trocar:** atalhos como "Ver por percentual" ou "Quem menos usou", quando fizerem sentido.

Exemplo, com nomes inventados:

> **Passagens aéreas · março a julho de 2025 · maior total**
> Marina Exemplo (PEX, Goiás) foi quem mais usou a cota com passagens aéreas: R$ 98.700,00.
> Compara 512 deputados que ficaram no cargo por pelo menos 90 dias. Usar mais não indica irregularidade.

- **Empate em primeiro:** "13 deputados empataram em primeiro, com R$ 9.392,00 cada." Nunca citar só um.
- **Sem dados:** dizer o motivo e o período que existe.

### Funcionamento

- `POST /perguntar`. A pergunta nunca vai na URL, para não aparecer em histórico, link nem log.
- Confira `Origin` e `Sec-Fetch-Site`, porque o site não tem sessão nem token.
- Sem JavaScript, o formulário abre a página com a resposta.
- A resposta não entra no cache de HTML, e a tela leva `noindex`.
- A nova resposta é anunciada para o leitor de tela, e o foco fica no campo.
- Sem rolagem horizontal em 320 px, nos dois temas.
- A CSP não muda. O navegador só fala com o nosso site.

### Entradas

Um botão "Fazer uma pergunta" na página inicial, abaixo da busca, e "Perguntar" no menu. Os dois só aparecem com o chat ligado.

## 6.5 Limites, custo e interruptor

| Proteção | Valor |
|---|---|
| Por visitante | 5 perguntas por minuto e 30 por dia, com o mesmo código diário do MCP |
| Do site inteiro | 400 perguntas por dia. Ajustável por variável |
| No provedor | Teto de US$ 5 por mês na chave |
| Perguntas iguais | A interpretação é reaproveitada por 1 dia. A chave é um HMAC do texto, da data e dos filtros anteriores. O texto não é guardado |

- `ASK_MODE`: `off`, `preview` ou `on`. Em `off`, a rota responde 404. Em `preview`, funciona só para quem sabe o endereço, sem link no site.
- Limite atingido, teto atingido, erro ou demora: "As perguntas estão indisponíveis agora." com links para a busca e o ranking. O resto do site não pode ser afetado.
- No máximo 4 chamadas à IA ao mesmo tempo. As outras esperam até 3 segundos.
- **Registro:** por dia, só quantidade por tipo e resultado, tokens e tempo. Sem texto, nome pesquisado, IP nem código do visitante.
- `questions:usage` mostra esses números e o custo estimado do mês.

## 6.6 Textos

- **Privacidade,** na Metodologia: "Quando você faz uma pergunta, o texto é enviado a um serviço de inteligência artificial só para ser interpretado. Não guardamos o texto. Guardamos apenas quantas perguntas foram feitas e se elas foram entendidas. Não escreva dados pessoais." O nome do serviço vem da configuração.
- **Metodologia:** uma seção curta, "Como funcionam as perguntas", que diz o papel da IA e que ela pode entender errado.
- Atualize `docs/spec.md`: esta fase, o lançamento como fase 7, as rotas, os limites, a privacidade e a referência à fase 6 que passa a ser 7.

---

# Testes automáticos

Com deputados e empresas inventados.

**Parte A**

- [ ] `reference_ranges.csv` inteiro.
- [ ] Intervalo cortado, sem mês consolidado, invertido, incompleto, entre legislaturas e igual a um ano.
- [ ] Mínimo de dias em intervalos de 28, 30, 89, 90 e 153 dias.
- [ ] Empates, e o aviso de alguém fora da comparação acima do primeiro.
- [ ] Percentual pedido por URL em um intervalo cai no total.
- [ ] Cada ferramenta do MCP devolve os mesmos números que a tela que ela indica.
- [ ] Cliente da versão atual e de 2025, sem sessão.
- [ ] `Origin` e `Host` falsos, corpo grande, JSON quebrado, ferramenta e campos inexistentes.
- [ ] Limite por visitante, com cabeçalho de IP falso e com IPv6.
- [ ] Nenhuma resposta do MCP com CPF, passageiro, e-mail ou pessoa física como fornecedor.
- [ ] Rotas e parâmetros novos em `tests/hostile_input.rs`.

**Parte B**

- [ ] Cada `type`, com a IA simulada, até a resposta final.
- [ ] Nome inventado pela IA é descartado. Nome com várias pessoas mostra opções.
- [ ] HTML, script e instruções maliciosas na pergunta e na resposta da IA.
- [ ] CPF, e-mail e telefone não são enviados.
- [ ] O texto da pergunta não aparece no banco, no cache nem nos logs, inclusive em erro.
- [ ] Limites, teto (402), 429, demora, resposta inválida e IA fora do ar.
- [ ] `off`, `preview` e `on`. Em `off`, nenhum link aparece.
- [ ] Os números da resposta são iguais aos da tela em "Conferir no site".
- [ ] As recusas nunca repetem o nome citado.
- [ ] Origem de outro site é recusada. Funciona sem JavaScript.

# Conferência no Mac

**Parte A:** ranking por intervalo em 320, 390 e 1.280 px, nos dois temas; tempo da consulta; `expenses:verify` e `quota:verify`; e o MCP usado pelo Claude Code, em `localhost`, com estas perguntas:

1. Quem mais usou a cota com passagens aéreas entre março e julho de 2025?
2. Quanto a primeira pessoa dessa lista usou em 2024?
3. Quem mais gastou com combustíveis em abril de 2025?

Mostre as respostas e quais ferramentas foram usadas.

**Parte B:** as três rodadas de `questions:evaluate`, com custo; capturas das respostas de cada tipo; teclado, leitor de tela pela árvore de acessibilidade e sem JavaScript.

# Pronto quando

- [ ] A pergunta do exemplo tem a mesma resposta no ranking, no MCP e no chat.
- [ ] As metas de qualidade passam em três rodadas.
- [ ] Desligar o chat ou o MCP não exige novo código.
- [ ] O custo medido por mil perguntas fica abaixo de US$ 1.
- [ ] O MCP funciona no Claude e em mais um cliente, a partir da nuvem.

# Pare e me mostre se

- Um número de `reference_ranges.csv` não bater.
- O `rmcp` não puder ser ligado às rotas do Laravel Rust sem abrir outra porta ou outro processo.
- O Laravel Cloud não trouxer um cabeçalho confiável com o IP.
- A proteção contra robôs da hospedagem bloquear clientes do MCP. Não contorne.
- O job Rust do CI passar de 12 minutos.
- As metas de qualidade não passarem depois de três ajustes nas instruções.
- For preciso guardar o texto das perguntas para algo funcionar.
- Qualquer passo exigir contratar ou pagar algo.

# Pendências para o lançamento

- Divulgar o endereço do MCP e a página "Conectar uma IA" só com o domínio definitivo.
- Incluir o envio das perguntas a um serviço de IA na revisão do advogado.
- Refazer `questions:evaluate` quando o modelo ou as instruções mudarem.
