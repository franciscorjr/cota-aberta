# Fase 4: início, comparador, fornecedor e metodologia

Complementa `docs/spec.md`. Objetivo: completar as páginas do site com dados reais e ligar todas entre si.

Desenho das telas: https://claude.ai/artifact/MBAwjTCc1moJxidZGGfQdV. É privado; se não abrir, use as descrições deste documento. Onde houver diferença, vale este documento. As cores, a formatação e as regras de acessibilidade são as da fase 3.

## Fora desta fase

Cartão e botões de compartilhamento (fase 5); mapa do site, aquecimento do HTML e teste de carga (fase 6). O botão "Compartilhar" continua sem aparecer.

## Decisões que mudam a especificação

Atualize `docs/spec.md` no primeiro commit:

1. **Fornecedor fora dos buscadores.** Toda página de fornecedor responde com `X-Robots-Tag: noindex`, inclusive depois do lançamento. Muitos CNPJs são de pessoas que trabalham por conta própria, e o nome da empresa é o nome da pessoa. O site não tem busca nem ranking de fornecedores.
2. **Tabelas de fornecedor.** `supplier_totals` guarda o valor por CNPJ, deputado, legislatura, ano e categoria. Entra a tabela `suppliers`, com os nomes.
3. **Pagamentos.** Não há página com todos os pagamentos de um fornecedor. A lista completa fica nas despesas de cada deputado, que ganham o filtro `fornecedor`.
4. **Comparador sem aviso de cargo.** Os cargos ficam só no perfil, como decidido na fase 3.
5. **Contato por configuração.** Responsável e e-mail vêm de variáveis de ambiente e podem ficar vazios até o lançamento.

## Tarefas

Um commit por tarefa, sem parar entre elas. Nenhuma biblioteca nova está autorizada. Valem as regras de parada das fases anteriores.

### 4.1 Calcular os fornecedores

```text
suppliers        snapshot_id, cnpj, name, other_names (jsonb), other_name_count
supplier_totals  snapshot_id, cnpj, deputy_id, legislature, year, category,
                 used_cents, entry_count
```

- Só entram documentos que `Document::identifies` reconhece como CNPJ. CPF mascarado e documento fictício **nunca** entram.
- Só entram despesas de quem está no cadastro. Lideranças e pessoas sem mandato na legislatura ficam fora.
- `supplier_totals` soma **só meses consolidados**. Janeiro de 2027 pertence à 57ª.
- `suppliers` tem todo CNPJ com despesa desde fev/2023, mesmo que só em meses parciais.
- **Nome:** o do lançamento mais recente. **Outros nomes:** os diferentes dele, sem contar maiúsculas, acentos, pontuação e espaços repetidos. Guardar até 10, dos mais usados para os menos, e o total.
- Os nomes já vêm com CPF mascarado da ingestão. Um teste deve garantir isso nas duas tabelas.
- O cálculo ocorre na publicação, na mesma transação. A limpeza de versões antigas inclui as duas tabelas.

**Se o cálculo falhar:** a versão anterior continua no ar, e nenhuma linha parcial fica nas tabelas.

Hoje são 45.643 CNPJs, 1.167 deles só com meses parciais, e cerca de 168 mil linhas em `supplier_totals`.

A versão no ar não terá essas tabelas preenchidas até a próxima importação. A regra que decide se há versão nova precisa perceber isso e publicar, mesmo sem mudança nos dados. `snapshots.calculation` guarda o número da regra de cálculo, que muda quando o cálculo muda. Até essa importação, as páginas ficam sem links de fornecedor, e `/fornecedores/...` dá 404.

**Índice.** Sem ele, os dez pagamentos da LATAM leem cerca de 170 MB de `expenses`. O índice de documento e data entra no lugar do índice de documento. O novo é criado antes, e o antigo só sai no fim da migração. A tabela de um ano novo recebe o índice antes de ser anexada.

### 4.2 Conferir com a referência

`quota:verify` passa a usar também `tests/fixtures/reference_suppliers.csv`, com 500 linhas: os 100 maiores fornecedores de cada período, com total, número de deputados e de lançamentos. Foi calculado em Python com os dados de 23/12/2026, até ago/2026.

