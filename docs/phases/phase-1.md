# Fase 1: importação das despesas

Complementa `docs/spec.md`. Objetivo: trazer os quatro arquivos da Câmara para o banco, com prova da origem, validação e troca de versão sem risco para o site.

No fim, os totais por deputado e mês devem bater com os valores oficiais já conferidos.

## Fora desta fase

Cadastro e períodos de exercício dos deputados, cota-base, percentual, ranking real e mudanças nas telas. As páginas continuam com dados fictícios.

## Decisões que mudam a especificação

Atualize `docs/spec.md` no primeiro commit:

1. **Inserção em massa no lugar de `COPY`.** O Laravel Rust 0.5 não expõe `COPY`. Usar `INSERT` com várias linhas, em blocos. O limite do Postgres é de 65.535 parâmetros por comando. O tamanho do bloco, 1.000 linhas, fica em uma constante: o banco da nuvem é menor que o do Mac, e talvez seja preciso ajustar.
2. **`ideDocumento` é texto.** Em 71.648 linhas de 2025 e 2026 ele não é um número, e em 17 está vazio.
3. **CPF também pode aparecer em `txtNumero`.** Há 68 números com CPF válido nesse campo. Em dois deles, o CPF é só uma parte do texto.
4. **Validação por cadastro fica para a fase 2**, quando o cadastro existir.
5. **O teste principal passa para esta fase.** Ele depende só do valor usado, não da cota-base.
6. **A partição é criada separada e anexada no fim.** `CREATE TABLE ... PARTITION OF` bloqueia as leituras do site até o fim da carga.
7. **Cadeia de jobs por ano**, com publicação no fim, e tabelas novas para as execuções.

## Bibliotecas

Autorizada: `csv`. Qualquer outra precisa de aprovação.

## Tarefas

Um commit por tarefa, sem parar entre elas. Pare se uma verificação falhar, se precisar sair da especificação ou se surgir outra dependência.

### 1.1 Regras puras em `crates/cota-core`

Sem banco, HTTP ou Laravel.

- **Dinheiro:** converter texto em centavos `i64`, sem passar por `f64`. Aceitar sinal, ponto e uma ou duas casas. Vazio é ausência, não zero. Rejeitar o resto.
- **Valor usado:** a regra do sinal de `vlrDocumento`, seção 5.1 da especificação.
- **Legislatura e mês consolidado:** seções 5.3 e 5.4.
- **Privacidade:** mascarar CPF como `***.456.789-**`.

| Campo | Regra de máscara |
|---|---|
| `txtCNPJCPF` com 11 números | Sempre |
| `txtFornecedor` | Toda sequência de 11 dígitos, com ou sem pontuação, mesmo que não seja CPF válido |
| `txtNumero` | Toda sequência isolada de 11 dígitos que seja CPF válido, mesmo dentro de um texto maior. Muitas notas têm 11 dígitos, por isso as outras ficam |
| `txtTrecho` | A mesma regra de `txtNumero`, por precaução. Nos arquivos atuais não há nenhum caso |

CNPJ nunca é mascarado.

`txtCNPJCPF` perde só a pontuação e os espaços, e passa para maiúsculas:

- **CNPJ:** 14 posições, sendo 12 números ou letras seguidos de 2 números. `12.ABC.345/01DE-35` é guardado como `12ABC34501DE35`.
- **CPF:** 11 números, sempre mascarado.
- **Qualquer outro formato rejeita a carga**, inclusive três letras seguidas de um CPF válido, como `CPF 123.456.789-09`. Esse texto tem 14 posições, mas guardaria um CPF inteiro.
- O dígito verificador do CNPJ não é conferido.

### 1.2 Tabelas

```text
ingestion_runs         id, status (running, unchanged, published, rejected, failed),
                       started_at, finished_at, reason, alerts,
                       accepted_year, accepted_reason, accepted_csv_sha256
imports                id, year, zip_sha256, csv_sha256, zip_bytes, csv_bytes, row_count,
                       used_cents, archive_path, status (ready, rejected, pruned),
                       rejected_rule, reason, collected_at
ingestion_run_imports  run_id, year, import_id
expenses               import_id, row_number, ... (partitioned by import_id)
snapshots              id, run_id, published_at
snapshot_imports       snapshot_id, year, import_id
current_snapshot       a single row pointing to the published snapshot
```

