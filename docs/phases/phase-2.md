# Fase 2: cadastro, exercício e cota-base

Complementa `docs/spec.md`. Objetivo: saber em que dias cada deputado ocupou o cargo e, com isso, calcular a cota-base, o percentual e a média mensal.

No fim, os cálculos devem bater com tetos publicados pela Câmara e com um cálculo de referência feito por fora, em outra linguagem.

## Fora desta fase

Telas, busca, cartões e o aviso de cargo com adicional.

## O que o estudo da API mostrou

Consulta feita em 23/12/2026, a partir do Laravel Cloud.

- `/deputados?idLegislatura=57` devolve 884 linhas para **649 deputados**. Há uma linha por partido, então é preciso remover repetições pelo `id`.
- `/deputados/{id}/historico` devolve **eventos**, não períodos. As 649 consultas levaram 75 segundos, com 4 ao mesmo tempo e nenhum erro.
- Sem contar o dia da saída, a soma diária de deputados em exercício fica entre 504 e 514 em todos os 1.422 dias, e dá 513 em cerca de 1.020 deles. Contando esse dia, ela chega a 522, porque a cadeira que troca de mãos aparece duas vezes.
- De 28 tetos oficiais comparados, 13 batem ao centavo. Em 14 o oficial é maior; em 13 deles, por valores compatíveis com adicional de cargo, e em um por R$ 29,10, sem explicação. Um difere por um dia de troca de cadeira.
- **10 pessoas têm lançamentos desde fev/2023 sem ter exercido mandato na 57ª legislatura.** São acertos de mandatos anteriores, que somam −R$ 20.047,43.

## Decisões que mudam a especificação

Atualize `docs/spec.md` no primeiro commit:

1. O dia da saída conta como dia de exercício (Ato da Mesa 43/2009, art. 11 e 12).
2. O número de deputados da 57ª até ago/2026 é **647**, com R$ 920.370.343,69. O número anterior, 657, incluía as 10 pessoas acima.
3. O último mês consolidado passa a fazer parte da versão.
4. O prazo para considerar uma execução parada sobe de 30 para 60 minutos.
5. O total em reais de um ano soma todos os deputados com exercício **na legislatura**, mesmo sem exercício naquele ano. Assim, a soma dos anos é o total da legislatura. Contagem, ranking e medianas usam só quem teve exercício no período.
6. Despesa de quem não exerceu mandato na legislatura não rejeita a carga. A pessoa fica fora da contagem de deputados, do ranking e das medianas.

## Tarefas

Um commit por tarefa, sem parar entre elas. Nenhuma biblioteca nova está autorizada. Valem as regras de parada das fases anteriores.

### 2.1 Regras puras em `cota-core`

**Períodos de exercício**, a partir dos eventos da legislatura. Só os eventos da 57ª em diante são guardados e validados; os históricos trazem também legislaturas antigas, com situações que estas regras não descrevem.

1. Ignorar eventos sem `situacao`.
2. Ordenar por `dataHora`. No mesmo horário, `Exercício` fica por último.
3. `Exercício` abre um período, se não houver um aberto.
4. `Licença`, `SUPLENCIA`, `VACANCIA`, `SUSPENSO` e `FIM_MANDATO` fecham o período aberto.
5. `CONVOCADO` não abre nem fecha.
6. Uma situação desconhecida rejeita o cadastro.
7. Nenhum período passa dos limites da legislatura.

**Dias de exercício**

- Conta todo dia em que houve exercício, incluindo o da entrada e o da saída.
- Exceção: na suspensão, o dia em que ela começa não conta. A regra foi deduzida de um caso oficial, que só fecha assim.
- Dois períodos no mesmo dia contam um dia só.
- Período aberto conta até o fim do mês.

**Licença para tratamento de saúde.** O Ato mantém a cota se nenhum suplente for convocado, e a API não informa isso. Se essa licença começar com o deputado em exercício, o período continua aberto e a versão recebe um alerta para conferência. Ela é reconhecida pelo texto `Licença para Tratamento de Saúde` em `descricaoStatus`. Hoje há 10 na 57ª, nenhuma iniciada em exercício. O `Afastamento Conjunto Consecutivo` fecha o período, porque nele o suplente é convocado.

**Cota-base do mês**, em centavos:

```rust
/// Rounds half up, using integers only.
pub fn prorated_cents(monthly_cents: i64, exercise_days: i64, days_in_month: i64) -> i64 {
    (2 * monthly_cents * exercise_days + days_in_month) / (2 * days_in_month)
}
```

- Usa o estado do deputado na legislatura e a tabela vigente no mês.
- Arredonda cada mês e depois soma.
- Sem tabela para o mês, o cálculo falha. Nunca usar a tabela anterior.