Também confere:

| Período | CNPJs | Total pago a CNPJs (R$) |
|---|---:|---:|
| 57ª | 44.476 | 886.042.888,24 |
| 2023 | 20.434 | 223.109.887,60 |
| 2024 | 22.165 | 243.417.200,85 |
| 2025 | 22.003 | 254.331.740,43 |
| 2026 | 20.141 | 165.184.059,36 |

Os R$ 34.327.455,45 que faltam para o total da 57ª foram pagos a pessoas físicas ou têm documento fictício.

### 4.3 Cabeçalho, rodapé e configuração

- **Menu:** Início, Ranking, Comparar e Metodologia, mais o tema. No computador, tudo visível. Em telas estreitas, um botão "Abrir menu", que funciona pelo teclado, fecha com Esc e ao escolher um item, e funciona sem JavaScript.
- **Rodapé:** acrescentar "Ler a metodologia" e "Pedir uma correção", que leva a `/metodologia#correcao`.
- **Configuração:** `SITE_OWNER` e `CONTACT_EMAIL`, vazios no `.env.example`. As duas entram na chave do HTML guardado, como o nome do site.

### 4.4 Busca de deputados

Uma função só, usada na página inicial e no comparador.

- Procura entre todos que tiveram exercício nas legislaturas do site, inclusive quem está fora do ranking.
- De 2 a 60 caracteres, sem acentos, maiúsculas ou pontuação.
- Toda palavra digitada precisa combinar com algum destes campos: parte do nome; parte do nome do estado; sigla do estado inteira; sigla do partido inteira.
- **Siglas:** uma palavra igual a uma sigla de estado ou de partido procura só essa sigla, ou um nome que tenha a palavra inteira. Assim, "al" traz Alagoas, e "ali" procura parte do nome. Vale só para esta busca; o filtro por nome do ranking não muda.
- O partido e o estado são os mais recentes do deputado.
- Ordem: primeiro os nomes que começam com o texto digitado, depois os demais, em ordem alfabética.
- Mostra até 8 e informa quantos há ao todo.
- Digitar atualiza depois de 300 ms, com as mesmas regras do filtro de nome da fase 3. Funciona sem JavaScript, com Enter.

### 4.5 Página inicial

1. Título "Veja como cada deputado federal usa a cota parlamentar" e "Dados oficiais da Câmara, fáceis de entender e de conferir."
2. **Busca**, com o rótulo "Busque por nome, estado ou partido", em `/?busca=`. Cada resultado mostra nome, partido e estado, e leva ao perfil. Sem resultado: "Nenhum deputado encontrado. Confira o nome ou busque pelo estado."
3. "Veja o ranking": botões "Maior uso" e "Menor uso", iguais, e "Comparar deputados". Abaixo, "Usar menos não significa trabalhar melhor. Usar mais não indica irregularidade."
4. "Para onde foi a cota de todos os deputados": total e número de deputados da legislatura mais recente com mês consolidado, e seis categorias, da maior para a menor. Missão oficial entra em "Passagens aéreas". Abaixo: "Só meses consolidados. Não inclui as lideranças partidárias."
5. "O que é a cota parlamentar?": o texto usa o menor e o maior valor da tabela vigente, lidos do banco.
6. "Por que confiar nos números": "Vêm só da Câmara", "A regra é igual para todos" e "Erros podem ser contestados".

**A página nunca mostra nomes de deputados antes de uma busca.**

Valores esperados hoje: 647 deputados, R$ 920,4 milhões.

| Categoria | R$ milhões | Parte |
|---|---:|---:|
| Divulgação do mandato | 344,3 | 37,4% |
| Passagens aéreas | 171,8 | 18,7% |
| Aluguel de veículos | 152,9 | 16,6% |
| Escritório de apoio | 117,5 | 12,8% |
| Combustíveis | 80,8 | 8,8% |
| Outras despesas | 53,1 | 5,8% |

As partes somam 100,1% por causa do arredondamento. Não ajustar.

### 4.6 Comparador

