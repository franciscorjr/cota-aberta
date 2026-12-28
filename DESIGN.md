---
name: Linceu Parlamentar
description: Uso da cota parlamentar por deputado federal, fácil de entender e de conferir
colors:
  bg: "#ffffff"
  card: "#ffffff"
  tx: "#1c1d21"
  tx2: "#4a4c54"
  tx3: "#55575f"
  line: "#dcdde1"
  soft: "#ececef"
  tint: "#f2eef2"
  tline: "#cdbfcd"
  track: "#d5cad5"
  ac: "#5a3558"
  ac2: "#a08a9f"
  inv: "#1c1d21"
  oninv: "#ffffff"
  fmut: "#c9cad0"
  field: "#7a6a79"
  btn: "#5a3558"
  onbtn: "#ffffff"
  seg: "#1c1d21"
  onseg: "#ffffff"
  bg-dark: "#17171a"
  card-dark: "#1f1c21"
  tx-dark: "#f1f0f2"
  tx2-dark: "#c6c4ca"
  tx3-dark: "#aba9b1"
  line-dark: "#3a3a40"
  soft-dark: "#2a2a2f"
  tint-dark: "#262028"
  tline-dark: "#54475a"
  track-dark: "#4a3f4c"
  ac-dark: "#d9aeda"
  ac2-dark: "#745e73"
  inv-dark: "#0d0d0f"
  oninv-dark: "#f1f0f2"
  fmut-dark: "#b5b3ba"
  field-dark: "#9a8a9b"
  btn-dark: "#d9aeda"
  onbtn-dark: "#241426"
  seg-dark: "#f1f0f2"
  onseg-dark: "#17171a"
typography:
  display:
    fontFamily: "Public Sans Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "3.5rem"
    fontWeight: 800
    lineHeight: 1.08
    letterSpacing: "-0.035em"
  number:
    fontFamily: "Public Sans Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "4.25rem"
    fontWeight: 800
    lineHeight: 1
    letterSpacing: "-0.045em"
  headline:
    fontFamily: "Public Sans Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "2.25rem"
    fontWeight: 800
    lineHeight: 1.25
    letterSpacing: "-0.025em"
  title:
    fontFamily: "Public Sans Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "1.375rem"
    fontWeight: 800
    lineHeight: 1.2
    letterSpacing: "-0.02em"
  body:
    fontFamily: "Public Sans Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.45
  label:
    fontFamily: "Public Sans Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 700
rounded:
  xs: "2px"
  bar: "3px"
  segment: "5px"
  md: "6px"
  lg: "8px"
components:
  button-main:
    backgroundColor: "{colors.btn}"
    textColor: "{colors.onbtn}"
    rounded: "{rounded.md}"
    height: "48px"
    padding: "0 16px"
  button-link:
    backgroundColor: "{colors.bg}"
    textColor: "{colors.tx}"
    rounded: "{rounded.md}"
    height: "48px"
    padding: "0 16px"
  button-link-current:
    backgroundColor: "{colors.seg}"
    textColor: "{colors.onseg}"
  segment-current:
    backgroundColor: "{colors.seg}"
    textColor: "{colors.onseg}"
    rounded: "{rounded.segment}"
    height: "44px"
  field:
    backgroundColor: "{colors.card}"
    textColor: "{colors.tx}"
    rounded: "{rounded.md}"
    height: "48px"
    padding: "0 12px"
  search-large:
    backgroundColor: "{colors.card}"
    textColor: "{colors.tx}"
    rounded: "{rounded.md}"
    height: "56px"
    padding: "0 12px"
  panel-tint:
    backgroundColor: "{colors.tint}"
    textColor: "{colors.tx}"
    rounded: "{rounded.lg}"
    padding: "28px"
  notice:
    backgroundColor: "{colors.soft}"
    textColor: "{colors.tx}"
    rounded: "{rounded.md}"
    padding: "12px 14px"
---

# Design System: Linceu Parlamentar

Registro do visual em 27/12/2026, tirado de `resources/css/app.css` e dos componentes em `resources/js/`. Atualizado depois da etapa visual da fase 6. Descreve o que existe. Os valores do tema escuro têm o sufixo `-dark`; no código, o nome é o mesmo nos dois temas.

## Overview

**Creative North Star: "O extrato claro"**

A tela parece um extrato bem impresso: um número grande, linhas finas, valores alinhados à direita e a origem sempre por perto. A pessoa lê de cima para baixo e consegue conferir cada linha.

