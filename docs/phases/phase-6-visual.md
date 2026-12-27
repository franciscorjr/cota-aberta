# Fase 6, visual: melhorias do diagnóstico

Aprovado em 27/12/2026. Aplica os 18 defeitos do diagnóstico e parte dos itens de gosto. O chat fica para depois desta etapa.

**Referência:** `visual-referencia.zip`, com as telas (`telas/`), o código do desenho (`html/`) e o ícone (`icone/`). As pessoas do desenho são fictícias. O zip fica fora do Git.

Se o desenho e este arquivo divergirem, vale este arquivo.

## O que não fazer

- Não mudar cálculos, posições, respostas do MCP, endereços nem o cartão de compartilhamento.
- Não incluir o que é do chat: "Perguntar" no menu e "Ou faça uma pergunta" no Início.
- Não incluir o botão de busca que o desenho mostra no cabeçalho.
- Não mover "Comparar" e "Compartilhar" no Perfil: ficam onde estão hoje.
- Nenhuma biblioteca nova. A CSP não muda.
- Nenhuma cor, ícone ou destaque pode mudar conforme o valor, o partido ou o deputado.

## 1. Barra da cota-base

Vale para o percentual **da cota-base**: Ranking, Perfil e percentuais do Comparador.

- Vai de 0% a 150%, igual em todas as telas e para todos. O maior percentual do ranking até hoje é 136,9%.
- Uma linha vertical em `tx` marca 100%, a dois terços da largura, com 3 px a mais em cima e embaixo. Uma borda fina na cor do fundo a separa da barra.
- Abaixo de 0% fica vazia. Acima de 150% fica cheia. O número ao lado mostra sempre o valor real.
- No Perfil, "0%" e "100%" aparecem escritos embaixo. Na tabela do Ranking, "100%" aparece no título da coluna.
- Continua escondida dos leitores de tela.

As barras de **tipo de despesa** (Início, Perfil e Comparador) mostram partes de um total. Elas continuam de 0% a 100%, sem a linha.

## 2. Perfil

- **Acima de 100%:** o texto `OVER_QUOTA` fica sempre visível, em um quadro abaixo de "Usou R$ X de uma cota-base de R$ Y". Mesma aparência de um aviso comum.
- Para todos, visíveis sem tocar: "A cota-base é o valor que a Câmara define para cada estado." e `NOT_A_JUDGEMENT`.
- "Entenda este número" continua, sem repetir o que já está visível.
- Tirar a linha "Total usado" abaixo do painel, porque o valor já está nele.
- **Gráfico:** abre no último mês consolidado em que a pessoa estava no cargo. No mandato, no último ano com mês consolidado. Sem nenhum, no último em que estava no cargo. Quem só tem acertos abre no último do período. Nunca escolher pelo valor.
- **Tipos de despesa:** cada nome é um link para as despesas daquele tipo e período. O total da página aberta precisa ser igual ao mostrado. O perfil separa a missão oficial, portanto cada tipo leva ao seu.
- **Despesas recentes:** linha mais compacta, como no item 4.
- Em 320 px, sem rolagem para o lado.
- A coluna da esquerda não acompanha a rolagem: com os avisos, ela passa de 1.000 px de altura.

## 3. Ranking

- Texto do topo: "Compara o uso com a cota-base, o valor que a Câmara define para cada estado. Não avalia o mandato." Em um intervalo de meses, manter o texto atual e o aviso de que não há percentual.
- O aviso de 100% sai do topo. Ele aparece acima da lista, só quando alguém da página passa de 100%: "Passar de 100% não indica irregularidade. Entenda como acontece", com link para a explicação.
- Tirar "Acima de 100%: entenda por quê" de cada linha.
- **Parte do período:** quem ficou no cargo menos dias que o período consolidado mostra "Ficou 900 de 1.308 dias no cargo", com peso maior que o do partido e sem cor. Vale para anos, mandato e intervalos.
- Abaixo da lista: "A linha em cada barra marca 100% da cota-base. A posição usa o valor exato, com mais casas do que a tela mostra." Sem percentual, só a segunda frase.
- **Total de todos os deputados:** vai para baixo da lista.
- **Celular:** "Ordenar por" vai para dentro do botão, que passa a se chamar "Mais filtros e ordem". O número entre parênteses conta também a ordem, quando não for a padrão. No computador, tudo continua à vista.
- Meta: em 390 × 844, o primeiro deputado aparece sem rolar. Se não couber, diga quantos pixels faltaram.

## 4. Despesas