- Chave de `expenses`: `(import_id, row_number)`. O número da linha preserva os lançamentos idênticos.
- Índices: `(deputy_id, year, month)` e `supplier_document`.
- Só uma execução `running` por vez, garantida por índice único parcial. Execução parada há mais de 30 minutos vira `failed`.
- `imports` tem índice único parcial em `(year, csv_sha256)` para `status = 'ready'`.
- `ingestion_run_imports` guarda o que cada execução validou, seja carga nova ou reaproveitada. É dela que sai a versão.
- `pruned` marca a importação cujas linhas a limpeza já apagou. Ela não pode ser reaproveitada: se a Câmara voltar a um arquivo antigo, ele é carregado de novo.
- Uma versão nasce e é publicada na mesma transação, por isso `snapshots` não tem situação. A rejeição fica na execução e na importação.
- **Toda gravação de `ready` e toda publicação travam a linha de `ingestion_runs` na mesma transação** e confirmam que ela ainda está `running`. Uma execução vencida nunca grava nem publica.

| Coluna de `expenses` | Origem | Tipo |
|---|---|---|
| `deputy_id` | `ideCadastro` | inteiro, nulo para liderança |
| `holder_name` | `txNomeParlamentar` | texto |
| `state` | `sgUF` | texto; `NA` é um valor real |
| `party` | `sgPartido` | texto |
| `year`, `month` | `numAno`, `numMes` | inteiro |
| `category_code`, `category_name` | `numSubCota`, `txtDescricao` | inteiro, texto |
| `subcategory_code`, `subcategory_name` | `numEspecificacaoSubCota`, `txtDescricaoEspecificacao` | inteiro, texto |
| `supplier_name` | `txtFornecedor` | texto, mascarado |
| `supplier_document` | `txtCNPJCPF` | CNPJ sem pontuação ou CPF mascarado |
| `document_number` | `txtNumero` | texto, mascarado |
| `document_type` | `indTipoDocumento` | inteiro |
| `issued_at` | `datEmissao` | data e hora sem fuso, nulo se vazio |
| `document_cents`, `rejected_cents`, `net_cents`, `refunded_cents` | `vlrDocumento`, `vlrGlosa`, `vlrLiquido`, `vlrRestituicao` | inteiro; glosa e restituição aceitam nulo |
| `used_cents` | calculado | inteiro |
| `route` | `txtTrecho` | texto |
| `source_document_id` | `ideDocumento` | texto, nulo se vazio |
| `source_url` | `urlDocumento` | texto, nulo se vazio |

**Nunca gravar:** `cpf`, `nuCarteiraParlamentar` e `txtPassageiro`. As outras colunas do CSV são ignoradas nesta fase.

### 1.3 Importar um ano

O job `ImportYear { run_id, year }`:

1. Baixa o ZIP, com os limites da fase 0.
2. Calcula os dois SHA-256.
3. Se já existir importação `ready` com o mesmo ano e CSV, termina e reaproveita.
4. Guarda o ZIP original em `chamber/expenses/{ano}/{csv_sha256}.zip`, no disco padrão. **Antes** de gravar no banco.
5. Em **uma transação**:
   1. cria uma tabela separada, com `CHECK (import_id = N)`;
   2. lê o CSV em fluxo e insere em blocos;
   3. cria a chave e os índices, e valida;
   4. trava a execução, confirma que está `running` e marca a importação como `ready`;
   5. anexa a tabela a `expenses`, com espera curta por bloqueio.
6. Se a validação falhar, desfaz a transação e registra a importação como `rejected`, com o motivo.

Cuidados:

- Ler e descompactar em `spawn_blocking`, enviando blocos por um canal limitado. A memória não pode crescer com o arquivo.
- Com a chave, os índices e o `CHECK` já prontos, o Postgres anexa sem varrer as linhas. O site lê `expenses` durante toda a carga.
- `tries = 2`, com 60 segundos de espera, e `timeout = 85.seconds()`. Uma segunda tentativa não pode duplicar nada.
- **Só são repetidos:** falha de conexão, tempo esgotado, status 429 e 5xx. Arquivo rejeitado e os outros status encerram a execução na hora.
- **Pior caso da cadeia:** cada job leva até 85 + 60 + 85 = 230 segundos. Com cinco anos e a publicação, são 23 minutos, abaixo dos 30 da execução vencida. O limite é atingido com sete anos, em 2029; antes disso, é preciso rever os tempos.
- O Postgres pode repetir o valor recebido na mensagem de erro. Por isso, os valores são convertidos antes do `INSERT`, e o erro do banco é trocado por outro, só com o ano, as linhas e o código.
- Em produção, a importação é recusada se o disco padrão for local: o original iria para um disco temporário e se perderia.
- A mensagem de erro cita ano, linha e coluna, **nunca o conteúdo da linha**. A linha é a do lançamento, igual a `row_number`: o CSV tem quebras de linha dentro de campos.

### 1.4 Validar e publicar

Regras por ano:

