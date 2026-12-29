# Linceu Parlamentar: especificação

Versão 1.9, 29/12/2026.

Site gratuito e sem anúncios que mostra quanto cada deputado federal usou da cota parlamentar (CEAP), só com dados oficiais da Câmara e as mesmas regras para todos.

Referências:

- Metodologia, fonte das regras de negócio: https://claude.ai/artifact/BJcqmvQ7ThGntFZhKX3MEU
- Desenho das telas: https://claude.ai/artifact/MBAwjTCc1moJxidZGGfQdV
- Teste de referência: `tests/fixtures/official_monthly_totals.csv`

Se esta especificação e a metodologia divergirem, pare e pergunte. Não escolha uma das duas.

## 1. Escopo

**Entra na primeira versão**

- Deputados federais da 57ª legislatura (1º/2/2023 a 31/1/2027) e da 58ª (1º/2/2027 a 31/1/2031).
- Início, perfil, ranking, comparador, fornecedor, metodologia e compartilhamento.
- Ranking e despesas por intervalo de meses, e um servidor MCP público, só de leitura, para outras IAs consultarem os mesmos dados.
- Perguntas em português, em `/perguntar`. Uma IA só interpreta a pergunta. Começa desligado (`ASK_MODE`).
- Celular e computador, tema claro e escuro.

**Não entra**

- Senado, salário, verba de gabinete e emendas.
- Contas de usuário, comentários e notas para deputados.
- Ranking de partidos. O percentual da cota-base em um intervalo de meses (seção 5.5).
- Página ou busca de pessoas físicas, assessores e passageiros.

**Regras que valem para todo o código**

1. Nenhum valor é estimado. Dado ausente aparece como ausente.
2. Nenhuma regra muda por deputado, partido ou estado.
3. Os textos descrevem, não acusam. Usar "maior uso da cota", nunca "gastão" ou "suspeito".
4. "Maior uso" e "Menor uso" têm sempre o mesmo destaque.
5. Todo número mostra período, situação (parcial ou consolidado), data da coleta e fonte.

## 2. Stack

| Parte | Escolha |
|---|---|
| Framework | Laravel Rust, versão fixada no `Cargo.toml` (0.5.x em dez/2026), `Cargo.lock` no Git |
| Rust | 1.99 ou mais recente |
| Tela | Inertia, React, TypeScript, Tailwind, com SSR |
| Banco | PostgreSQL 19 (Serverless Postgres na nuvem, Docker local) |
| Cache | Postgres no início, Valkey no lançamento |
| Fila | Fila gerenciada Flex na nuvem, `database` local |
| Arquivos | Object Storage do Laravel Cloud |
| IA das perguntas | API da Anthropic, com `laravel::http::client`. Modelo em `ASK_MODEL`, hoje o Claude Haiku 5.5 |
| Hospedagem | Laravel Cloud, us-east-1, plano Starter. Sem outra CDN |

O Laravel Rust ainda está na série 0.x. Antes de usar uma API do framework, confira a documentação da versão fixada. Comentários de código sempre em inglês.

## 3. Organização do código

```text
cota-aberta/
├── crates/
│   └── cota-core/          # Pure rules: no database, HTTP or framework
│       └── src/
│           ├── money.rs     # Amounts in integer cents
│           ├── usage.rs     # Sign rule
│           ├── quota.rs     # Base quota tables and proration
│           ├── period.rs    # Legislatures, partial and settled months
│           ├── exercise.rs  # Days in office
│           ├── ranking.rs   # Eligibility, order and ties
│           ├── role.rs      # Roles that may add to the quota
│           ├── supplier.rs  # How suppliers are told apart
│           ├── timeline.rs  # The periods and months a visitor can choose
│           └── privacy.rs   # CPF masking
├── src/                     # Laravel: routes, jobs, models, cache
├── resources/js/            # React pages and components
├── database/migrations/
├── tests/fixtures/
└── docs/spec.md
```

`cota-core` não depende do Laravel. Assim, a regra pode ser testada sozinha e sobrevive a mudanças do framework.

### Desenvolvimento com IA

- Ferramentas: PhpStorm e Claude Code, no macOS.
- O Laravel Boost oficial é para PHP e não será usado. O projeto Laravel Rust já traz `AGENTS.md`, `CLAUDE.md`, skills em `.agents/skills/` e os guias da versão instalada.
- As regras deste projeto ficam em uma seção própria do `AGENTS.md`, que manda ler esta especificação antes de programar.
- Antes de cada commit: `cargo test --workspace`, `cargo fmt`, `cargo clippy --workspace --all-targets`, `npm run types:check`, `npm run check` e `npm test`.
- Um commit por tarefa, em inglês. Nenhuma regra de cálculo muda sem mudar antes a metodologia.

## 4. Fontes de dados

| Dado | Origem |
|---|---|
| Despesas | Arquivo anual em CSV dos Dados Abertos da Câmara |
| Nome, foto, partido, estado e exercício | API dos Dados Abertos da Câmara |
| Cargos que podem aumentar a cota | API e arquivo de órgãos dos Dados Abertos da Câmara |
| Cota-base | Tabelas da seção 6, gravadas por migração |

Os endereços exatos de download e os campos da API devem ser confirmados na fase 0.

### 4.1 Formato do CSV

- UTF-8 com BOM, separador `;`, campos entre aspas, ponto como separador decimal e 32 colunas.
- **Há quebras de linha dentro de `txtTrecho`** (25 casos). Use um leitor de CSV; nunca divida o arquivo por linhas.
- Leia em fluxo, sem carregar o arquivo inteiro na memória. Cada ano tem até 85 MB.
- O texto `NA` em `sgUF` é um valor real, usado por lideranças. Não o converta em nulo.
- `datEmissao` pode vir vazia (29.636 linhas). O mês da despesa é sempre `numAno` + `numMes`.
- `vlrGlosa` e `vlrRestituicao` podem vir vazios.
- `txtCNPJCPF` tem pontuação irregular. Remova só a pontuação e os espaços, e converta para maiúsculas. **CNPJ** tem 14 posições: 12 números ou letras, seguidos de 2 números. **CPF** tem 11 números. Outro formato rejeita a carga.
- O dígito verificador do CNPJ não é conferido: a Câmara publica alguns errados, e o site mostra o que ela publica.
- CPF também aparece em `txtNumero` (68 casos) e em `txtFornecedor`.
- `ideCadastro` vazio indica liderança partidária, não deputado.
- **`ideDocumento` é texto:** em 71.648 linhas de 2025 e 2026 não é um número, e em 17 está vazio.
- **`ideDocumento` se repete e não serve como chave única.** Há também 31 linhas idênticas que a Câmara conta nos totais. Nunca remova duplicatas.

## 5. Regras de cálculo

### 5.1 Valor usado

A soma direta de `vlrLiquido` está errada, porque o sinal muda conforme a forma de pagamento. Quem define se o valor soma ou subtrai é o sinal de `vlrDocumento`:

```rust
/// Amounts are integer cents to avoid floating point errors.
pub fn used_cents(document: i64, net: i64) -> i64 {
    document.signum() * net.abs()
}

#[cfg(test)]
mod tests {
    use super::used_cents;

    #[test]
    fn follows_the_sign_of_the_document() {
        assert_eq!(used_cents(10_000, -10_000), 10_000); // reimbursed expense
        assert_eq!(used_cents(74_210, 74_210), 74_210); // ticket issued by the Chamber
        assert_eq!(used_cents(-51_830, -51_830), -51_830); // cancelled ticket
    }
}
```

