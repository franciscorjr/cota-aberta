# Product

<!-- impeccable:product-schema 1 -->

Resumo para decisões de interface. A fonte das regras é `docs/spec.md`: se este arquivo divergir dela, vale a especificação. "Cota Aberta" é nome provisório.

## Platform

web

## Users

**Principal:** qualquer pessoa que queira saber como um deputado federal usa a cota parlamentar. Não precisa conhecer a Câmara, contabilidade nem os termos da cota. Muitas vezes está no celular, com pouco tempo.

**Tarefa principal:** encontrar um deputado e entender o uso da cota. O ranking e o comparador vêm depois.

**Outros usos:**

- Ver o ranking, do maior ou do menor uso.
- Comparar dois ou três deputados.
- Conferir um número que recebeu em um cartão ou link, até a despesa e a nota na Câmara.
- Consultar os mesmos dados por meio de outra IA, pelo servidor MCP.

## Product Purpose

Mostrar quanto cada deputado federal usou da cota parlamentar (CEAP), só com dados oficiais da Câmara e as mesmas regras para todos.

**Dá certo quando** uma pessoa leiga lê a tela, explica o número com as próprias palavras e sabe que ele não é um julgamento do mandato, sem pedir ajuda.

## Positioning

- Compara cada deputado com a cota-base do próprio estado, e não só o total em reais.
- Todo número mostra período, situação (parcial ou consolidado), data da coleta e fonte.
- O cálculo é público e a mesma regra vale para todos os deputados, partidos e estados.
- Site gratuito e sem anúncios. Não é um canal oficial da Câmara.

## Operating Context

- Celular e computador, tema claro e escuro. Na primeira visita, o tema segue o aparelho.
- Uma pessoa pode chegar direto a um perfil ou ranking por um link compartilhado, sem passar pelo Início. Cada tela precisa fazer sentido sozinha.
- Toda combinação de filtros tem endereço próprio, que pode ser compartilhado.
- Os dados são verificados na Câmara todos os dias. Meses recentes são parciais: um mês só é consolidado 90 dias depois do seu último dia.

## Capabilities and Constraints

**Telas:** Início, Ranking, Perfil, Despesas, Comparador, Fornecedor, Metodologia e Compartilhar.

**Regras que a interface não pode quebrar:**

- Nenhum valor é estimado. Dado ausente aparece como ausente.
- Percentual acima de 100% aparece inteiro, sem corte e sem cor de alerta, e a tela traz a explicação.
- "Maior uso" e "Menor uso" têm sempre o mesmo destaque.
- O Início não mostra nomes de deputados antes de uma busca.
- CPF nunca aparece inteiro. Nome de passageiro nunca aparece. Pessoa física não tem página nem busca.
- O cartão de compartilhamento não traz foto nem posição no ranking.
- A `Content-Security-Policy` não é afrouxada: scripts, estilos e fontes vêm do próprio site, e as fotos vêm só da Câmara.
- As páginas públicas não abrem sessão nem gravam cookie.

**Fora do produto:** Senado, salário, verba de gabinete, emendas, votações, contas de usuário, comentários, notas para deputados e ranking de partidos.

**Termos:**

| Termo | Significado |
|---|---|
| Cota parlamentar | Valor para despesas do mandato, como passagens, escritório e combustível |
| Cota-base | Valor mensal que a Câmara define para cada estado, sem adicionais de cargo |
| Mês consolidado | Mês encerrado há pelo menos 90 dias |
| Mês parcial | Mês que ainda pode receber notas |
| Exercício | Dias em que o deputado ocupou o cargo |

**Em aberto:** nome definitivo, domínio, responsável, e-mail de contato e revisão jurídica da linguagem.

## Brand Commitments

- **Imparcial.** Nenhuma cor, ícone ou destaque sugere culpa ou elogio a um deputado.
- **Sem cores de partidos.** Também não há verde e vermelho para bom e ruim.
- **Tom sóbrio, moderno e amigável.** Não parece propaganda nem denúncia.
- **Linguagem simples.** Frases curtas, sem jargão sem explicação.
- **Os textos descrevem, não acusam.** Usar "maior uso da cota"; nunca "gastão" ou "suspeito".

## Evidence on Hand

- Dados oficiais da Câmara desde fevereiro de 2023, carregados no banco.
- Metodologia publicada no site, com exemplo fictício e tabela da cota-base.
- Resultados conferidos com as páginas da Câmara em `tests/fixtures/official_monthly_totals.csv`.
- **Não existem** depoimentos, prêmios, citações na imprensa, números de audiência nem pesquisa com usuários. Não invente.

## Product Principles

1. **Entender antes de comparar.** O número vem com o que ele significa e com o que ele não significa.
2. **A mesma tela para todos.** Nada muda por deputado, partido, estado ou tamanho do valor.
3. **Todo número leva à prova.** Da tela até a despesa e, quando existe, até a nota.
4. **O que falta aparece.** Dado ausente, parcial ou fora da conta é dito, nunca escondido.

## Accessibility & Inclusion

Meta: **WCAG 2.2, nível AA**, nos dois temas. A especificação já exige:

- contraste de pelo menos 4,5:1 nos textos;
- navegação completa por teclado, com foco visível e link para pular ao conteúdo;
- gráficos com os valores também em texto;
- informações que só fazem sentido com a tela à vista repetidas para leitores de tela.

O público inclui pessoas com pouca familiaridade com tecnologia, telas pequenas e conexões lentas.