| Verificação | Se falhar |
|---|---|
| As 32 colunas, na ordem conhecida | Rejeita |
| Todas as linhas com o ano do arquivo e mês de 1 a 12 | Rejeita |
| Valores numéricos válidos, com documento e líquido preenchidos | Rejeita |
| Valor de documento igual a zero com líquido diferente de zero | Rejeita |
| Documento do fornecedor no formato de CPF ou de CNPJ, numérico ou alfanumérico | Rejeita |
| Linhas gravadas iguais às lidas | Rejeita |
| Linhas do ano não caíram mais de 2% sobre a versão no ar | Rejeita |
| Total de ano encerrado não mudou mais de 1% sobre a versão no ar | Rejeita |
| Arquivo só com o cabeçalho | Rejeita, exceto o do ano corrente em janeiro, que entra com alerta |
| Código de despesa desconhecido | Publica com alerta |

Ano encerrado é aquele em que dezembro já está consolidado. As comparações com a versão no ar não se aplicam à primeira carga.

Uma cadeia de jobs executa os anos em sequência e termina em `PublishSnapshot { run_id }`:

- Só publica com uma importação `ready` para cada ano esperado: de 2023 ao ano corrente.
- Se as importações forem as mesmas da versão no ar, marca a execução como `unchanged` e não cria versão.
- Trava `current_snapshot`, cria a versão e troca o ponteiro na mesma transação.
- Falha em qualquer ano deixa a versão atual no ar e marca a execução como `failed` ou `rejected`.
- Em janeiro, o arquivo do ano novo pode ainda não existir. Um 404 só é aceito para o ano corrente, só durante janeiro e só se a versão no ar ainda não tiver esse ano; a versão sai sem ele, com alerta. Assim, um 404 passageiro nunca tira do site um ano já publicado.
- "Hoje" é a data de início da execução, em UTC. Uma execução que atravessa a virada do ano não muda de regra no meio.

Limpeza: depois de publicar, apaga as partições que não pertencem às três últimas versões publicadas e marca as importações como `pruned`. **Nunca apaga o arquivo original.** Usa espera curta por bloqueio; se falhar, gera alerta, a versão nova continua no ar e a próxima execução tenta de novo.

### 1.5 Comandos e agendamento

| Comando | Função |
|---|---|
| `expenses:import` | Inicia uma execução |
| `expenses:import --accept-variation={ano} --reason="..."` | Aceita uma queda ou variação grande e já conferida. Não ignora as outras regras |
| `expenses:status` | Mostra a versão no ar, as importações e a última execução |
| `expenses:verify` | Compara a versão no ar com os valores oficiais |

`--accept-variation` vale só para o arquivo rejeitado mais recente daquele ano:

- o `csv_sha256` aceito e o motivo ficam gravados na execução;
- se o arquivo baixado for outro, a regra de variação continua valendo e a carga é rejeitada;
- se a rejeição mais recente daquele ano não for por variação, ou se não houver nenhuma, o comando recusa a opção.

- Agendar `expenses:import` para 09:00 UTC, com `on_one_runner`. Horário fixo em UTC, porque o Brasil não tem horário de verão hoje.
- Remover `chamber:probe` e seu job. Reaproveitar o código de download.

### 1.6 Conferência com os valores oficiais

`expenses:verify` embute `tests/fixtures/official_monthly_totals.csv` no executável e mostra:

1. Quantos dos 246 meses `match` batem ao centavo com `official_total`.
2. Quantos dos 3 meses `known_difference` batem com `calculated_total`.
3. Se o SHA-256 do CSV for o de referência, se linhas e total do arquivo batem com a tabela abaixo.
4. Se os quatro forem os de referência, se o total de deputados de fev/2023 a ago/2026 é R$ 920.350.296,26, com 657 deputados e 837.158 lançamentos.

A comparação é por arquivo. Se o SHA-256 do ano for outro, a divergência é informada como mudança na fonte, não como erro. Se for o de referência, qualquer divergência encerra com código 1.

| Ano | Linhas | Total usado, com lideranças (R$) |
|---|---:|---:|
| 2023 | 232.763 | 248.248.544,09 |
| 2024 | 232.945 | 254.040.553,03 |
| 2025 | 236.744 | 265.193.214,80 |
| 2026 | 184.525 | 232.262.271,76 |

O arquivo de 2023 inclui janeiro, que pertence à 56ª legislatura. A linha é importada, mas fica fora dos totais da 57ª.

## Testes automáticos

Use CSVs pequenos e **inventados**. Nunca coloque trechos dos arquivos reais no repositório.