O visual é sóbrio e quase todo em preto, branco e cinza. Um único tom de ameixa marca links, barras e o número principal. Ele foi escolhido para não lembrar partido, alerta, aprovação nem reprovação. O tom amigável vem das palavras, das letras largas e do espaço, não de ilustrações ou efeitos.

**Key Characteristics:**

- Uma cor de destaque, igual para todos os deputados e todos os valores.
- Uma família de letras, com números da mesma largura.
- Superfícies planas, separadas por linhas e faixas.
- Uma coluna no celular e duas a partir de 56,25 rem (900 px com a letra normal).
- Tema claro e escuro com a mesma estrutura.

## Colors

Neutros frios com um só destaque ameixa. No tema escuro, o ameixa vira lilás claro.

### Primary

- **Ameixa** (`ac`, #5a3558; escuro #d9aeda): links, número principal, barras e foco do teclado.
- **Ameixa do botão** (`btn` e `onbtn`): só o botão principal, como "Copiar link".
- **Ameixa apagado** (`ac2`, #a08a9f; escuro #745e73): barras do gráfico que não estão escolhidas. Tem pelo menos 3:1 com o fundo e com a barra escolhida.

### Neutral

- **Tinta** (`tx`): texto principal, títulos e contorno dos botões.
- **Tinta secundária** (`tx2`) e **tinta de apoio** (`tx3`): explicações, partido, estado, CNPJ e datas.
- **Linha** (`line`): divisórias entre itens.
- **Cinza suave** (`soft`): avisos, fundo do seletor de período, trilho das barras e faixas entre seções no celular.
- **Papel ameixa** (`tint`), com **linha** (`tline`) e **trilho** (`track`) próprios: abertura do Início, resumo do Perfil e filtros.
- **Contorno de campo** (`field`): campos de texto e seleção.
- **Rodapé** (`inv`, `oninv`, `fmut`): fundo escuro nos dois temas.
- **Selecionado** (`seg`, `onseg`): período e sentido do ranking em uso. Preto no claro e quase branco no escuro.

### Named Rules

**The One Ink Rule.** Existe uma cor de destaque. Ela nunca muda conforme o deputado, o partido, o estado ou o tamanho do valor.

**The No Verdict Rule.** Nenhuma cor diz se um valor é bom ou ruim. Passar de 100% não muda a cor de nada.

## Typography

**Display, Body e Label Font:** Public Sans Variable, servida pelo próprio site, com `system-ui` como reserva.

Uma família só, do título ao rodapé. Títulos muito pesados e um pouco apertados; texto corrido leve e aberto. Os números usam `tabular-nums` em todo o site, para alinhar em colunas.

### Hierarchy

No código, os tamanhos e o ponto de mudança do layout usam `rem`, para acompanhar a letra padrão do navegador. Os valores abaixo são os da letra normal. Com letra maior, as linhas com valor (`amount-row`), os seletores e as grades quebram em vez de sair da tela.

- **Display** (800; 34 px no celular e 56 px no computador; 1,08): só o título do Início.
- **Number** (800, 68 px, 1): percentual do Perfil. No Comparador, a versão menor tem 36 px.
- **Headline** (800; 27 px no celular e 36 px no computador; 1,25): título das outras telas.
- **Title** (800, 22 px, 1,2): seções, com a classe `section-title`.
- **Body** (400, 16 px, 1,45): texto corrido. Avisos usam 15 px.
- **Label** (700, 14 px): rótulos de campos e do seletor de período. O texto de apoio usa o mesmo tamanho com peso 400.
- **Menores:** 13 px na última linha do rodapé; 12 px nas letras dos meses do gráfico.

## Layout

- **Largura:** até 640 px de conteúdo no celular e no tablet, e 1.120 px a partir de 900 px (`wide`). Margens de 20 px e 40 px.
- **Ranking e Despesas:** coluna de 320 px com título, período e filtros, e a lista ao lado.
- **Perfil:** coluna de 380 px com o resumo, e o gráfico e as listas ao lado.
- **Início:** ranking e o que é a cota à esquerda, para onde foi a cota à direita, o endereço para conectar uma IA em duas colunas, e as razões para confiar em três.
- **Comparador:** blocos em duas ou três colunas.
- **Metodologia:** linhas de até 70 caracteres. As tabelas usam a largura toda.
- **Celular:** tudo em uma coluna. Os painéis com fundo vão até as bordas da tela.
- **Ritmo:** múltiplos de 4 px. Seções ficam a 28 px no celular e de 36 a 56 px no computador.
- **Alvos de toque:** botões, campos e links isolados têm pelo menos 44 px de altura. No celular, os nomes em listas usam a classe `tap`, que amplia a área de toque sem afastar as linhas.

## Elevation & Depth

Superfícies planas. A profundidade vem de fundo diferente, linha ou faixa, sem sombra.

### Shadow Vocabulary

- **Menu do celular** (`shadow-lg` do Tailwind): única sombra do site, porque o menu aberto cobre a página.

## Shapes

- Cantos discretos: 8 px em painéis, 6 px em botões e campos, 5 px no item do seletor, e 2 ou 3 px nas barras.
- Contorno de 1,5 px nos botões, 2 px na busca do Início e 1 px nos outros campos e nas linhas.
- No gráfico, meses parciais têm contorno tracejado e meses fora do cargo têm fundo listrado. Assim, a diferença não depende só de cor.
- Ícones em linha, sem preenchimento: menu, tema, seta, link externo e a lupa da busca do Início, que é decorativa.
- **Logo:** retrato grego de frente, com coroa de louros, em uma cor só. O desenho é o de `resources/logo.svg` e não se ajusta. No topo, `Logo.tsx` tem uma cópia do traço, e um teste compara as duas.
  - Topo: à esquerda do nome, no mesmo link, com 8 px de espaço, na cor `ac`. Tem 36 px no celular e 40 px no computador, sem deixar o topo mais alto. Fica escondido dos leitores de tela, porque o nome já diz o que é.
  - Em telas com menos de 22,5rem (360 px com a letra normal), some antes de o nome ou o menu perderem o lugar. Com letra a 200%, some antes.
  - `site.png`: ao lado do nome, na cor dele, com 72 px.
  - **Nunca nos cartões dos deputados:** neles o destaque é dos dados.
- **Ícone do site:** o mesmo rosto, simplificado, branco em um quadrado ameixa, em `public/favicon.svg`, `favicon.ico` e `apple-touch-icon.png`.

## Motion

O site tem uma só animação: a troca de tema.

- O tema novo nasce no centro do ícone de "Trocar tema" e se abre em círculo até o canto mais distante da tela. O tema antigo fica parado embaixo, sem transparência.
- 500 ms, com `cubic-bezier(0.22, 1, 0.36, 1)`, nas duas direções. Usa a View Transitions API do navegador, em `ThemeButton.tsx` e `app.css`, sem biblioteca.
- Só o clique no botão anima. Abrir a página ou navegar não anima nada.
- A escolha é gravada na hora do clique. Um clique durante a animação a encerra e vale normalmente.
- **Movimento reduzido:** com essa opção ligada no aparelho, ou sem suporte no navegador, a troca é instantânea.

## Components

### Buttons

Retangulares e diretos, sem efeito ao passar o mouse.

- **Contorno** (`button-link`): o padrão do site. 48 px de altura, fundo da página e borda `tx`.
- **Contorno em uso:** fundo `seg` e texto `onseg`, em "Maior uso" e "Menor uso".
- **Principal:** fundo `btn`. No máximo um por tela.
- **Desativado:** opacidade de 60%, só em "Enviar cartão" enquanto a imagem carrega.
- **Foco:** contorno de 3 px em `ac`, a 2 px do elemento. No rodapé, em `oninv`.

### Period Picker

Assinatura do site e igual em todas as telas com período: trilho `soft`, itens de 44 px e o atual em `seg`. O primeiro item, "Mandato", é mais largo.

### Inputs

Rótulo sempre visível acima do campo, sem texto de exemplo. 48 px de altura, borda `field` e fundo `card`. A busca do Início tem 56 px e borda de 2 px em `tx`. A busca responde enquanto a pessoa digita.

Enquanto a resposta não chega, a escolha e o texto ficam no campo. Depois de 300 ms aparece "Buscando..." embaixo dele, e uma falha aparece no mesmo lugar (`VisitStatus`).

### Conversation

A página Perguntar. A pergunta (`h2`) fica à direita, em um balão `tint` de até 85% da largura, com cantos de 14 px e o de baixo, à direita, de 3 px. A resposta (`Answer`) fica solta na página, sem balão, nesta ordem: "Entendi assim", frase principal, lista ou barras, observações, botão de conferência e continuações.

- **Exemplos:** botões `tint` de 56 px. **Escolha de nome:** contorno `tx` de 56 px, com partido e estado embaixo. **Continuações** (`button-text`): parecem links, em `ac`, com 44 px.
- **Campo** (`QuestionField`): preso ao pé da tela, com linha `line` em cima, borda de 2 px em `tx` e o botão principal dentro. Em tela baixa ou com letra grande, volta para o lugar dele. Segue a regra dos outros campos: rótulo em cima, sem texto de exemplo.
- **Links da resposta:** sempre em outra aba, com `ExternalLink`, porque a conversa some ao sair da página.
- Recusa, erro e limite têm a aparência de qualquer resposta, sem ícone nem cor de alerta.

### Quota Bar

Percentual da cota-base (`QuotaBar`), no Ranking, no Perfil e no Comparador. Vai de 0% a 150%, igual para todos, com 8 px, ou 14 px nos painéis. Preenchimento `ac`. Uma linha em `tx` marca 100%, a dois terços da largura, com 3 px a mais em cima e embaixo e uma borda fina na cor do fundo. Abaixo de 0% fica vazia e acima de 150% fica cheia: o número ao lado mostra o valor real. É ignorada por leitores de tela, porque o número diz o mesmo.

### Part Bar

Parte de um total (`UsageBar`), como nos tipos de despesa. Vai de 0% a 100%, com 8 px e sem linha.

### Usage Chart

Doze barras, ou uma por ano, de 170 px. Cada barra é um botão que mostra valor e cota-base acima do gráfico. A escolhida usa `ac` e as outras, `ac2`. Abre no último mês consolidado em que a pessoa estava no cargo, nunca no maior valor. "Ver os valores" abre a mesma informação em tabela.

### Expense Row

À esquerda, o tipo, o fornecedor e, em uma linha, documento e data. À direita, o valor e, embaixo, "Ver nota" ou "Sem nota". O motivo de faltar a nota e a sigla SIGEPA são explicados uma vez, no fim da lista (`InvoiceNotes`).

### Lists and Tables

Linha fina entre itens, nome à esquerda e valor à direita em negrito. No computador, o Ranking é uma tabela; no celular, uma lista. Quem ficou no cargo em parte do período tem os dias em negrito, sem cor. Tipos de despesa e nomes levam às despesas.

### Panels and Notices

- **Painel** (`tint`): resumo, percentuais do Comparador e filtros.
- **Aviso** (`soft`, ou `card` dentro de um painel): explicações e listas vazias. Tem a mesma aparência em qualquer situação, sem ícone nem cor de alerta.

### Explanations

Perguntas que abrem a resposta, com `details`. Funcionam sem JavaScript.

### Address to Copy

Campo só de leitura com o endereço e, embaixo, o botão principal (`CopyLink`). Em "Conectar uma IA", o campo aparece sempre, em um painel `tint`. No Início também, sem painel e com o botão de contorno. No compartilhamento, só quando o navegador não permite copiar.

### Navigation

Logo e nome do site, cinco links e troca de tema. O nome tem 1.1875rem em qualquer tela. Quando não cabe ao lado do menu, como em 320 px, quebra em duas linhas, sem diminuir a letra. "Perguntar" só aparece com as perguntas ligadas, e com ele o Início ganha "Ou faça uma pergunta", com um ícone de balão, abaixo da busca. A página atual tem sublinhado. No celular, os links ficam atrás de "Abrir menu", com texto ao lado do ícone.

## Do's and Don'ts

### Do:

- **Do** usar `ac` para todos os valores, sejam altos ou baixos.
- **Do** dar a "Maior uso" e "Menor uso" o mesmo tamanho, peso e posição na linha.
- **Do** mostrar o número escrito ao lado de toda barra.
- **Do** marcar mês parcial e mês fora do cargo por forma e por texto.
- **Do** usar os tokens de `app.css`, que já têm valor nos dois temas.
- **Do** manter contraste de pelo menos 4,5:1 nos textos e de 3:1 entre as barras do gráfico.
- **Do** usar `rem` em tamanhos de letra e em larguras que dependem dela.

### Don't:

- **Don't** usar verde e vermelho para bom e ruim, nem cor de alerta acima de 100%.
- **Don't** usar cores de partidos.
- **Don't** usar ícones, medalhas, setas ou selos que sugiram culpa ou elogio.
- **Don't** colocar a foto do deputado junto do percentual no cartão de compartilhamento.
- **Don't** usar scripts, estilos ou fontes de outro endereço: a `Content-Security-Policy` bloqueia.
- **Don't** usar sombra para separar conteúdo.