O uso de um mês pode ser negativo. Não limite a zero.

### 5.2 As três medidas

| Medida | Fórmula |
|---|---|
| Total usado | Soma do valor usado |
| Média por mês | Total ÷ meses de exercício, com mês incompleto proporcional aos dias |
| Percentual da cota-base | Total ÷ soma das cotas-base mensais × 100 |

- A cota-base do mês usa o estado do deputado, a tabela vigente e os dias de exercício.
- O cálculo para no último mês com tabela. Os meses seguintes ficam fora do site, inclusive os valores e as notas, até a tabela nova entrar. O rodapé e a Metodologia explicam. Uma tabela que falta antes do fim da série, ou só para um estado, impede a publicação.
- O dia da entrada e o da saída contam como dias de exercício (Ato da Mesa 43/2009, art. 11 e 12). Na suspensão, o dia em que ela começa não conta.
- Licença sem convocação de suplente não reduz a cota-base.
- Adicionais por cargo ficam fora da conta. Os cargos que podem gerar adicional aparecem só no perfil, com nome e datas. O ranking e o cartão não os mostram, porque alcançariam cerca de dois terços dos deputados.
- Percentual acima de 100% é mantido e explicado: o valor real aparece sempre, sem corte e sem cor de alerta. A ordem segue o percentual, com a mesma regra para todos.
- **Barra da cota-base:** vai de 0% a 150%, igual no ranking, no perfil e no comparador, com uma linha vertical em 100%. Abaixo de 0% fica vazia e acima de 150% fica cheia; o número ao lado mostra sempre o valor real. As barras de tipo de despesa mostram partes de um total e vão de 0% a 100%, sem a linha.
- O total em reais de um ano soma todos os deputados com exercício na legislatura, mesmo sem exercício naquele ano, para a soma dos anos ser igual ao total da legislatura. Contagem, ranking e medianas usam só quem teve exercício no período.
- Arredonde só na exibição: uma casa no percentual, duas em reais. A ordenação usa o valor sem arredondar.

### 5.3 Meses parciais e consolidados

Um mês é consolidado quando já passaram 90 dias do seu último dia. Em 23/12/2026, o último mês consolidado é agosto de 2026.

### 5.4 Legislatura

É definida pelo mês da despesa, não por `codLegislatura`, que vem vazio em 39 linhas de fevereiro de 2023. Janeiro de 2023 fica fora. Janeiro de 2027 pertence à 57ª.

### 5.5 Ranking

- Períodos: ano, legislatura ou intervalo de meses, descrito abaixo. Usa só meses consolidados, no total e na cota-base.
- Entra quem tem pelo menos 90 dias de exercício no período consolidado. Quem não usou nada entra com 0%.
- Ordem padrão: percentual da cota-base. Alternativas: total usado e média por mês.
- Valores iguais recebem a mesma posição.
- Filtros: nome, estado, partido no fim do período e tipo de despesa. O filtro de despesa tem seis opções: "Passagens aéreas" soma as de missão oficial.
- **Explicação de 100%:** "Passar de 100% não indica irregularidade. Alguns cargos dão direito a um valor adicional, que não está nesta conta. O gasto também pode passar do limite, e o excedente é descontado da remuneração do deputado." Aparece sempre visível no perfil e no comparador com percentual exibido acima de 100,0%.
- No ranking, um aviso curto aparece acima da lista só quando alguém da página passa de 100,0%: "Passar de 100% não indica irregularidade. Entenda como acontece", com link para a explicação.
- **Parte do período:** quem ficou no cargo menos dias que o período consolidado mostra "Ficou 900 de 1.308 dias no cargo", sem cor. Vale para ano, legislatura e intervalo, no ranking e no comparador.
- Abaixo da lista, a tela diz que a posição usa o valor exato, com mais casas do que as mostradas.
- São 50 deputados por página, com `pagina` na URL.
- **Nome:** ignora acentos, maiúsculas e pontuação. Todas as palavras digitadas precisam aparecer no nome, inteiras ou em parte, em qualquer ordem. Como o estado e o partido, não muda a posição. Se achar quem ficou menos de 90 dias, a tela mostra até cinco pessoas fora do ranking, com os dias.
- Quem não entra continua no perfil e na busca, com o motivo.
- **Total de todos os deputados:** uma linha, abaixo da lista, mostra a soma do período, com o filtro de despesa, pela regra da seção 5.2. O texto diz que é de todos. Ela some com filtro de estado, partido ou nome, para não parecer a soma de um grupo.

**Intervalo de meses**

- `de` e `ate`, no formato `2025-03`, os dois obrigatórios e inclusivos. Só meses consolidados de uma mesma legislatura. Pode atravessar anos.
- **Fim depois do último mês consolidado:** a conta para no último consolidado e a tela avisa. A URL guarda o `ate` pedido. Se nenhum mês for consolidado, a tela explica que ainda não há dados completos.
- **Igual a um ano ou a uma legislatura encerrada:** a URL normalizada usa `periodo`. Um ano ou uma legislatura ainda com meses parciais continua como intervalo, para o link não mudar de conteúdo.
- `de` maior que `ate`, só um dos dois, formato errado, mês fora do site ou meses de duas legislaturas: os dois são ignorados. Com intervalo válido, `periodo` é ignorado.
- **Medidas:** total usado, que é a padrão, e média por mês. **Sem percentual:** a sobra de um mês pode ser usada nos seguintes do mesmo ano, então o percentual de um pedaço do ano pode enganar. `ordem=percentual` vira total.
- **Quem entra:** pelo menos 90 dias de exercício, ou todos os dias do intervalo, se ele tiver menos de 90.
- Se alguém fora da comparação tiver usado mais que o primeiro colocado no maior total, a tela diz quem, quanto e por quantos dias.
- Estado e partido são os do fim do intervalo.
- Com um único mês, a tela avisa: "Um mês isolado pode concentrar despesas de vários meses."

### 5.6 Categorias

| Exibição | `numSubCota` |
|---|---|
| Divulgação do mandato | 5 |
| Passagens aéreas | 9, 998, 999 |
| Passagens em missão oficial | 996 |
| Aluguel de veículos | 120 |
| Escritório de apoio | 1 |
| Combustíveis | 3 |
| Outras despesas | 4, 8, 10, 11, 12, 13, 14, 40, 119, 121, 122, 123, 137, 145 |

O perfil separa a missão oficial. O total geral da página inicial a soma em "Passagens aéreas". Um código desconhecido vai para "Outras despesas" e gera alerta.

### 5.7 Lideranças partidárias

Suas despesas não são atribuídas a nenhum deputado e ficam fora do ranking e do total da página inicial.

### 5.8 Fornecedores