- [x] `"-1234.5"` vira `-123450`; `"1.234,50"`, `"1e3"` e `"1.005"` são rejeitados.
- [x] Os sinais: reembolso, passagem emitida, passagem cancelada e lançamentos fora do padrão.
- [x] CPF mascarado nos três campos, com e sem pontuação. CNPJ e nota de 11 dígitos sem CPF válido ficam intactos.
- [x] Quebra de linha dentro de `txtTrecho`, BOM, `NA`, data vazia, glosa vazia e `ideDocumento` não numérico.
- [x] Duas linhas idênticas viram duas linhas e somam duas vezes.
- [x] Repetir a importação não cria nada novo.
- [x] Um erro no último bloco não deixa partição nem linhas para trás.
- [x] Arquivo rejeitado mantém a versão anterior no ar.
- [x] Cada regra de validação tem um caso que falha.
- [x] Duas execuções ao mesmo tempo: só uma roda.
- [x] Uma execução vencida não grava `ready` nem publica, com duas sessões reais do banco.
- [x] `--accept-variation` aceita só o arquivo rejeitado: outro arquivo é rejeitado, e sem rejeição por variação o comando recusa.
- [x] Uma leitura de `expenses` responde durante a carga.
- [x] Status 404 não é repetido; 503 e falha de conexão são, 60 segundos depois.
- [x] Mudança em um ano reaproveita as importações dos outros três.
- [x] A limpeza preserva a versão no ar, as duas anteriores e todos os originais.
- [x] Nenhuma coluna do banco contém o CPF ou o passageiro inventados no arquivo de teste.
- [x] As mensagens de erro e os logs também não contêm esses dados.

## Conferência no Mac

1. `expenses:import` com os quatro anos reais.
2. `expenses:verify` com todos os itens corretos.
3. `expenses:import` de novo: resultado `unchanged`.
4. Procurar CPF válido em todas as colunas de texto. Só mostrar a contagem por coluna, nunca o valor. Em `document_number` e `supplier_name`, o esperado é zero. Em `source_document_id`, cerca de 8: são identificadores hexadecimais que, por coincidência, contêm 11 dígitos que formam um CPF válido.
5. Registrar tempo por ano e tamanho do banco.

## Infraestrutura

| Recurso | Configuração | US$/mês |
|---|---|---:|
| Bucket | Privado, disco padrão | menos de 0,10 |
| Agendador | Ligado na aplicação, após a primeira carga conferida | cerca de 0,10 |
| Banco | Cerca de 0,5 GB com três versões | cerca de 0,25 |

Um ano ocupa de 65 a 80 MB no Postgres, com índices. Os quatro ZIPs somam 32 MB. O agendamento acorda o ambiente uma vez por dia.

O bucket contém os arquivos originais, com CPF e nomes de passageiros. Por isso é **privado**, sem link público e sem endereço no site.

## Pronto quando

- [x] CI verde.
- [x] Os quatro anos carregados na nuvem, cada um em menos de 60 segundos.
- [x] `expenses:verify` correto na nuvem.
- [x] A segunda execução resulta em `unchanged`.
- [x] Um arquivo corrompido é rejeitado em teste, sem afetar a versão no ar.
- [x] Os quatro originais estão no bucket privado.
- [ ] Agendamento ligado e uma execução automática conferida.

## Pare e me mostre se

- Um ano passar de 60 segundos na nuvem, ou a memória passar de 350 MB.
- Algum dos 246 meses não bater com os arquivos de referência.
- Aparecer um caso no CSV que esta especificação não descreve.
- For preciso gravar CPF, passageiro ou trecho do arquivo em log.

## Resultados

### No Mac, em 23/12/2026

Versão otimizada, com os quatro arquivos de referência. `expenses:verify` passou em todos os itens, e a segunda execução resultou em `unchanged`.

| Ano | Linhas | Total usado (R$) | Tempo | Download | Tabela com índices |
|---|---:|---:|---:|---:|---:|
| 2023 | 232.763 | 248.248.544,09 | 4,8 s | 1,4 s | 78 MB |
| 2024 | 232.945 | 254.040.553,03 | 4,3 s | 1,0 s | 78 MB |
| 2025 | 236.744 | 265.193.214,80 | 4,3 s | 0,9 s | 80 MB |
| 2026 | 184.525 | 232.262.271,76 | 3,6 s | 0,8 s | 65 MB |

- Execução inteira: 17 segundos, com pico de 169 MiB de memória. Banco: 310 MB.
- CPFs válidos: zero em todas as colunas de texto, exceto 8 coincidências em `source_document_id`, como previsto. Nenhum dos CPFs dos arquivos originais aparece no banco.
- Máscaras aplicadas: 7.009 em `supplier_document`, 2.939 em `supplier_name` e 68 em `document_number`.

### Na nuvem

`expenses:verify` passou em todos os itens, e a segunda execução resultou em `unchanged`.

| Ano | Linhas | Total usado (R$) | Tempo |
|---|---:|---:|---:|
| 2023 | 232.763 | 248.248.544,09 | 7.698 ms |
| 2024 | 232.945 | 254.040.553,03 | 7.077 ms |
| 2025 | 236.744 | 265.193.214,80 | 8.388 ms |
| 2026 | 184.525 | 232.262.271,76 | 6.539 ms |

Pico de memória: 126.592 kB. É o do processo, que atendeu os quatro anos.