**Média mensal:** total dividido pela soma de `dias de exercício ÷ dias do mês`.

**Ranking**

- Entra quem tem pelo menos 90 dias de exercício no período, só com meses consolidados.
- Percentuais são comparados por multiplicação cruzada em `i128`, sem ponto flutuante.
- Empate exato recebe a mesma posição, e a seguinte é pulada: 1, 2, 2, 4.
- "Menor uso" é a ordem inversa, com posições próprias.
- Despesa fora do período de exercício entra no total. O mês soma zero de cota-base.

### 2.2 Tabelas

```text
registry_imports   id, sha256, deputy_count, event_count, archive_path,
                   status (ready, rejected, pruned), reason, collected_at
registry_parts     run_id, part, content           (temporary, per run)
deputies           registry_import_id, deputy_id, name, photo_url
deputy_events      registry_import_id, deputy_id, position, occurred_at, situation,
                   condition, description, party, state, legislature
deputy_terms       registry_import_id, deputy_id, legislature, state,
                   first_day, last_day (null when open)
deputy_parties     registry_import_id, deputy_id, party, first_day, last_day
base_quotas        state, monthly_cents, valid_from, valid_until
deputy_months      snapshot_id, deputy_id, year, month, exercise_days,
                   base_quota_cents, used_cents
category_months    snapshot_id, deputy_id, year, month, category, used_cents
```

- `snapshots` ganha `registry_import_id` e `settled_until`, o primeiro dia do último mês consolidado.
- `snapshots` também guarda o SHA-256 da tabela da cota-base usada no cálculo.
- `ingestion_runs` ganha `registry_import_id`, o cadastro que a execução validou.
- `deputies.name` é o nome eleitoral do evento mais recente. Os eventos trazem o nome em maiúsculas; quando a lista tem o mesmo nome, vale a grafia dela.
- Um deputado listado sem nenhum evento usa o nome da lista. Ele tem zero dia de exercício e fica fora da contagem e do ranking. Sem nome nos dois lugares, o cadastro é rejeitado.
- `category_months.category` usa as sete categorias de exibição, com a missão oficial separada.
- As pessoas sem mandato na legislatura têm linha em `deputy_months`, com zero dia e zero cota-base, e não aparecem em `deputies`.
- `base_quotas` recebe por migração as 27 linhas de cada tabela da seção 6 da especificação.
- `deputy_months` tem linha se houver dia de exercício ou despesa no mês.
- As linhas vão de fev/2023 ao mês da execução. A segunda tabela da cota-base fica sem data final.
- Totais por ano e legislatura são somas de `deputy_months`. Não criar tabela para eles agora.

### 2.3 Coletar o cadastro

- Listar os deputados da legislatura do mês corrente e das anteriores a partir da 57ª.
- Consultar os históricos em jobs de até 150 deputados, com 4 consultas ao mesmo tempo.
- Repetir falhas de conexão, 429 e 5xx, respeitando `Retry-After`. Um deputado sem resposta derruba a coleta; nunca seguir com dados incompletos. Falha de conexão ou resposta com erro não conta como lista vazia.
- Identificar o projeto no `User-Agent`, com o endereço do repositório.
- O job da lista guarda o que leu e põe as partes na cadeia, logo antes do fechamento. Uma nova tentativa usa a lista guardada, sem repetir partes.
- Juntar as partes, ordenar tudo de forma fixa e calcular o SHA-256. Conteúdo igual reaproveita a importação.
- Guardar o conteúdo reunido, compactado, em `chamber/registry/{sha256}.json.gz`. Ele só tem os campos necessários, porque a resposta da API traz e-mail. O SHA-256 é o do conteúdo sem compactar.

**Nunca chamar `/deputados/{id}`**, porque a resposta traz CPF, sexo e data de nascimento. Não guardar e-mail.

Se a compactação exigir uma biblioteca nova, pare e pergunte.

### 2.4 Validar o cadastro

| Verificação | Se falhar |
|---|---|
| Situação desconhecida | Rejeita |
| Deputado sem nome ou sem estado, ou com mais de um estado na mesma legislatura | Rejeita |
| Lista de uma legislatura nova vazia | Publica com alerta, só no mês em que ela começa. Nos outros casos, a coleta falha |
| Deputado da versão no ar que sumiu. Pulada se essa versão não tiver cadastro | Rejeita |
| Em algum dia desde 1º/2/2023, menos de 495 ou mais de 516 em exercício, sem contar o dia da saída | Rejeita se o dia for de mês consolidado. Nos outros meses, publica com alerta, com as datas e a menor e a maior soma |
| Dias de exercício já consolidados mudaram | Publica com alerta e lista os deputados |
| Pessoa com despesa e sem exercício na legislatura | Publica; fica fora do ranking e da contagem de deputados |
| Licença de saúde iniciada em exercício | Publica com alerta |