`/comparar?ids=1,2,3&periodo=&busca=`

- De dois a três deputados, na ordem escolhida. Identificador inválido, repetido ou além do terceiro é descartado.
- Período com as mesmas regras e o mesmo padrão do ranking. É igual para todos.
- Escolha pela busca da tarefa 4.4, sem oferecer quem já foi escolhido. Cada escolhido tem um botão "Remover", com o nome no rótulo para leitor de tela.
- Com nenhum ou um escolhido, a página explica o que falta e não mostra a comparação.

**Conteúdo, com dois ou três**

1. Percentual da cota-base de cada um, com nome, partido, estado e barra. Todos com a mesma cor e o mesmo tamanho.
2. "Valores em reais": total usado, média por mês no cargo e cota-base do período.
3. Se os estados forem diferentes: "Os estados são diferentes. A cota-base muda com o preço das passagens até Brasília. Para comparar, prefira o percentual."
4. "Em que cada um usou a cota": as seis categorias, com valor e parte do gasto de cada deputado.
5. "Usar menos não significa trabalhar melhor. Usar mais não indica irregularidade."
6. "Copiar link desta comparação", com confirmação em texto. Se o navegador não permitir, mostrar o endereço em um campo selecionável.

**Regras**

- Nunca destacar um vencedor, usar palavras como "melhor" ou "pior", nem ordenar por valor.
- Alguém com percentual exibido acima de 100,0%: mostrar o texto `OVER_QUOTA` uma vez.
- Só meses parciais no período: "Ainda não há mês consolidado neste período", sem percentual.
- Quem não esteve no cargo no período: "Não ocupou o cargo neste período", sem percentual.
- Menos de 90 dias consolidados: as medidas normais e "Ficou N dias no cargo neste período".
- Total zero ou negativo: "Sem gasto no período" no lugar da parte de cada categoria.
- O perfil ganha o botão "Comparar", que leva o deputado e o período.
- Responde com `X-Robots-Tag: noindex` e não entra no cache de HTML.

### 4.7 Página de fornecedor

`/fornecedores/{cnpj}?periodo=`, com 14 letras ou números. CNPJ com pontuação ou minúsculas redireciona com 301. A barra da pontuação divide o endereço em dois, e essa forma também redireciona.

- CPF, documento fictício, CNPJ malformado ou sem despesas no site: **404**.
- **Período padrão:** a legislatura mais recente em que o fornecedor recebeu.

**Conteúdo**

1. "Fornecedor", nome e CNPJ. Se houver, "Aparece com outros N nomes", que abre a lista e "Somamos tudo pelo CNPJ".
2. Períodos.
3. "Recebeu da cota parlamentar": total, número de deputados e situação dos dados. Se for um só tipo de despesa, dizer qual.
4. Aviso fixo: "Receber da cota não indica irregularidade. Deputados podem contratar empresas para serviços do mandato. Esta página não mostra outros contratos da empresa."
5. "Quem contratou": deputado com link para o perfil, partido, estado, valor e parte do total. O partido é o do fim do período, como no ranking; para quem não exerceu no período, o último conhecido. Do maior para o menor, 50 por página, com `pagina`. Cada linha tem "Ver as despesas", que abre as despesas do deputado com este fornecedor e período.
6. "Valor recebido por ano".
7. "Pagamentos mais recentes": dez, do período escolhido, inclusive parciais, sem os de lideranças e de pessoas sem mandato, com o nome do deputado, o tipo, a data, o valor e "Ver nota na Câmara".
8. No rodapé: "Só CNPJ tem página. Pessoas físicas aparecem nas despesas com o CPF oculto."

**Casos especiais**

- Só meses parciais: "Ainda não há mês consolidado neste período" e os pagamentos.
- Nada no período: "Não recebeu da cota neste período", com links para os períodos em que recebeu.
- Total zero ou negativo: mostrar o valor, sem as partes.

**Desempenho.** A LATAM tem 146.834 lançamentos e 627 deputados. Os totais saem de `supplier_totals`; só os dez pagamentos leem `expenses`. Meta: menos de 300 ms na nuvem para o maior fornecedor.