- São somados pelo documento, mesmo com nomes diferentes.
- **Documento fictício:** todo documento que começa com doze zeros. A Câmara os usa quando não há CNPJ, e um deles, terminado em 10, cobre 660 nomes. A soma usa documento e nome, e a tela mostra "Sem CNPJ informado". **Esses documentos nunca terão página de fornecedor.**
- **Página de fornecedor:** só CNPJ, com as despesas de quem teve mandato na legislatura. Os totais usam meses consolidados. Toda página responde com `X-Robots-Tag: noindex`, inclusive depois do lançamento, porque muitos CNPJs levam o nome de uma pessoa. O site não tem busca nem ranking de fornecedores, nem página com todos os pagamentos de um deles.
- **Busca pelo MCP:** por nome, só encontra empresas pagas por pelo menos 20 deputados diferentes em uma legislatura, em meses consolidados, e sem CPF no nome, mesmo mascarado. Exige 3 letras e ignora acentos e maiúsculas. As outras só são encontradas pelo CNPJ completo. Sem resultado, a resposta explica essa regra e não diz se a empresa existe.
- **CPF mascarado:** pessoas diferentes podem ter a mesma máscara, então a soma usa máscara e nome.

### 5.9 Pessoas sem mandato na legislatura

Algumas pessoas têm lançamentos sem ter exercido mandato na legislatura: são acertos de mandatos anteriores. Elas ficam fora da contagem de deputados, do ranking e das medianas.

### 5.10 Partido e notas nas telas