- **Fora do cargo e sem despesa:** o título vira "Não ocupou o cargo em 2023", sem "0 despesas" nem "R$ 0,00".
- **Fora do cargo, com acertos:** mostrar a lista e o aviso "Não ocupou o cargo neste período. Os valores são acertos de períodos anteriores."
- **No cargo e sem despesa:** continua como hoje.
- **Linha da despesa:** à esquerda, o tipo, o fornecedor e, na mesma linha, CNPJ e data. À direita, o valor e, embaixo dele, "Ver nota" ou "Sem nota". Manter os avisos de mês parcial e de estorno e o texto completo do link para leitores de tela.
- **"Sem nota":** com telefonia, auxílio-moradia ou passagem sem nota na página, explicar uma vez, no fim da lista: "A Câmara não publica o arquivo da nota de telefonia, do auxílio-moradia nem da maioria das passagens aéreas. Isso vale para todos os deputados." Se só houver outros tipos sem nota: "Sem nota: a Câmara não publicou o arquivo dessa despesa."
- **SIGEPA:** explicar a sigla uma vez, no fim da lista. É o Sistema de Gestão de Passagens Aéreas, segundo o [guia da Câmara](https://www2.camara.leg.br/comunicacao/assessoria-de-imprensa/guia-para-jornalistas/cota-parlamentar).
- "Fora do cargo" vale para os meses mostrados, inclusive com o filtro de mês.
- A página do fornecedor também passa a mostrar "Ver nota" e "Sem nota".

## 5. Comparador

- `NOT_A_JUDGEMENT` vai para junto dos percentuais, com destaque, e sai do fim.
- Abaixo dele: "A linha em cada barra marca 100% da cota-base, o valor que a Câmara define para cada estado."
- "Ficou 900 de 1.308 dias no cargo" usa a mesma regra do Ranking.
- `OVER_QUOTA` continua quando alguém passa de 100%.
- Os tipos de despesa também levam às despesas de cada deputado, e "Passagens aéreas" soma as de missão oficial.

## 6. Início

- **Computador:** à esquerda, "Veja o ranking" e, abaixo, "O que é a cota parlamentar?". À direita, "Para onde foi a cota de todos os deputados". "Por que confiar nos números" ocupa a largura toda, em três colunas.
- **Celular:** ranking, o que é a cota, para onde foi a cota, por que confiar.
- A busca ganha uma lupa decorativa.

## 7. Em todas as telas

- **Ícone:** usar os três arquivos de `icone/`, com as marcações no HTML. Apagar o `favicon.ico` do Laravel.
- **"S.PART.":** mostrar "Sem partido" nas telas e no filtro, com os mesmos endereços. O MCP e o cartão continuam com "S.PART.".
- **"Consolidado":** onde aparecer "Dados consolidados.", completar com "O prazo para entregar notas já terminou." Em "Conta só meses consolidados, até agosto de 2026.", completar com "O prazo para entregar notas desses meses já terminou."
- **Letra grande:** com a letra padrão do navegador em 200%, títulos e números crescem e nada transborda. Trocar tamanhos de letra em `px` por `rem`, inclusive o ponto de mudança `wide` (56,25rem), e deixar os seletores quebrarem a linha. Com a letra normal, nada muda de tamanho.
- **Contraste:** `--ac2` passa a `#a08a9f` no tema claro (3,17:1 com o fundo e 3,18:1 com a barra escolhida) e a `#745e73` no escuro (3,06:1 e 3,07:1).
- **Toque:** links de nomes em listas com pelo menos 44 px de altura no celular, sem aumentar muito a distância entre as linhas.
- **Rede lenta:** o filtro mantém a escolha enquanto espera. Depois de 300 ms aparece "Buscando...", anunciado para leitores de tela. Se falhar, a escolha volta e aparece "Não foi possível carregar. Confira a conexão e tente de novo." O mesmo vale para a busca, sem apagar o texto digitado.
- **Metodologia:** linhas de texto com no máximo 70 caracteres no computador. As tabelas não mudam.

## 8. Documentos

- `docs/spec.md`: barra de 0% a 150%, aviso de 100% e as outras regras novas.
- `DESIGN.md`: barra, gráfico, linha de despesa, `ac2`, tamanhos em `rem` e ícone.
- `PRODUCT.md`: só se alguma regra dele mudar.

## 9. Aceite

- [ ] Testes novos: escala da barra em -5%, 0%, 100%, 136,9% e 160%; mês inicial do gráfico; "Ficou N de M dias" em ano, mandato e intervalo; despesas fora do cargo, com e sem acertos; link de cada tipo com o mesmo total.
- [ ] `quota:verify` e `expenses:verify` com o mesmo resultado de antes.
- [ ] MCP com as mesmas respostas de antes.
- [ ] 320, 390, 900 e 1.280 px, nos dois temas, sem rolagem lateral. Letra em 200% em 390 e 1.280 px.
- [ ] Teclado e leitor de tela: nada do que era anunciado se perdeu.
- [ ] Sem JavaScript, as telas e os filtros funcionam como antes.
- [ ] `/impeccable audit` de novo, sem defeito novo. Seguem proibidos: live, bolder, overdrive, colorize, delight e animate.
- [ ] CI em até 12 minutos.
- [ ] Nenhuma fixture de `tests/fixtures` alterada.

## 10. Como trabalhar

1. Mostre primeiro um plano curto e o que achar errado ou arriscado aqui. Espere o meu "pode seguir".
2. Um commit por assunto. Sem push até eu ver as capturas.
3. No fim, entregue as capturas de antes e depois do Perfil acima de 100%, Ranking, Despesas, Comparador e Início. Use a galeria que você já tem, fora do Git.