A página de fornecedor não entra no cache de HTML: são mais de 45 mil endereços.

### 4.8 Links para o fornecedor

- No perfil e nas despesas, o nome do fornecedor com CNPJ verdadeiro leva à página dele, com o mesmo período.
- Pessoa física e documento fictício continuam sem link.
- `/deputados/{id}-{nome}/despesas` ganha `fornecedor={cnpj}`, combinado com os outros filtros. A tela mostra "Só pagamentos a NOME" e "Remover este filtro". "Limpar filtros" também o remove.
- O filtro só aceita CNPJ verdadeiro com página. Outro valor é descartado.

### 4.9 Metodologia

`/metodologia`, com índice no computador e âncoras estáveis. Os números vêm do banco ou de constantes de `cota-core`, nunca copiados à mão: prazo de 90 dias, mínimo de 90 dias e as tabelas da cota-base.

Texto, na ordem:

**Como fazemos as contas.** Usamos só dados oficiais da Câmara e a mesma regra para todos os deputados. Aqui você confere cada passo.

**A conta principal** (`#conta`). O percentual mostra quanto o deputado usou da cota-base do seu estado. Exemplo: R$ 373.600,00 ÷ R$ 495.610,32 = 75,4%. Exemplo fictício: deputada de Goiás em 2025. A cota-base é de 12 meses de R$ 41.300,86.

**O que cada número significa** (`#numeros`)

- *Total usado:* soma das despesas, sem os valores que a Câmara recusou e sem os créditos de passagens canceladas. Conta no mês informado pela Câmara.
- *Média por mês no cargo:* total dividido pelos meses de exercício. Um mês incompleto conta só pelos dias no cargo.
- *Cota-base:* valor mensal oficial do estado, sem os adicionais que alguns cargos recebem.
- *Dados consolidados:* o deputado tem 90 dias para entregar as notas. Antes disso, o mês aparece como parcial e fica fora do ranking. Mesmo um mês consolidado pode mudar, se a Câmara corrigir seus registros.

**Quem entra no ranking** (`#ranking`). Deputados com pelo menos 90 dias no cargo, contando só meses consolidados. Quem não usou a cota entra com 0%. Valores iguais recebem a mesma posição. Não há ranking por mês, porque a sobra de um mês pode ser usada nos seguintes do mesmo ano. Também não há ranking de partidos.

**Casos especiais** (`#casos`)

- *Cargo com adicional:* líderes, vice-líderes, presidentes de comissão permanente e alguns outros cargos podem ter cota maior. Os dados públicos não mostram, em todos os casos, quem recebeu o adicional. Por isso ele não entra na conta. O perfil lista os cargos, com as datas.
- *Uso acima de 100%:* o texto `OVER_QUOTA`.
- *Suplentes e afastamentos:* a cota-base é proporcional aos dias no cargo, contando o da entrada e o da saída. Licença sem convocação de suplente não reduz o valor.
- *Troca de deputado no mesmo dia:* o dia conta para os dois. A Câmara dá a cota daquele dia a um só, mas os dados não dizem a qual. A diferença é de no máximo um dia por troca.
- *Suspensão do mandato:* os dias de suspensão não contam.
- *Troca de partido:* o deputado aparece uma vez só. O filtro usa o partido do fim do período.
- *Mês com valor negativo:* ocorre quando os créditos superam as despesas do mês.
- *Lideranças partidárias:* têm despesas próprias, que não são atribuídas a nenhum deputado e ficam fora dos totais.
- *Acertos de mandatos anteriores:* lançamentos de quem não teve mandato na legislatura ficam fora dos totais.
- *Fornecedores:* os valores são somados pelo CNPJ, mesmo com nomes escritos de formas diferentes. Quando a Câmara não informa um CNPJ, a soma usa o nome.

**Cota-base de cada estado** (`#cota-base`). O valor muda porque considera o preço das passagens até Brasília. Um reajuste não altera os meses anteriores. Tabela com os 27 estados e uma coluna por vigência. Abaixo: "O início em março de 2026 foi deduzido dos tetos publicados pela Câmara."