O dia da saída fica fora **só** dessa contagem diária; na cota-base ele conta. O último dia da legislatura é contado, porque ninguém assume a cadeira nele.

Os alertas citam o identificador do deputado. Isso é dado público e pode ir para o log.

### 2.5 Calcular e publicar

- A cadeia passa a ser: anos → listar deputados → partes do cadastro → fechar o cadastro → calcular e publicar.
- O cálculo ocorre na mesma transação que cria a versão. O ponteiro muda no fim.
- Cria versão nova se mudar uma importação de despesas, o cadastro, a tabela da cota-base **ou o último mês consolidado**. Este último muda com o passar dos dias, mesmo sem dado novo.
- A limpeza das três últimas versões inclui as tabelas novas.
- Confirmar com teste que o pior caso da cadeia cabe em 60 minutos. São 12 jobs hoje, ou 46 minutos.

### 2.6 Conferir

O comando `quota:verify` usa dois arquivos de `tests/fixtures/`, embutidos no executável.

**`official_quota_limits.csv`**, 28 tetos publicados pela Câmara:

| `status` | Quantidade | Condição |
|---|---:|---|
| `match` | 13 | Cota-base igual ao teto, ao centavo |
| `official_above` | 14 | Cota-base igual a `base_quota_cents` e menor que o teto |
| `handover_day` | 1 | Cota-base igual a `base_quota_cents` |

`last_month` é o último mês incluído na soma. Nas quatro linhas de 2026 com `last_month = 12` (73604, 74428, 160527 e 209787), uma diferença gera só um aviso, porque o ano ainda não acabou.

**`reference_quota.csv`**, 2.944 linhas calculadas em Python com os dados de 23/12/2026, de fev/2023 a ago/2026. Traz dias de exercício, cota-base e total por deputado e por período; `57` é a legislatura inteira.

A comparação com o cálculo de referência vai sempre até ago/2026, mesmo que o último mês consolidado seja outro. Uma divergência nos outros 24 tetos oficiais encerra com código 1. Uma divergência no cálculo de referência é listada por deputado, porque a Câmara pode corrigir um histórico.

Também deve mostrar:

| Período | Com exercício | No ranking | Total usado (R$) |
|---|---:|---:|---:|
| 2023, desde fevereiro | 566 | 530 | 231.619.067,84 |
| 2024 | 580 | 558 | 253.022.491,40 |
| 2025 | 578 | 528 | 264.054.694,32 |
| 2026, até agosto | 568 | 542 | 171.674.090,13 |
| 57ª, até ago/2026 | 647 | 631 | 920.370.343,69 |

O total é o dos deputados com exercício na legislatura até ago/2026.

`expenses:verify` continua funcionando como antes. Os 657 daquele comando são pessoas com lançamentos, não deputados em exercício.

## Testes automáticos

Use deputados e históricos **inventados**.

- [x] Um período único, vários períodos, período aberto e fim da legislatura.
- [x] Entrada e `CONVOCADO` no mesmo horário.
- [x] Saída e volta no mesmo dia contam um dia só.
- [x] Dia da saída conta; dia do início da suspensão, não.
- [x] Licença de saúde em exercício mantém o período e gera alerta.
- [x] Evento sem situação e troca de partido não mudam o exercício.
- [x] Meses de 28, 29, 30 e 31 dias, e a troca de tabela entre fevereiro e março de 2026.
- [x] Mês sem tabela falha.
- [x] Elegibilidade com 89 e 90 dias, empate, 0%, acima de 100% e total negativo.
- [x] Repetição na lista não duplica deputado.
- [x] Uma consulta sem resposta impede a publicação.
- [x] Cada regra de validação tem um caso que falha.
- [x] Uma nova tentativa do job da lista não duplica as partes, e elas rodam antes do fechamento.
- [x] Pessoa sem mandato fica fora da contagem de deputados, do ranking e do grupo usado nas medianas.
- [x] A verificação de deputado que sumiu é pulada quando a versão no ar não tem cadastro.
- [x] Na virada da legislatura, com poucas posses registradas, as despesas novas são publicadas com alerta.
- [x] A lista vazia da 58ª é aceita com alerta só em fevereiro de 2027; uma resposta com erro, nunca.
- [x] Deputado listado sem eventos usa o nome da lista.
- [x] A soma dos anos é igual ao total da legislatura.
- [x] Só a mudança do último mês consolidado cria versão.
- [x] Repetir a execução sem mudança resulta em `unchanged`.
- [x] Falha no cálculo mantém a versão anterior no ar.
- [x] Nenhuma tabela, arquivo ou log contém CPF, e-mail ou data de nascimento.