- **Sem partido:** a Câmara usa a sigla "S.PART.". As telas e o filtro do ranking mostram "Sem partido". O endereço, o servidor MCP e o cartão continuam com "S.PART.".
- **SIGEPA** é o Sistema de Gestão de Passagens Aéreas, em que o gabinete reserva e emite as passagens, com débito direto na cota. Fonte: [guia da Câmara sobre a cota parlamentar](https://www2.camara.leg.br/comunicacao/assessoria-de-imprensa/guia-para-jornalistas/cota-parlamentar). A página de despesas explica a sigla uma vez, quando ela aparece.
- **Despesa sem nota:** nos dados de 2023 a 2026, nenhuma despesa de telefonia, de auxílio-moradia nem de passagem emitida por SIGEPA ou RPA tem o arquivo. Com alguma delas sem nota na página, a lista termina com: "A Câmara não publica o arquivo da nota de telefonia, do auxílio-moradia nem da maioria das passagens aéreas. Isso vale para todos os deputados." Se só outros tipos estiverem sem nota: "Sem nota: a Câmara não publicou o arquivo dessa despesa."

## 6. Cota-base mensal (R$)

| UF | Fev/2023 a fev/2026 | Mar/2026 a jan/2027 |
|---|---:|---:|
| AC | 50.426,26 | 57.359,87 |
| AL | 46.737,90 | 53.164,36 |
| AM | 49.363,92 | 56.151,46 |
| AP | 49.168,58 | 55.929,26 |
| BA | 44.804,65 | 50.965,29 |
| CE | 48.245,57 | 54.879,34 |
| DF | 36.582,46 | 41.612,55 |
| ES | 43.217,71 | 49.160,15 |
| GO | 41.300,86 | 46.979,73 |
| MA | 47.945,49 | 54.537,99 |
| MG | 41.886,51 | 47.645,91 |
| MS | 46.336,64 | 52.707,93 |
| MT | 45.221,83 | 51.439,83 |
| PA | 48.021,25 | 54.624,17 |
| PB | 47.826,36 | 54.402,48 |
| PE | 47.470,60 | 53.997,81 |
| PI | 46.765,57 | 53.195,84 |
| PR | 44.665,66 | 50.807,19 |
| RJ | 41.553,77 | 47.267,41 |
| RN | 48.525,79 | 55.198,09 |
| RO | 49.466,29 | 56.267,90 |
| RR | 51.406,33 | 58.474,70 |
| RS | 46.669,70 | 53.086,78 |
| SC | 45.671,58 | 51.951,42 |
| SE | 45.933,06 | 52.248,86 |
| SP | 42.837,33 | 48.727,46 |
| TO | 45.297,41 | 51.525,80 |

O início em março de 2026 foi deduzido dos tetos de deputados de seis estados e ainda precisa de confirmação em ato oficial. A tabela atual termina em 31/1/2027, porque o Ato da Mesa 281/2026 corrige os valores em fevereiro. Os novos ainda não foram publicados. O passo a passo para incluí-los está em `nova-tabela-da-cota.md`. Cada linha guarda início e fim de vigência, para um reajuste nunca alterar meses anteriores.

## 7. Modelo de dados

Dinheiro sempre em centavos, `BIGINT`. Datas em UTC, exibidas no horário de Brasília.

| Tabela | Conteúdo principal |
|---|---|
| `ingestion_runs` | situação, início, fim, motivo, alertas e variação aceita de cada execução |
| `imports` | ano, SHA-256, tamanho, linhas, caminho do original, situação (`ready`, `rejected`, `pruned`), data da coleta |
| `ingestion_run_imports` | qual importação de cada ano a execução validou |
| `snapshots` | número, execução, data de publicação, cadastro, último mês consolidado, último mês com cota-base quando faltam os seguintes, SHA-256 da tabela da cota-base e número da regra de cálculo |
| `registry_imports` | SHA-256, contagens, caminho do original e situação de cada cadastro |
| `registry_parts` | partes do cadastro, temporárias, de uma execução |
| `snapshot_imports` | qual importação de cada ano compõe a versão |
| `current_snapshot` | uma linha, com a versão no ar |
| `expenses` | despesas de uma importação, particionadas por `import_id` |
| `deputies` | identificador da Câmara, nome, foto e, só de quem sumiu da lista, a data da última verificação com o nome nela |
| `missing_deputies` | quem sumiu da lista e foi aceito: última data na lista, motivo, data do aceite e da volta |
| `deputy_events` | eventos do histórico, da 57ª legislatura em diante |
| `deputy_terms` | estado, início e fim de cada período de exercício |
| `deputy_parties` | partido e período |
| `deputy_roles` | cargo que pode aumentar a cota, tipo e nome do lugar, e período |
| `base_quotas` | UF, valor, início e fim da vigência |
| `deputy_months` | por versão: dias de exercício, cota-base e total de cada mês |
| `category_months` | por versão: uso por mês e categoria |
| `suppliers` | por versão: CNPJ, nome mais recente e outros nomes |
| `supplier_totals` | por versão: valor por CNPJ, deputado, legislatura, ano e categoria |
| `question_usage` | por dia, consulta e resultado: quantidade de perguntas, tokens e tempo. Nada diz quem perguntou nem o quê |
| `question_budgets` | quanto de um dia ou de um mês já foi usado dos limites das perguntas |
| `changes` | valores que mudaram entre duas versões |

Decisões:

- **Importações são imutáveis.** Ano sem mudança reaproveita a importação anterior.
- **A posição por filtro é calculada na consulta**, sobre as somas de `deputy_months`. São no máximo algumas centenas de linhas por período.
- **Dados cadastrais também precisam de versão.** Uma mudança em `deputy_terms` altera a cota-base; portanto, gera nova versão mesmo que nenhum CSV mude.
- **Retenção:** as três últimas versões ficam no banco. Os arquivos originais ficam sempre no Object Storage, como prova da origem.
- `cpf` do deputado, `txtPassageiro` e `nuCarteiraParlamentar` não são gravados no banco.

O arquivo original contém esses campos. Por isso, o bucket é **privado** e não tem link público.

## 8. Ingestão diária

Roda às 09:00 UTC (5h em Manaus, 6h em Brasília).

1. **Coordenar:** o agendador inicia uma execução, com uma cadeia de jobs: um por ano, a lista de deputados, os históricos em partes, os cargos, o fechamento do cadastro e, no fim, o cálculo e a publicação. Uma execução com mais de 90 minutos é considerada parada.
2. **Baixar:** calcula o SHA-256. Se já houver uma importação pronta com o mesmo arquivo, ela é reaproveitada.
3. **Arquivar:** grava o original no bucket privado.
4. **Carregar:** lê em fluxo e grava com `INSERT` de várias linhas, em blocos, em uma tabela nova, anexada a `expenses` como partição no fim. O ano é recarregado inteiro, sem upsert. O Laravel Rust 0.5 não expõe `COPY`.
5. **Validar:** aplica a tabela abaixo.
6. **Calcular:** gera os totais da nova versão.
7. **Publicar:** troca `current_snapshot` em uma transação.
8. **Aquecer:** gera a página inicial, os rankings principais e os perfis mais prováveis.

`snapshots:rebuild` publica uma versão nova com as importações, o cadastro e a data de cálculo da versão no ar, sem baixar nada, quando a regra de cálculo mudou. Segue a regra de uma execução por vez e não muda a data de "verificados em", porque nada foi conferido na Câmara.

Se nada mudou, inclusive o último mês consolidado, nenhuma versão é criada, mas o site registra a data da verificação. Uma regra de cálculo nova conta como mudança.

**Limite importante:** a fila Flex encerra jobs em 90 segundos. Defina o timeout do job explicitamente, pois o padrão é 60. Se um ano não couber, divida em blocos de linhas. Todos os jobs podem ser repetidos sem duplicar dados. O worker só para de esperar o job: o comando em curso continua no PostgreSQL. Por isso, as transações de importação, cadastro e publicação usam `SET LOCAL statement_timeout` de 60 segundos, menor que os 85 do job.

### Validação

Os limites percentuais são iniciais e devem ser ajustados com a experiência.

| Verificação | Se falhar |
|---|---|
| Colunas esperadas, na ordem esperada | Rejeita |
| Todo valor numérico e todo mês válidos | Rejeita |
| Linhas do ano não caíram mais de 2% | Rejeita |
| Tipo de despesa com 10 linhas ou mais não sumiu, e com 100 ou mais não perdeu mais de 20%, sobre o mesmo ano no ar | Rejeita |
| Tipo de despesa com menos de 10 linhas não sumiu | Publica com alerta |
| Total de um ano encerrado não mudou mais de 1% | Rejeita |
| Pessoa com despesa e sem exercício na legislatura | Publica com alerta, fora do ranking e da contagem |
| Situação desconhecida, ou deputado sem nome (o da lista só vale para quem não tem evento), sem estado ou com dois estados na legislatura | Rejeita |
| Deputado da versão no ar que sumiu do cadastro | Rejeita, até uma pessoa conferir e aceitar com `registry:accept-missing` |
| Lista de deputados vazia | Falha. No mês em que uma legislatura começa, a lista dela pode estar vazia: publica com alerta |
| Menos de 495 ou mais de 516 em exercício em algum dia, sem contar o dia da saída | Rejeita em mês consolidado; nos outros, publica com alerta |
| Lista de cargos vazia | Publica com alerta na legislatura em curso; nas anteriores, falha |
| Título de liderança desconhecido, ou cargo de quem não está no cadastro | Publica com alerta, sem o cargo |
| Código de despesa desconhecido | Publica com alerta |
| Mês depois da última tabela da cota-base | Publica até o último mês com tabela, com alerta |
| Uso com valor de documento igual a zero | Rejeita |

Versão rejeitada nunca vai ao ar. O site continua com a anterior e a data dela.

**Deputado que sumiu da lista:** depois de conferir o caso com a Câmara, `registry:accept-missing <id> --reason="..."` mostra o nome, a última data na lista, os dias no cargo e as despesas. Só grava com `--confirm`, e só aceita quem causou a última rejeição. O que já se sabe da pessoa é copiado da versão no ar e nunca é apagado. Os dias no cargo contam até a última verificação com o nome na lista. As despesas dos meses seguintes entram nos totais, mas não no percentual, na média nem no ranking, e o perfil explica com a data. Vale até a pessoa voltar à lista. Se ela sumir de novo, é preciso conferir outra vez.

## 9. Cache

Três regras:

1. **A versão faz parte da chave.** Publicar uma versão troca as chaves, sem apagar nada.
2. **Nunca use `flush`.** Ele ignora o prefixo e pode apagar filas e travas.
3. **HTML é guardado pela aplicação, não pela borda.**

| O quê | Chave | Validade |
|---|---|---|
| Versão no ar | `snapshot:current` | 5 minutos, atualizada na publicação |
| Dados da página | `v{versao}:{pagina}:{parametros}` | 3 dias |
| HTML pronto | `html:{build}:v{versao}:c{execucao}:{url}` | 1 dia |
| Imagem do cartão | A URL, com `{marca}` | 1 ano, no navegador e na borda |

- Requisição com `X-Inertia` recebe JSON e nunca usa o cache de HTML.
- `{build}` evita HTML que aponta para arquivos de um deploy antigo. Inclui `APP_URL`, que aparece nos metadados, e `ASK_MODE`, que decide se há link para as perguntas.
- O perfil com `periodo` válido na URL tem entrada própria, mesmo no período padrão. O Inertia mostra na barra a URL gravada no HTML; com uma entrada só, o `periodo` do link compartilhado sumiria.
- `{execucao}` é a última que terminou como `published` ou `unchanged`. Assim, a data da última verificação nunca fica velha.
- São guardados a página inicial sem busca, a metodologia, o perfil e o ranking com no máximo um filtro. O ranking com nome ou com intervalo de meses nunca é guardado, nem em HTML nem em dados: são cerca de 900 intervalos. A página de despesas, a busca, o comparador, o fornecedor e as combinações de filtros são gerados a cada visita.
- A URL é normalizada: só parâmetros conhecidos, em ordem fixa. Parâmetro desconhecido é descartado, para ninguém encher o cache.
- Página sem HTML do SSR **não é guardada**. Isso acontece quando o SSR falha.
- Uma trava por chave impede que muitas visitas gerem a mesma página juntas.
- HTML responde com `Cache-Control: private, no-cache`.
- `/perguntar` nunca é guardada e responde com `no-store`. A interpretação de uma pergunta fica no cache por até 1 dia, com um HMAC como chave.
- As páginas públicas não abrem sessão nem gravam cookie.

## 10. Páginas

| Rota | Conteúdo |
|---|---|
| `/` | `busca`, botões de ranking e comparador, totais gerais. **Sem nomes de deputados antes de uma busca** |
| `/deputados/{id}-{nome}` | Perfil, com `?periodo=` |
| `/deputados/{id}-{nome}/despesas` | `periodo` ou `de` e `ate`, `mes`, `despesa`, `fornecedor`, `pagina` |
| `/ranking` | `periodo` ou `de` e `ate`, `ordem`, `sentido`, `uf`, `partido`, `despesa`, `nome`, `pagina` |
| `/comparar` | Dois ou três deputados, com `ids`, `periodo` e `busca`. Responde com `noindex` |
| `/fornecedores/{cnpj}` | Só CNPJ, nunca um documento fictício da seção 5.8, com `periodo` e `pagina` |
| `/metodologia` | Regras, cota-base e pedido de correção |
| `/conectar-ia` | Como perguntar no assistente de IA que a pessoa já usa: endereço do servidor MCP, exemplos e avisos. Não existe com `MCP_ENABLED=false` |
| `/deputados/{id}-{nome}/compartilhar` | Cartão e botões |
| `/cartoes/{marca}/{id}/{periodo}/{formato}.png` | Imagem do cartão, nos formatos `cartao` (1080 × 1350) e `previa` (1200 × 630) |
| `/cartoes/{marca}/site.png` | Imagem das outras páginas, 1200 × 630 |
| `/perguntar` | Perguntas em português, descritas abaixo. `GET` abre a página e `POST` responde. Só existe com `ASK_MODE` em `preview`, com `noindex`, ou `on` |
| `POST /mcp` | Servidor MCP, descrito abaixo |
| `/sitemap.xml` | Início, Ranking, Metodologia, "Conectar uma IA", o perfil de cada deputado e, com `ASK_MODE=on`, Perguntar. Sem fornecedores, comparações, despesas nem filtros |
| `/robots.txt` | Libera tudo e indica o mapa. O `noindex` só funciona em página que pode ser lida |
| `/.well-known/security.txt` | Contato para problemas de segurança. Só existe com `CONTACT_EMAIL` |
| `/up` | Verificação de saúde |

- Toda combinação de filtros tem URL própria, que pode ser compartilhada.
- **Período padrão do ranking:** o ano mais recente com todos os meses consolidados.
- **Período padrão do perfil:** o mais recente desses anos em que o deputado teve exercício. Se não houver, o ano mais recente em que teve exercício, mesmo parcial.
- **"Use no seu assistente de IA", no Início:** antes de "Por que confiar nos números", com o endereço do servidor MCP, montado com `APP_URL`, um botão de copiar e o link para `/conectar-ia`. Não aparece com `MCP_ENABLED=false`. As duas variáveis mudam a chave do HTML guardado.
- "Para onde foi a cota de todos os deputados", no Início, soma a legislatura mais nova que já tem ranking, com 90 dias consolidados. Até lá, mostra a anterior, com o período dela.
- Quando ninguém completou o mínimo de dias, o ranking, a resposta das perguntas e a do MCP dizem quantos dias o período tem. Uma lista vazia por causa de um filtro ou de uma busca continua com a mensagem dela.
- "Menor uso" na página inicial abre o ranking já nesse sentido.
- A busca ignora acentos e maiúsculas. Aceita nome, estado e partido. Uma palavra igual a uma sigla de estado ou partido procura só a sigla, ou um nome que tenha essa palavra inteira.
- Fornecedor é somado pelo CNPJ, mesmo com nomes diferentes. Os outros nomes aparecem na página.
- Despesa sem nota publicada mostra "Sem nota", sem link, com a explicação da seção 5.10.
- **Gráfico do perfil:** abre no último mês consolidado em que a pessoa estava no cargo ou, na legislatura, no último ano com um mês assim. Sem nenhum, no último em que estava no cargo e, sem esse, no último do período. O valor nunca decide.
- **Tipos de despesa** do perfil e do comparador levam às despesas daquele tipo e período, com o mesmo total. O perfil separa a missão oficial e o comparador a soma às passagens, portanto cada um leva ao seu filtro.
- **Despesas fora do cargo:** a tela diz "Não ocupou o cargo", sem "0 despesas" nem "R$ 0,00". Se houver acertos de períodos anteriores, mostra a lista e explica. Vale para os meses mostrados.
- **Cartão:** é sempre claro. Traz deputado, partido e estado do período, percentual, valores, período, situação, data da verificação, fonte e endereço do site. Não traz foto, porque ela e o número grande juntos lembram cartaz de acusação, nem posição no ranking, porque não há espaço para explicar os adicionais de cargo.
- Todo cartão traz um aviso contra a leitura errada. Acima de 100,0% exibido, traz a explicação da seção 5.5. Com menos de 90 dias no cargo, mostra os dias.
- **Não há cartão** sem mês consolidado, sem exercício no período ou com total negativo. Total zero tem cartão, com 0,0%.
- `{marca}` muda com a versão, a execução, o build, `APP_NAME` e `APP_URL`. Uma marca antiga redireciona para a atual; portanto, um link antigo nunca mostra número velho. As imagens não são guardadas no banco nem no bucket.
- O link compartilhado sempre leva `periodo`, e `og:url` também. O `canonical` é o endereço normalizado.
- **Nome do site:** vem só de `APP_NAME`, inclusive no topo, nos cartões, na metodologia, no MCP e nas instruções da IA. Trocar o nome gera de novo o HTML guardado e as imagens. "Por que Linceu?", no Início, e "O nome do site", na metodologia, são textos próprios deste nome. O MCP não tem esse assunto.
- As páginas têm título, descrição e imagem próprios para redes sociais.
- **Dados estruturados:** toda página, menos as de erro, traz um JSON-LD do schema.org do tipo `WebPage`, com o mesmo título, descrição e `canonical`. O Início traz também `Organization` e `WebSite`, e o perfil, `Person`, com nome, foto e a página da Câmara. Os valores da cota só aparecem dentro da descrição do perfil, que já traz período, fonte e data da verificação.
- **Despesas por intervalo:** com `de` e `ate`, a tela mostra o total do intervalo e ignora `mes`. `despesa=passagens-e-missao` soma os dois tipos de passagem, como o filtro "Passagens aéreas" do ranking. Os nomes do ranking por intervalo levam a esta tela, que comprova o número.
- **Páginas de erro:** o título da aba, o `h1` e o das redes sociais têm a mesma frase em português, sem descrição nem imagem. O erro que acontece antes do Inertia, como endereço ou método recusado e banco fora do ar, usa as telas de `resources/views/errors`, que não têm JavaScript além do tema. Os outros usam `Error.tsx`.

### Servidor MCP

`POST /mcp`, com o SDK oficial `rmcp`, na mesma porta e no mesmo processo do site.

- **Público e só de leitura.** São nove ferramentas, com nomes e descrições em português: `buscar_deputados`, `ranking`, `uso_do_deputado`, `comparar_deputados`, `despesas_do_deputado`, `total_geral`, `buscar_fornecedores`, `fornecedor` e `metodologia`.
- Elas usam os serviços das páginas, em `src/services/questions/`, sem repetir SQL nem regra. Cada resposta traz os dados, o período por extenso, os avisos obrigatórios, a data da verificação e o endereço da tela que comprova. O endereço sempre leva o período, e em um intervalo leva os meses realmente somados, para o número não mudar depois.
- `comparar_deputados` com intervalo ou tipo de despesa traz um endereço para cada deputado, porque o comparador não tem essa tela.
- Protocolo `2026-07-28` e os de 2025, sem sessão. `GET` e `DELETE` respondem 405.
- A rota fica fora do grupo `web`: sem cookie, Inertia nem cache de HTML, e com `Cache-Control: no-store`.
- `Host` e `Origin` são conferidos com `APP_URL`. `MCP_OTHER_HOSTS` lista outros endereços aceitos em `Host`: depois da troca de domínio, o antigo, para não quebrar conectores. O corpo tem até 64 KB. Depois de 10 segundos, a resposta pede para tentar de novo.
- **Limite por visitante:** 60 pedidos por minuto e 1.000 por dia, repostos aos poucos. Acima disso, 429 com `Retry-After`.
- **Redes compartilhadas:** os pedidos dos conectores do Claude saem dos servidores da Anthropic, então muitas pessoas dividem o mesmo endereço. As redes de `MCP_SHARED_NETWORKS` (padrão `160.79.104.0/21,153.61.216.0/21`, [fonte](https://platform.claude.com/docs/en/api/ip-addresses)) têm uma contagem só delas, somadas: 600 por minuto e 20.000 por dia. O endereço é o mesmo que o limite por visitante usa, então um cabeçalho inventado não coloca ninguém nelas. Um valor inválido impede o início.
- `MCP_ENABLED=false` faz a rota responder 404, assim como `/conectar-ia`, e tira os links para ela.

### Perguntas

`/perguntar`, detalhada em `phases/phase-6-chat.md`. **A IA só interpreta a pergunta:** ela escolhe uma consulta e os filtros. Quem consulta o banco e escreve a resposta é o nosso código, em `src/services/ask/`, com os mesmos serviços das páginas e do MCP.

- **`ASK_MODE`:** `off` (padrão, 404), `preview` (funciona sem nenhum link) e `on` (com "Perguntar" no menu e "Ou faça uma pergunta" no Início).
- **O que a IA devolve não é confiável.** Nome ou fornecedor que não está na pergunta nem na consulta anterior é descartado, e todo filtro passa pela validação.
- **Busca de nomes:** primeiro, pessoas que têm todas as palavras inteiras. Só sem nenhuma, palavras que começam com o que foi escrito. Nunca no meio de uma palavra.
- **Período padrão:** o de cada tela. Quando ele muda conforme a pessoa ou a empresa, a resposta diz qual foi usado. Uma comparação tem um período só.
- **Percentual em meses:** a resposta usa o total em reais. Só explica o motivo quando a pergunta escrita fala em percentual, porcentagem, "por cento" ou "%", ou quando a resposta anterior tinha percentual, também pelos botões. Em meses, não avisa que faltou dizer a medida.
- **Tempo:** até 3 segundos de espera por uma vaga, 10 da API e 5 da consulta. O pedido inteiro para em 19 segundos, antes dos 20 da hospedagem.
- **Erros:** "Não entendi" vale só para problema na pergunta. Falha nossa ou da API, demora e limite do site mostram que as perguntas estão indisponíveis, e o que foi escrito volta para o campo.
- **Limites:** por visitante, 5 perguntas com IA por minuto e 30 por dia, e 60 pedidos por minuto no total. Do site inteiro, `ASK_DAILY_LIMIT` por dia e `ASK_MONTHLY_BUDGET_CENTS` por mês, em `question_budgets`. Cada processo faz até 4 chamadas ao mesmo tempo. Exemplos, continuações e escolha de nome não usam a IA.
- **A conversa fica só na memória da página**, com até 15 perguntas. Sem JavaScript, o formulário abre a página com uma resposta.
- `questions:usage` mostra o uso e o custo do mês. `questions:evaluate` mede os acertos com a API de verdade, gasta dinheiro e só roda à mão.

### Tema

O botão fica em todas as páginas e a escolha vai para o `localStorage`. Na primeira visita, o site segue o aparelho. Um script curto no `<head>` aplica o tema antes da primeira pintura:

```html
<script>
  // Runs before first paint, so cached HTML can serve both themes.
  try {
    const saved = localStorage.getItem("cota-tema");
    const dark = saved
      ? saved === "dark"
      : matchMedia("(prefers-color-scheme: dark)").matches;
    document.documentElement.dataset.theme = dark ? "dark" : "light";
  } catch {
    document.documentElement.dataset.theme = "light";
  }
</script>
```

### Acessibilidade

- Contraste mínimo de 4,5:1 nos textos, nos dois temas. No gráfico, a barra não escolhida tem pelo menos 3:1 com o fundo e com a escolhida: `#a08a9f` no tema claro e `#745e73` no escuro.
- Com a letra padrão do navegador em 200%, títulos e números crescem e nada passa da largura da tela. Tamanhos de letra e o ponto de mudança do layout usam `rem`.
- Enquanto um filtro ou uma busca espera a resposta, a escolha e o texto digitado ficam na tela. Depois de 300 ms aparece "Buscando...", anunciado para leitores de tela. Se falhar, a escolha volta e a tela pede para conferir a conexão.
- Navegação completa por teclado, com foco visível.
- O primeiro item do teclado é o link "Pular para o conteúdo", visível só com o foco.
- Ao trocar de página, inclusive pelo botão de voltar, o foco vai para o `h1`. Filtro, período, busca e paginação não mudam o caminho do endereço, então não levam o foco ao `h1`. Links com âncora também não. O comparador e a paginação continuam levando o foco para o título da própria lista.
- "Ver nota" diz também que ela está na Câmara, o fornecedor, a data e o valor, só para leitores de tela.
- Gráficos também têm os valores em texto.
- Todo link para fora do site abre em nova guia, com `rel="noopener noreferrer"`, um ícone discreto e o texto "(abre em nova guia)" para leitores de tela. Só o componente `ExternalLink` cria esses links, e um teste falha se aparecer outro. Links internos, âncoras, `mailto` e o download da imagem abrem na mesma guia.

## 11. Privacidade e segurança

- CPF nunca aparece inteiro, inclusive quando faz parte do nome de uma empresa individual ou do número do documento. A máscara é aplicada **antes de gravar no banco**.
- Pessoa física aparece na despesa sem link para página própria.
- Nome de passageiro nunca é gravado nem exibido.
- Notas fiscais são só links para a Câmara. O site não guarda cópia.
- Antes do lançamento, o site fica sem senha no endereço `*.laravel.cloud`, que não será divulgado. O Laravel Cloud já envia `noindex` nesse endereço.
- **Endereço oficial:** com `REDIRECT_TO_APP_URL=true`, uma página aberta em outro endereço vai para o mesmo caminho em `APP_URL`, com 301. Só vale para GET e HEAD. O destino nunca vem do pedido. `/mcp` nunca redireciona e responde nos dois endereços, com o antigo em `MCP_OTHER_HOSTS`, e `/up` responde antes de tudo. Ligue só depois que o domínio funcionar.
- Um domínio próprio não recebe esse `noindex`. Só o conecte na fase 7.
- A aplicação não grava cookies. A hospedagem pode gravar `__cf_bm` e `_cfuvid`, técnicos, de segurança.
- O responsável e o e-mail de contato vêm de `SITE_OWNER` e `CONTACT_EMAIL`, que podem ficar vazios até o lançamento. O nome aparece no rodapé, e o contato, na metodologia.
- **Correções:** só um link `mailto:`, com o assunto preenchido, e resposta em até 5 dias úteis. Não há formulário, e o site não pede CPF nem documento pessoal. O roteiro para tratar um pedido está em `pedido-de-correcao.md`.
- Segredos ficam nas variáveis do Laravel Cloud, nunca no Git.
- **Perguntas:** o texto vai para a API da Anthropic e não é gravado no banco, no cache nem nos logs. Guardamos só contagens por dia e, por até 1 dia, a interpretação, sem ligação com quem perguntou. Texto que parece ter CPF, telefone ou e-mail não é enviado. Os logs trazem só o tipo do problema. O visitante é o mesmo tipo de código diário do MCP.
- O `POST /perguntar` só aceita pedidos da mesma origem, por `Origin` e `Sec-Fetch-Site`, sem cookie. O navegador nunca fala com a Anthropic.
- **MCP:** nenhum log guarda os parâmetros enviados. O visitante é um código que muda todo dia, feito com HMAC do IP e de `APP_KEY`, e o IP não é gravado. O IPv6 conta pelo bloco /64. O IP vem do último endereço de `X-Forwarded-For` que não é do proxy, e isso ainda precisa ser confirmado na nuvem.

### Cabeçalhos das páginas

Toda página HTML, inclusive a de erro e a que vem do cache, leva:

- `Content-Security-Policy`, com `default-src`, `script-src`, `style-src`, `connect-src` e `form-action` só do próprio site; `object-src`, `base-uri` e `frame-ancestors` em `'none'`; e `img-src` com o próprio site, `data:` e só a pasta das fotos da Câmara.
- `Permissions-Policy` sem câmera, microfone e localização. O menu de envio (`web-share`) continua permitido.
- `Cross-Origin-Opener-Policy: same-origin` e `X-Frame-Options: DENY`.

Regras:

- O único script embutido é o que escolhe o tema antes de a página aparecer. Ele é liberado pelo hash, e não por nonce, porque o HTML fica em cache e o nonce seria o mesmo para todos. Se o script mudar, um teste falha e mostra o hash novo. `script-src` nunca recebe `'unsafe-inline'`.
- A única exceção é `style-src-attr 'unsafe-inline'`, porque a largura e a altura das barras dos gráficos vêm no atributo `style`. Ela não libera a tag `<style>`: o estilo da barra de carregamento do Inertia fica em `app.css`.
- O JSON-LD dos dados estruturados não precisa de hash: o navegador não o executa.
- Em desenvolvimento, com o servidor do Vite ligado, a `Content-Security-Policy` não é enviada, porque o Vite embute scripts e estilos que mudam sempre. Os outros cabeçalhos continuam.
- Na nuvem, a Cloudflare insere em cada página um script de detecção de robôs (`/cdn-cgi/challenge-platform/`). A `Content-Security-Policy` o bloqueia de propósito, e o aviso no console é esperado. Não acrescente exceção para ele.
- `/up`, que só a hospedagem consulta, é respondida pelo framework antes desses cabeçalhos. Ela não tem dados nem script.

### Entradas maliciosas

- Parâmetro inválido é ignorado e a página usa o valor padrão. Rota inválida responde 404. Nenhum dos dois entra no cache.
- Endereço que nenhuma página tem responde 400 antes de chegar às rotas: caminho com mais de 255 bytes, caminho começando com duas barras ou letra acentuada sem codificação. Sem isso, o primeiro e o último davam erro 500, e `//pasta` redirecionava para outro site.
- `X-Forwarded-Host` falso nunca aparece na página, no redirecionamento nem no cache.
- `tests/hostile_input.rs` envia injeção de SQL, HTML e scripts, `</script>`, byte nulo, textos de 6.000 caracteres, números enormes e negativos, `../` e `//` a todos os parâmetros e rotas. Nenhum caso pode dar erro 500, mostrar detalhe interno, sair do site ou entrar no cache. Parâmetro ou rota nova entra nas listas desse arquivo.

### Vulnerabilidades conhecidas

- `cargo audit` e `npm audit` rodam em um job próprio, a cada push e toda segunda-feira. Qualquer vulnerabilidade conhecida faz o job falhar.
- O Dependabot propõe, uma vez por semana, atualizações das actions, do Cargo e do npm. No Cargo e no npm, as menores e de correção vêm juntas, e cada versão principal vem em um pull request próprio. A versão principal do TypeScript e o `nodemon` 3.1.12 a 3.1.14, que traz um `minimatch` com vulnerabilidades conhecidas, são ignorados por enquanto. Versões novas esperam 5 dias. As correções de segurança não esperam, mas só chegam se estiverem ativadas nas configurações do repositório.

## 12. Infraestrutura

| Recurso | Agora | No lançamento |
|---|---|---|
| Plano | Starter | Growth |
| Aplicação | 1 Flex 1 GB, scale to zero | 2 ou mais réplicas, sempre ligadas |
| Banco | 0,25 CU, com hibernação | Mais CU, sem hibernar |
| Cache | Postgres | Valkey |
| Fila | Gerenciada Flex | Igual |
| Bucket | Privado | Igual |

- Recursos do `Cargo.toml`: `database-postgres`, `redis` e `sqs`.
- Build: `npm ci`, `npm run build:ssr`, `cargo build --release`.
- O CI e a produção devem usar a mesma versão principal do Node, hoje a 26. Quando a do Laravel Cloud mudar, mude `ci.yml`, `audit.yml` e o `@types/node` junto.
- Deploy: `cota-aberta migrate --force`.
- **Publicação automática:** um push na `main` publica o site se os jobs `rust` e `frontend` do CI passarem. O job `deploy` chama o deploy hook do Laravel Cloud com o commit testado. Pull request, outra branch e fork nunca publicam.
  - O endereço do hook é o segredo `LARAVEL_CLOUD_DEPLOY_HOOK`, do ambiente `production` do GitHub. Ele nunca aparece no repositório nem no log.
  - Só o commit mais novo da `main` é publicado. Se outro entrou durante o CI, ou se um CI antigo rodar de novo, o job termina sem publicar.
  - A publicação automática do próprio Laravel Cloud (*push to deploy*) fica desligada, para nada ser publicado sem o CI.
  - O job `audit` não trava a publicação: uma vulnerabilidade nova em uma biblioteca avisa, sem segurar uma correção urgente.
- **`cota-aberta` é um nome interno**, do pacote do Cargo e do executável. Não acompanha o nome do site. O início, a migração e a fila do Laravel Cloud chamam `/var/www/bin/cota-aberta`: trocar o nome só no código impede a publicação.
- SSR e agendador ativados na aplicação.
- Limite de gasto definido no painel antes do primeiro deploy.
- Criar recurso cobrado pelo MCP exige mostrar antes o item e o custo, e receber confirmação.

## 13. Testes

**Teste principal.** `official_monthly_totals.csv` tem 249 meses consolidados de 18 deputados, comparados com as páginas da Câmara:

- 246 com `status = match` devem bater ao centavo com `official_total`.
- 3 com `status = known_difference` devem bater com `calculated_total`. As diferenças são de R$ 672,18, R$ 280,11 e R$ 32,87, com causa provável em lançamentos posteriores, não confirmada.

**Totais de referência.** Valem somente para os quatro arquivos coletados em 23/12/2026, com deputados, de fev/2023 a ago/2026:

| Ano | Total usado (R$) |
|---|---:|
| 2023 | 231.599.058,97 |
| 2024 | 253.022.452,84 |
| 2025 | 264.054.694,32 |
| 2026 | 171.674.090,13 |
| **Soma** | **920.350.296,26** |

São 657 pessoas e 837.158 lançamentos. Dez delas não exerceram mandato na 57ª legislatura e somam −R$ 20.047,43. Os **647 deputados** da 57ª até ago/2026 somam **R$ 920.370.343,69**.

SHA-256 dos arquivos:

```text
7868cf4092a6e4b630344770f8656eef9f4f8e0395e6ac13febe7f382e628000  Ano-2023.csv
28e57c04f594be41895df926b9669bf2428cce3b8fbb96989f1cce5bdf35d6e9  Ano-2024.csv
d2cd863d88d83c5f4893325e82fc607bc49cbc0b2630b119b13fb12aee4a7d74  Ano-2025.csv
a13bccaf6a25a152cfdad0315166cca20db9404c63a38c05ff7cadbdfcc47035  Ano-2026.csv
```

**Também precisam de teste**

- Percentual do exemplo: R$ 373.600,00 ÷ (12 × R$ 41.300,86) = 75,4%.
- Troca de tabela entre fevereiro e março de 2026.
- Exercício parcial, empate, mês negativo, 0% e acima de 100%.
- Elegibilidade com 89 e 90 dias, e em intervalos de 28, 30, 89, 90 e 153 dias.
- `reference_ranges.csv`: 4.115 posições e valores em oito rankings por intervalo. O `quota:verify` compara todos, e uma diferença aparece como `[SOURCE CHANGED]`.
- Máscara de CPF no campo e no nome da empresa.
- Quebra de linha dentro do CSV e linhas idênticas.
- Falha no meio da ingestão mantém a versão anterior.
- Navegação do Inertia nunca recebe HTML do cache.

## 14. Fases

Cada fase tem uma mini especificação aprovada antes do código e termina com deploy.

### Fase 0: base e riscos

Projeto criado, banco local, primeiro deploy, uma página de ranking com dados fictícios e SSR.

Pronto quando:

- [ ] Um job no Laravel Cloud baixa um arquivo anual da Câmara, e o tempo e a memória foram medidos.
- [ ] A segunda visita recebe o HTML do cache sem chamar o SSR.
- [ ] A navegação do Inertia funciona com esse cache ligado e sem sessão.
- [ ] Desligar o SSR não deixa página vazia no cache.
- [ ] O endereço `*.laravel.cloud` responde com `X-Robots-Tag: noindex`.

Se o Inertia não aceitar páginas sem sessão, ou se o middleware não puder guardar a resposta, pare e reveja a seção 9.

### Fase 1: ingestão

Pronto quando os quatro anos carregam na nuvem, o teste principal passa, rodar de novo sem mudança não cria versão e um arquivo corrompido é rejeitado sem afetar o site.

### Fase 2: cálculo

Pronto quando os totais de referência passam, e a cota-base usa os dias de exercício da API.

### Fase 3: perfil e ranking

Pronto quando as duas telas usam dados reais nos dois temas, no celular e no computador, e os filtros geram URLs que podem ser compartilhadas.

### Fase 4: início, busca, comparador, fornecedor e metodologia

Pronto quando todos os links entre páginas funcionam e nenhuma página expõe CPF ou passageiro.

### Fase 5: compartilhamento

Pronto quando a imagem do cartão é gerada, a prévia aparece no WhatsApp e os botões de enviar, salvar e copiar funcionam.

### Fase 6: intervalo de meses e servidor MCP

Pronto quando os números de `reference_ranges.csv` conferem, e a mesma pergunta tem a mesma resposta no ranking e no MCP, a partir da nuvem.

A **parte B, as perguntas em português dentro do site,** está em `phases/phase-6-chat.md`, que substitui a parte B de `phases/phase-6.md`. Fica desligada até `questions:evaluate` atingir as metas com a API de verdade.

A etapa visual, com as melhorias do diagnóstico de 27/12/2026, está em `phases/phase-6-visual.md`.

### Fase 7: lançamento

- [ ] Todas as pendências da seção 15 resolvidas.
- [ ] Teste de carga feito em ambiente temporário. A medição no Mac está em `medicao-de-carga.md`.
- [ ] Growth, Valkey, réplicas e domínio configurados.
- [ ] Restauração do banco testada.
- [ ] Domínio próprio conectado só depois dos itens anteriores.

## 15. Pendências

| Pendência | Bloqueia |
|---|---|
| Endereços de download e campos da API | Fase 1 |
| Períodos de exercício, licenças e suplentes na API | Fase 2 |
| Cargos anteriores a março de 2026: confirmar a lista no Ato da Mesa vigente na época | Lançamento |
| Confirmar a vigência de março de 2026 | Lançamento |
| Tabela de 2027 e novas despesas do Ato da Mesa 281/2026. ~~Sem a tabela, o site usaria os valores de 2026~~ | Dados de fev/2027 em diante |
| Ligar o domínio e preencher `SITE_OWNER` e `CONTACT_EMAIL` na nuvem | Lançamento |
| Virada para a 58ª: casos que ainda bloqueiam a publicação, listados em `phases/phase-2.md` | 1º/2/2027 |
| Limite de 90 minutos por execução: cabem 23 jobs no pior caso. São 13 hoje, e 16 em 2027 com até 1.050 deputados. Rever se a cadeia passar de 20 | A cada ano novo |
| ~~Deputado que sumir da lista bloqueia a publicação: criar um comando para aceitar o caso após conferência manual~~: `registry:accept-missing` | Resolvida |
| Domínio definitivo antes de divulgar os cartões: cada imagem mostra o endereço do site | Lançamento |
| ~~Avisar o responsável quando uma importação for rejeitada~~: sem e-mail, por decisão de 28/12/2026. O motivo e os alertas ficam no log e em `expenses:status` | Resolvida |
| CSVs da Câmara sem os tipos 998 e 996 em 24/12/2026: importar de novo quando voltarem, sem aceitar a variação | Dados novos |
| ~~Prazo de 5 dias úteis para correções~~: está na metodologia, com o roteiro em `pedido-de-correcao.md` | Resolvida |
| Confirmar na nuvem o endereço IP que o limite do MCP usa, e se a proteção contra robôs aceita clientes do MCP | Divulgar o MCP |
| Medir as perguntas com a API de verdade, inclusive o tempo da primeira chamada do dia, hoje com limite de 10 segundos | Ligar as perguntas |
| ~~Revisão de advogado: envio das perguntas a uma empresa dos Estados Unidos~~: concluída sem pendências, conforme o responsável pelo projeto informou em 28/12/2026 | Resolvida |
| ~~Revisão de advogado: LGPD, direito de resposta e linguagem~~: concluída sem pendências, conforme o responsável pelo projeto informou em 28/12/2026 | Resolvida |
| ~~Revisão de advogado: a busca de fornecedores do MCP pelo nome encontra CNPJs que levam o nome de uma pessoa, sem CPF, quando pelo menos 20 deputados pagaram. A regra foi mantida em 26/12/2026~~: concluída sem pendências, conforme o responsável pelo projeto informou em 28/12/2026 | Resolvida |
| Conferir automaticamente todos os deputados com a página oficial | Lançamento |