**O que não fazemos** (`#limites`)

- Não damos nota a deputados nem avaliamos o mandato.
- Não dizemos se uma despesa é legal ou ilegal.
- Não estimamos valores que faltam.
- Não mostramos CPF completo nem nomes de passageiros.
- Não incluímos salário, verba de gabinete nem emendas.

**Privacidade** (`#privacidade`). O site não tem cadastro, anúncios nem ferramentas de estatística. O tema escolhido fica só no seu navegador. A hospedagem pode usar cookies técnicos de segurança, chamados `__cf_bm` e `_cfuvid`. As fotos são carregadas do site da Câmara.

**Achou um erro?** (`#correcao`). Qualquer pessoa, inclusive o deputado citado, pode pedir uma correção. Se o erro for nosso, corrigimos e registramos a mudança. Se o dado estiver igual ao da Câmara, mantemos o valor e indicamos quem pode corrigir.

- Com `CONTACT_EMAIL`: mostrar o responsável, o e-mail e "Comparamos com a fonte oficial em até 5 dias úteis."
- Sem ele: "Contato a definir." e **nenhum prazo**.

**Fontes oficiais** (`#fontes`)

- [Dados Abertos da Câmara](https://dadosabertos.camara.leg.br/swagger/api.html)
- [Entenda a Cota Parlamentar](https://www.camara.leg.br/cota-parlamentar/entenda-a-cota-parlamentar)
- [Ato da Mesa nº 43/2009](https://www2.camara.leg.br/legin/int/atomes/2009/atodamesa-43-21-maio-2009-588364-normaatualizada-cd-mesa.html)

**Histórico** (`#historico`). Lista de mudanças com data e motivo. Começa com "23/12/2026: primeira versão."

O ranking e o perfil ganham links para as âncoras certas. O exemplo fictício tem teste que usa a mesma conta de `cota-core`.

### 4.10 Cache

- Entram no HTML guardado: `/` sem busca e `/metodologia`.
- Não entram: busca, comparador e fornecedor.
- Somas da página inicial e lista da busca ficam em `v{versao}:...` e são gravadas na publicação, como as da fase 3.

### 4.11 Tipo de despesa que some do arquivo

Cada arquivo é comparado, por tipo de despesa (`numSubCota`), com a importação do mesmo ano que está no ar:

| Tipo na versão no ar | No arquivo novo | Resultado |
|---|---|---|
| 10 linhas ou mais | nenhuma linha | Rejeita |
| 100 linhas ou mais | perdeu mais de 20% | Rejeita |
| Menos de 10 linhas | nenhuma linha | Publica com alerta |

- O motivo cita o ano, o tipo e as duas contagens: "2026: the file was rejected: type 998 fell from 100 to 0 rows". Se vários tipos caírem, todos aparecem.
- Esta regra vem antes da de 2% das linhas, porque explica melhor o problema.
- `expenses:import --accept-variation={ano} --reason="..."` também aceita esta rejeição, e só para o arquivo conferido.

### 4.12 `snapshots:rebuild`

Calcula de novo a versão no ar, com as mesmas importações e o mesmo cadastro, sem baixar nada. Serve para quando a regra de cálculo muda e a Câmara está com problema.

- Se a versão já segue a regra atual, não faz nada e informa.
- Conta como uma execução: não começa se outra estiver em andamento, e outra não começa durante ela.
- `ingestion_runs.is_rebuild` a separa das importações. "Verificados em" continua com a data da última importação, porque nada foi conferido na Câmara.
- `snapshots.calculated_on` guarda o dia das regras de cada versão. A versão refeita mantém o dia da anterior; portanto, nenhum mês passa a consolidado sem arquivos novos.
- Se falhar, a versão no ar continua, e o motivo fica na execução.

### 4.13 Limite no banco

**O caso.** Uma importação levou 49 minutos no Mac. A publicação consultava linhas gravadas na mesma transação, com estatísticas antigas, e o PostgreSQL escolheu um plano ruim. Corrigido com `ANALYZE` de `deputy_terms` e `suppliers` dentro da transação.

**Por que os 85 segundos não a interromperam.** Quem aplica o `timeout` do job é só o worker (`queue:work`). As medições no Mac usaram `QUEUE_CONNECTION=sync`, que executa os jobs dentro do próprio comando e ignora esse limite.

**Na nuvem o worker aplica o limite, mas isso não bastaria.** Ele só para de esperar o job. Em um teste, a consulta cancelada assim continuou no PostgreSQL até o fim. Na publicação, a transação mantém a trava da execução durante esse tempo, e nem o encerramento da execução consegue gravar o motivo.

**A solução.** As transações de importação, cadastro, publicação, `snapshots:rebuild` e limpeza começam com `SET LOCAL statement_timeout` de 60 segundos:

- é menor que os 85 do job;
- não passa dos 60 de espera entre tentativas; portanto, o comando de uma tentativa interrompida já terminou quando a próxima começa;
- vale por comando, e não pela transação inteira. A soma dos comandos continua limitada pelos 85 segundos do worker;
- `INGESTION_STATEMENT_TIMEOUT`, em segundos, só pode diminuir o limite. Os testes usam 1.

O comando cancelado (código 57014) é repetido como as outras falhas passageiras. Se falhar de novo, a execução termina como `failed`, e a versão anterior continua no ar.

## Testes automáticos

Use deputados e empresas inventados.

- [x] CPF mascarado e documento fictício não entram nas tabelas, dão 404 e não têm link.
- [x] Nome mais recente, outros nomes e o limite de 10.
- [x] Liderança e pessoa sem mandato fora do fornecedor.
- [x] Mês parcial fora dos totais e presente nos pagamentos.
- [x] Versão sem fornecedores é substituída na importação seguinte; a segunda resulta em `unchanged`.
- [x] Soma dos deputados igual ao total do fornecedor. Filtro `fornecedor` das despesas com o mesmo valor.
- [x] CNPJ alfanumérico, com pontuação e em minúsculas.
- [x] Busca por nome, estado, sigla de estado e partido; "pt" não acha nomes que só contêm essas letras.
- [x] Siglas na busca: "al", "ali", "sp maria" e sigla de partido em minúsculas.
- [x] Falha no cálculo dos fornecedores mantém a versão anterior, sem linhas parciais.
- [x] A tabela de um ano novo já tem os índices antes de ser anexada.
- [x] Página inicial sem nenhum nome de deputado antes da busca.
- [x] Comparador com 0, 1, 2, 3 e 4 identificadores, repetidos e inexistentes.
- [x] Comparador com quem não exerceu, com 89 dias, com total negativo e com estados iguais e diferentes.
- [x] Metodologia com e sem contato. Sem contato, nenhum prazo aparece.
- [x] Tabela da metodologia igual a `base_quotas`.
- [x] `noindex` em fornecedor e comparador.
- [x] Nenhum link interno dá 404. Nenhuma página, dado do Inertia ou log contém CPF completo, e-mail de deputado ou nome de passageiro.
- [x] Tipo com 10 linhas que some e tipo com 100 que perde 21% rejeitam. Perda de 20%, tipo com 99 linhas que cai para 1 e tipo com 9 que some são publicados, o último com alerta.
- [x] Aceitar a queda de um tipo vale só para o arquivo conferido.
- [x] Execução rejeitada, `snapshots:rebuild` e importação normal, nessa ordem, com a data de "verificados em" certa em cada passo.
- [x] `snapshots:rebuild` sem nada a refazer, com outra execução em andamento e com falha no cálculo.
- [x] Comando lento cancelado na importação, no cadastro e na publicação: a versão anterior continua, nada fica rodando no banco e a execução seguinte publica.

## Conferência no Mac

1. `expenses:import`, `expenses:verify` e `quota:verify`, com **zero** divergência.
2. Capturas das quatro páginas novas em 390 e 1.280 px, nos dois temas, e uma varredura em 320 e 360 px.
3. Menu, busca e comparador só pelo teclado e com o JavaScript desligado.
4. Tempo da publicação, tamanho do banco e tempo de resposta do maior fornecedor.
5. Nenhum erro no console nem aviso de hidratação.

As capturas não vão para o repositório.

### Resultado em 24/12/2026

| Item | Resultado |
|---|---|
| `expenses:verify` | Nenhuma diferença: 246 de 246 meses. De fev/2023 a ago/2026, 657 deputados e R$ 920.350.296,26 |
| `quota:verify` | Zero diferença: 28 limites, 2.944 linhas do cálculo, 2.789 do ranking, 35 das categorias e 500 fornecedores |
| Fornecedores | 44.476 empresas com total, R$ 886.042.888,24 |
| Importação | 75 a 88 segundos, sendo 3 a 4,4 da publicação. Sem mudança: `unchanged` |
| `snapshots:rebuild` | 4,6 segundos com os dados reais. Meses e totais de fornecedores iguais aos da versão anterior |
| Banco | 350 MB antes da fase; 480 MB com três versões compactas; 547 MB no uso normal; 561 MB no pior caso. Aumento máximo de 211 MB, com limite de 220 |
| Maior fornecedor | 20 a 28 ms; 83 ms na primeira visita |
| Links | 900 páginas percorridas, nenhum link quebrado, nenhum CPF completo ou e-mail |
| Largura | Sem rolagem lateral em 320, 360, 390, 900 e 1.280 px |
| Teclado, sem JavaScript e console | Funcionam, sem erro nem aviso de hidratação |

Tempos medidos no próprio Mac. As conferências finais foram feitas na versão criada pelo `snapshots:rebuild`.

### Resultado na nuvem em 24/12/2026

Commit `f859864`.

| Item | Resultado |
|---|---|
| `snapshots:rebuild` | Execução 7, versão 4, em 6 segundos. Repetido, informou que a versão já segue a regra atual |
| `expenses:verify` e `quota:verify` | Código 0, sem nenhuma diferença |
| Maior fornecedor | De 0,14 a 0,25 segundo |
| Início e metodologia | `X-Page-Cache: MISS` na primeira visita e `HIT` na segunda |
| Tamanho do banco | Não medido na nuvem |
| Importação normal | Falta terminar como `unchanged`. Depende de a Câmara corrigir os arquivos. A execução 6, de 24/12, foi rejeitada |

## Pronto quando

- [x] CI verde.
- [x] Os dois comandos de conferência corretos na nuvem.
- [x] Publicação em menos de 60 segundos na nuvem.
- [x] Maior fornecedor em menos de 300 ms na nuvem.
- [x] Todas as páginas ligadas entre si, sem link quebrado.
- [ ] Segunda execução da importação resulta em `unchanged`. Conferido no Mac; na nuvem, depende de a Câmara corrigir os arquivos.

## Pare e me mostre se

- Um total divergir da referência.
- A publicação passar de 60 segundos ou o banco crescer mais de 220 MB, com três versões ou durante a publicação.
- Um texto da metodologia não corresponder ao que o código faz.
- Uma página expuser dado de pessoa física que esta especificação não prevê.

## Falha da Câmara em 24/12/2026

Nesse dia, os quatro CSVs da Câmara vieram sem nenhuma linha dos tipos 998 (passagem aérea, SIGEPA) e 996. A API e a página oficial continuam com esses valores; portanto, a falha é do arquivo, e não uma correção.

- A regra de 2% das linhas rejeitou a importação, e a versão anterior continuou no ar.
- **Não aceitar essa variação** com `--accept-variation` enquanto os tipos não voltarem.
- A regra da tarefa 4.11 passa a dizer quais tipos faltam. O tipo 996 tem 16 linhas em 2026 e 1 em 2025; sozinho, só o de 2026 seria rejeitado.
- **Pendente:** a primeira importação depois que a Câmara corrigir os arquivos. Até lá, "verificados em" fica com a data da última importação aceita.

## Pendências para o lançamento

- **Avisar o responsável quando uma importação for rejeitada.** Hoje o motivo só aparece em `expenses:status` e no log.

- `SITE_OWNER`, `CONTACT_EMAIL` e o prazo de 5 dias úteis.
- Revisão de advogado, agora também sobre as páginas de fornecedor com nome de pessoa.