## Conferência no Mac

1. `expenses:import` com dados reais.
2. `expenses:verify` e `quota:verify` corretos, com **zero** divergência no cálculo de referência.
3. Segunda execução: `unchanged`.
4. Mostrar a menor e a maior soma diária de deputados em exercício.
5. Registrar o tempo da coleta, do cálculo e o tamanho do banco.

## Pronto quando

- [x] CI verde.
- [x] Os dois comandos de conferência corretos na nuvem.
- [x] Cada job em menos de 60 segundos na nuvem.
- [x] A segunda execução resulta em `unchanged`.
- [x] O cadastro original está no bucket privado.

## Pare e me mostre se

- Algum dos 13 tetos `match` não bater.
- O cálculo de referência divergir e a causa não for uma mudança na API.
- Aparecer uma situação ou transição que esta especificação não descreve.
- A API recusar as consultas ou pedir limite menor.

## Limitação conhecida

Quando a cadeira troca de mãos no mesmo dia, a Câmara dá a cota daquele dia a um só deputado, conforme a presença registrada. A API não informa isso, então o site conta o dia para os dois. O erro é de no máximo um dia por troca e sempre aumenta a cota-base. A metodologia deve explicar isso.

## Pendências para a fase 3

- **Acima de 100%.** Em 2025, 216 dos 528 deputados do ranking passaram de 100% da cota-base, e 393 ficaram entre 95% e 105%. Parte disso vem de adicionais de cargo que o site não consegue medir. É preciso decidir como ordenar quem passou de 100%.
- **Aviso de cargo.** Cerca de dois terços dos deputados ocuparam em algum momento do ano um cargo que pode gerar adicional. Um aviso tão comum precisa ser repensado.

## Pendências para depois

- **Limite de 60 minutos.** Cabem 15 jobs. Em 2028, com seis anos e cerca de 1.000 deputados, seriam 16. Rever antes de 2028.
- **Virada para a 58ª, em 1º/2/2027.** O limite diário não bloqueia mais, mas estes casos ainda bloqueiam:
  - a lista da 58ª vazia depois de fevereiro de 2027;
  - deputado listado sem estado, ou evento sem partido;
  - arquivo de despesas de 2027 inexistente ou vazio, que a fase 1 só aceita em janeiro.
- **Posses atrasadas.** Se algum dia de fevereiro de 2027 continuar fora do limite, o cadastro passa a ser rejeitado quando o mês for consolidado, em 29/5/2027.
- **Deputado que sumir da lista** bloqueia a publicação, inclusive das despesas novas. Antes do lançamento, criar um comando para aceitar o caso após conferência manual.

## Resultados

### No Mac, em 23/12/2026

`expenses:verify` e `quota:verify` passaram em todos os itens, com **zero** divergência no cálculo de referência. A primeira execução partiu de uma versão sem cadastro e publicou uma nova. A segunda resultou em `unchanged`.

| Etapa | Primeira execução | Segunda execução |
|---|---:|---:|
| Lista de deputados | 3,7 s | 0,9 s |
| Históricos, em 5 partes | 57,4 s | 59,2 s |
| Fechar o cadastro | 0,15 s | 0,07 s |
| Calcular e publicar | 0,88 s | 0,02 s |

- **Parte mais lenta:** 15,2 segundos.
- **Soma diária de deputados em exercício,** sem contar o dia da saída: de 504, em 30/7/2025, a 514, em 31/12/2024.
- **Banco:** 329 MB, dos quais cerca de 19 MB são das tabelas novas.
- **Memória:** pico de 109 MiB do processo, com os arquivos de despesas já importados.

### Na nuvem, em 23/12/2026

Commit `3f7924e`. `expenses:verify` e `quota:verify` terminaram com código 0, sem nenhuma diferença.

| Execução | Resultado | Tempo total |
|---|---|---:|
| 3 | `published`: versão 2, consolidada até ago/2026 | 61 s |
| 4 | `unchanged`, com o cadastro reaproveitado | 60 s |

- **Cadastro:** 649 deputados e 2.956 eventos.
- **Jobs:** a lista, as cinco partes e o fechamento somaram cerca de 55 segundos. Portanto, cada um ficou abaixo de 60 segundos.
- **Alertas:** um só, o das 10 pessoas com despesa e sem exercício na 57ª.
- **Arquivo:** o cadastro foi guardado no bucket privado, sem erro.
