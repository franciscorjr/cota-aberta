# Fase 3: perfil e ranking

Complementa `docs/spec.md`. Objetivo: trocar as páginas de teste pelo ranking e pelo perfil com dados reais, no celular e no computador, nos dois temas.

Desenho das telas: https://claude.ai/artifact/MBAwjTCc1moJxidZGGfQdV. Se não conseguir abrir o link, use as descrições e as cores deste documento e avise. Onde houver diferença, vale este documento.

## Fora desta fase

Busca, comparador, página de fornecedor, metodologia e página inicial definitiva (fase 4); compartilhamento (fase 5); aquecimento do HTML e teste de carga (fase 6).

**Nenhum link ou botão pode levar a uma página que não existe.** Buscar, Comparar, Metodologia e Compartilhar só aparecem quando suas fases forem feitas.

## Decisões que mudam a especificação

Atualize `docs/spec.md` no primeiro commit:

1. **Acima de 100%:** o percentual real aparece sempre, sem corte e sem cor de alerta. A ordem segue o percentual, com a mesma regra para todos.
2. **Cargos:** aparecem só no perfil, com nome e datas. Saem do ranking e do cartão, porque alcançariam cerca de dois terços dos deputados.
3. **Texto fixo no topo do ranking:** "Passar de 100% não indica irregularidade. Alguns cargos dão direito a um valor adicional, que não está nesta conta. O gasto também pode passar do limite, e o excedente é descontado da remuneração do deputado."
4. **Rota nova:** `/deputados/{id}-{nome}/despesas`.
5. **Filtro por tipo de despesa:** seis opções no ranking. "Passagens aéreas" soma as de missão oficial, usadas por muito poucos deputados. O perfil continua separando as duas.
6. **Fornecedor sem CNPJ e com CPF mascarado:** somados por documento e nome, como descrito na tarefa 3.7.
7. **Paginação:** 50 deputados por página, com `pagina` na URL.
8. **Chave do HTML:** passa a ser `html:{build}:v{versao}:c{execucao}:{url}`, em que `execucao` é a última que terminou como `published` ou `unchanged`. Assim, a data da última verificação nunca fica velha.
9. **Cargos na seção 4:** a origem é a API e o arquivo de órgãos da Câmara.

## Tarefas

Um commit por tarefa, sem parar entre elas. Nenhuma biblioteca nova está autorizada. Valem as regras de parada das fases anteriores.

### 3.1 Coletar os cargos

Um job novo, `CollectRoles`, entra na cadeia antes de fechar o cadastro. Os cargos fazem parte do conteúdo do cadastro e do seu SHA-256.

| Origem | Usar |
|---|---|
| `/legislaturas/{id}/lideres`, 100 por página | Lideranças |
| `/legislaturas/{id}/mesa` | Suplentes de secretário |
| `/orgaos?codTipoOrgao=2` | Identificadores das comissões permanentes (30 hoje) |
| `https://dadosabertos.camara.leg.br/arquivos/orgaosDeputados/json/orgaosDeputados-L{id}.json` | Presidência e vice-presidência das comissões |

Em 23/12/2026, a lista de lideranças da 57ª tinha 32 páginas, e o arquivo de órgãos tinha 7,8 MB e baixou em 2,4 segundos.

**Cargos que entram** (Ato da Mesa 43/2009, art. 1º, § 1º):

| `titulo` ou `cargo` | Onde |
|---|---|
| `Líder` | Partido, bloco, Maioria, Minoria, Governo ou Oposição |
| `Vice-Líder`, `1º Vice-Líder` | Os mesmos |
| `Representante` | Partido |
| `Presidente`, `1º`, `2º` e `3º Vice-Presidente`, `Vice-Presidente` | Só comissão permanente, reconhecida pelo identificador do órgão, nunca pelo nome |
| `1º` a `4º Suplente de Secretário` | Mesa |

Maioria, Minoria, Governo e Oposição valem na Câmara (`na CD`) e no Congresso (`no CN`).

**Não entram:** presidente de partido ou de bloco, líder administrativo, titulares da Mesa, comissões especiais, subcomissões, CPIs, secretarias e procuradorias. Um título de liderança que não está em nenhuma das duas listas gera alerta e não aparece.

**Juntar repetições:** registros do mesmo cargo no mesmo lugar, com datas que se encostam ou se sobrepõem, viram um só período. O arquivo traz registros idênticos.

**Nova tentativa:** o job guarda o que leu. Se ele rodar de novo, usa o que está guardado e não duplica registros.

**Arquivo da 58ª:** já existe em 24/12/2026, mas quase todo repete o da 57ª, e há datas até 2029. As repetições são juntadas, e só aparecem cargos já iniciados.

**Falhas**

- Falha de conexão ou resposta com erro derruba a coleta.
- Lista vazia da legislatura em curso gera alerta. A das anteriores derruba.
- Cargo de alguém que não está no cadastro é ignorado, com alerta.
- **Não guardar e-mail**, que vem na resposta das lideranças.

```text
deputy_roles   registry_import_id, deputy_id, position, role, body_type, body,
               first_day, last_day (null when open)
```

`role` e `body_type` são códigos fixos em inglês. O texto em português fica na tela. `body_type` existe porque um partido e um bloco podem ter o mesmo nome.

### 3.2 Regras de período

| Valor de `periodo` | Meses |
|---|---|
| `57` | Fev/2023 a jan/2027 |
| `2023` | Fev a dez/2023 |
| `2024`, `2025`, `2026` | Ano inteiro |
| `58` | Fev/2027 a jan/2031 |
| `2027` | Fev a dez/2027. Janeiro só aparece em `57` |
| `2028` em diante | Ano inteiro, na 58ª |

- Totais, média, percentual, posição, categorias e fornecedores usam **só meses consolidados**.
- O gráfico e as despesas mostram também os meses parciais, identificados.
- **Período padrão do ranking:** o ano mais recente com todos os meses consolidados. Hoje é 2025.
- **Período padrão do perfil:** o mais recente desses anos em que o deputado teve exercício. Se não houver, o ano mais recente em que teve exercício, mesmo parcial. A URL sem `periodo` abre esse padrão, e o período escolhido fica visível.
- Os meses disponíveis vêm da data da versão, não do relógio.
- Só aparecem períodos com pelo menos um mês iniciado. Quando houver duas legislaturas, um seletor de legislatura fica acima dos anos. Teste com dados inventados.

### 3.3 Consultas do ranking

Parâmetros de `/ranking`, nesta ordem na URL normalizada. O valor padrão é omitido.

| Parâmetro | Valores | Padrão |
|---|---|---|
| `periodo` | Tabela acima | Ano padrão |
| `ordem` | `percentual`, `total`, `media` | `percentual` |
| `sentido` | `maior`, `menor` | `maior` |
| `uf` | 27 siglas | Todos |
| `partido` | Partidos existentes no período | Todos |
| `despesa` | `passagens`, `divulgacao`, `escritorio`, `veiculos`, `combustiveis`, `outras` | Todas |
| `nome` | De 2 a 60 caracteres, sem espaços repetidos | Vazio |
| `pagina` | 1 até a última | 1 |

- Valor inválido é descartado e vale o padrão.
- **Estado e partido não mudam a posição:** ela é sempre a do país inteiro.
- **O nome também não muda a posição.** Regras na tarefa 3.10.
- **Tipo de despesa muda a posição.** O valor é só o daquele tipo, e o percentual é esse valor dividido pela cota-base inteira. A tela deve dizer isso.
- O partido é o do último dia consolidado do período ou, para quem saiu antes, o do último dia de exercício no período.
- Desempate visual pelo nome, com a mesma posição.
- Os links para o perfil levam o período do ranking sempre que ele for diferente do padrão daquele deputado.
- As posições vêm de `cota_core::ranking`. Não repetir a regra em SQL nem no React.

### 3.4 Conferir com o cálculo de referência

`quota:verify` passa a usar também dois arquivos de `tests/fixtures/`, calculados em Python com os dados de 23/12/2026, até ago/2026:

| Arquivo | Linhas | Conteúdo |
|---|---:|---|
| `reference_ranking.csv` | 2.789 | Por período e deputado do ranking: posição pelo maior e pelo menor percentual, pelo maior total e pela maior média, e a média em centavos |
| `reference_categories.csv` | 35 | Total de cada categoria por período, dos deputados com exercício na 57ª |

Divergência é listada como no cálculo de referência da fase 2. A soma das categorias de um período deve ser igual ao total usado.

### 3.5 Base visual

Fonte Public Sans, já instalada. Cores em variáveis CSS, uma vez só:

| Variável | Claro | Escuro |
|---|---|---|
| `--bg` fundo | `#FFFFFF` | `#17171A` |
| `--card` cartão | `#FFFFFF` | `#1F1C21` |
| `--tx` texto | `#1C1D21` | `#F1F0F2` |
| `--tx2` texto secundário | `#4A4C54` | `#C6C4CA` |
| `--tx3` texto de apoio | `#55575F` | `#ABA9B1` |
| `--line` linhas | `#DCDDE1` | `#3A3A40` |
| `--soft` fundo suave | `#ECECEF` | `#2A2A2F` |
| `--tint` destaque | `#F2EEF2` | `#262028` |
| `--tline` borda do destaque | `#CDBFCD` | `#54475A` |
| `--track` trilho da barra | `#D5CAD5` | `#4A3F4C` |
| `--ac` cor principal | `#5A3558` | `#D9AEDA` |
| `--ac2` barra não selecionada | `#A894A7` | `#80687F` |
| `--inv` rodapé | `#1C1D21` | `#0D0D0F` |
| `--field` borda de campo | `#7A6A79` | `#9A8A9B` |

- Largura máxima de 640 px em telas estreitas e 1.120 px a partir de 900 px, quando entram duas colunas.
- Não usar verde, vermelho ou amarelo para indicar uso.
- **Tema:** o script da seção 10 vai no `<head>`. O HTML guardado serve aos dois temas, então o servidor não sabe qual é o atual. O botão usa o rótulo fixo "Trocar tema" e os dois ícones, com CSS mostrando o certo. Assim o React não encontra diferença ao assumir a página.
- **Cabeçalho:** nome do site, Início, Ranking e o botão de tema.
- **Rodapé:** fonte, data da última verificação, o que não entra na conta e "Site gratuito, sem anúncios. Não é um canal oficial da Câmara."
- **Início provisório:** nome, uma frase e dois botões iguais, "Maior uso" e "Menor uso". Sem nomes de deputados.

### 3.6 Tela do ranking

1. Título e a frase "Compara quanto cada deputado usou. Não avalia a qualidade do mandato."
2. O texto fixo sobre 100%, sempre visível.
3. Período; botões "Maior uso" e "Menor uso", iguais; ordenar por; filtros; limpar filtros.
4. Título do resultado e resumo: "528 deputados comparados. Dados consolidados." Com filtro de nome, estado ou partido: "Mostrando 71 de 528 deputados. A posição é a do país inteiro."
5. Lista com posição, nome com link para o perfil, partido, estado e as três medidas. A medida escolhida tem destaque. Tabela no computador e lista no celular.
6. Páginas anterior e próxima, como links.
7. "Como ler o ranking": por que o percentual, como alguém passa de 100%, quem fica fora.
8. "Usar menos não significa trabalhar melhor. Usar mais não indica irregularidade."

A barra vai de 0% a 100%. Acima disso fica cheia, e o número mostra o valor real. Valor negativo fica com a barra vazia.

"Acima de 100%: entenda por quê" aparece quando o percentual **exibido**, com uma casa, passa de 100,0%.

Filtro sem resultado mostra "Nenhum deputado combina com esses filtros." Com nome, a frase continua: "Confira o nome ou mude os outros filtros."

### 3.7 Tela do perfil

`/deputados/{id}-{nome}?periodo=`

- Nome diferente na URL redireciona com 301 para o certo. Identificador desconhecido, ou pessoa sem exercício em nenhuma legislatura do site, dá 404.
- Mudar o nome na URL não pode criar outra página no cache.

**Conteúdo**

1. Foto, nome, partido e estado, e períodos no cargo.
2. Períodos. Todos os da legislatura em que houve exercício.
3. Percentual em destaque, barra, "Usou X de uma cota-base de Y" e a situação dos dados.
4. "Entenda este número", com a explicação da cota. Com percentual exibido acima de 100,0%, traz também o texto fixo do topo do ranking.
5. **Cargos**, se houver no período: "Cargos que podem aumentar a cota", com nome e datas. Ficam à vista os cinco mais recentes, e os outros em "Ver todos os cargos". Texto: "O percentual não inclui esse adicional. Os dados públicos não mostram quem o recebeu em todos os casos."
6. Total, média por mês no cargo e posição: "214º de 528, do maior para o menor uso", com link para o ranking.
7. Gráfico mês a mês ou, na legislatura, ano a ano. Mês parcial tem barra tracejada; mês negativo desce abaixo da linha; mês sem exercício é identificado. Na legislatura, um ano com meses parciais tem a barra dividida: parte cheia e parte tracejada. Os mesmos valores ficam em uma tabela, dentro de "Ver os valores".
8. Tipos de despesa, com valor e parte do total. Sete categorias; as que têm zero não aparecem. Categoria negativa mostra o valor com sinal e a barra vazia. Se o total for zero ou negativo, a parte do total não aparece.
9. "Quem mais recebeu": cinco fornecedores, somados pelo documento. Vale o nome do lançamento mais recente. Sem link nesta fase.
   - **Documento fictício:** todo documento que começa com doze zeros soma por documento e nome, e a tela mostra "Sem CNPJ informado".
   - **CPF mascarado:** soma por máscara e nome, porque pessoas diferentes podem ter a mesma máscara.
10. Quatro despesas mais recentes e "Ver todas as despesas".
11. Partidos na legislatura, se houver mais de um.
12. "Conferir na página da Câmara": `https://www.camara.leg.br/deputados/{id}`.

**Casos especiais**

| Caso | O que mostrar |
|---|---|
| Menos de 90 dias | Medidas normais. No lugar da posição: "Fora do ranking: ficou N dias no cargo em meses consolidados. O mínimo é 90." |
| Sem mês consolidado | "Ainda não há mês consolidado neste período", o gráfico e as despesas parciais |
| Sem exercício no período, com lançamentos | Total e a explicação "Não ocupou o cargo neste período. Os valores são acertos de períodos anteriores." Sem percentual e sem média |
| Sem exercício no período e sem lançamentos | "Não ocupou o cargo neste período.", com links para os períodos com exercício |
| Sem uso | 0,0% |
| Foto não carrega | Iniciais do nome |

A foto é carregada do endereço da Câmara, com `referrerpolicy="no-referrer"`. O site não guarda cópia.

### 3.8 Página de despesas

`/deputados/{id}-{nome}/despesas`, com `periodo`, `mes`, `despesa` e `pagina`.

- `mes` tem o formato `2025-03`, porque a legislatura repete os meses.
- 50 por página, do mês mais recente para o mais antigo. Dentro do mês, pela data de emissão; sem data, no fim.
- `despesa` usa as sete categorias do perfil: as seis do ranking e `missao-oficial`. Aqui, `passagens` não inclui a missão oficial.
- Cada linha: tipo informado pela Câmara, fornecedor, CNPJ ou CPF mascarado, data, valor e "Ver nota na Câmara". Sem nota: "Sem nota publicada".
- Valor negativo: "Crédito ou estorno, reduz o total".
- Mês parcial é identificado.
- O total do filtro aparece no topo. Sem filtro e só com meses consolidados, ele é igual ao do perfil. Por isso, a página mostra as duas somas: consolidada e parcial.
- O link da nota só é usado se começar com `https://www.camara.leg.br/`.

### 3.9 Cache

- `snapshot:current` guarda a versão e a execução por 5 minutos, e é atualizada no fim da ingestão.
- As somas de cada período ficam em `v{versao}:uses:{periodo}`. A publicação já grava as da legislatura em curso. Se essa gravação falhar, a versão continua publicada e o erro vai para o log.
- Quem só tem exercício em meses não consolidados fica em `v{versao}:newcomers:{periodo}`, usado pelo filtro por nome.
- O ranking com `nome` nunca é guardado.
- O HTML guardado inclui `/`, o perfil e o ranking com **no máximo um** filtro entre estado, partido e despesa. Combinações maiores e a página de despesas são geradas a cada visita, para ninguém encher o banco.
- As linhas vencidas do cache no Postgres são apagadas pelo próprio framework, no máximo uma vez por hora, quando o cache é usado. Não é preciso agendar a limpeza. Nunca use `flush`.
- Partido inexistente, página além da última ou nome trocado nunca criam uma entrada: só é guardada a página cuja URL é a normalizada.
- Sem versão publicada, as páginas mostram "Os dados ainda não foram carregados", com código 503 e sem cache.
- Página de erro e redirecionamento nunca são guardados.

### 3.10 Filtro por nome no ranking

**Servidor**

- `nome` vem depois de `despesa` e antes de `pagina`. Espaços das pontas e repetidos saem. Fora de 2 a 60 caracteres, ou só com símbolos, é descartado.
- A comparação usa a função `plain`, a mesma das URLs: sem acentos, maiúsculas ou pontuação. Todas as palavras digitadas precisam aparecer no nome, inteiras ou em parte, em qualquer ordem.
- É aplicado depois das posições, como o estado e o partido, e combina com todos os outros filtros.
- **Fora do ranking:** até cinco pessoas que o nome achou, com exercício no período e menos de 90 dias consolidados, em ordem alfabética. Respeita estado e partido. Quem só tem exercício em meses ainda não consolidados aparece com 0 dias.

**Tela**

- Campo "Nome do deputado" no topo dos filtros, sempre visível no celular.
- Filtra 300 ms depois da última tecla e troca a URL atual, sem criar entradas no histórico. O foco e a rolagem ficam onde estão. Apagar o texto remove o filtro.
- O campo fica em um formulário GET com os outros filtros. A tecla Enter funciona antes de o JavaScript carregar.
- Trocar período, ordem ou outro filtro mantém o nome. "Limpar filtros" também limpa o nome. Voltar no navegador atualiza o campo.
- Ranking, perfil e despesas sem rolagem horizontal nem texto cortado a partir de 320 px. Até 379 px, no ranking por total ou por média, o valor fica embaixo do nome.
- "Fora do ranking: Fulano ficou N dias no cargo em meses consolidados. O mínimo é 90.", com link para o perfil.

## Formatação

- O servidor envia inteiros: centavos e décimos de ponto percentual, já arredondados em Rust (meio para longe do zero).
- O navegador só formata: `R$ 1.234,56`, `108,3%`, com o sinal `−` nos negativos.
- Datas no horário de Brasília.

## Testes automáticos

Use deputados inventados.

- [x] Cada cargo da lista entra; presidente de partido, líder administrativo, comissão especial e subcomissão não entram.
- [x] Períodos repetidos ou encostados do mesmo cargo viram um.
- [x] Título desconhecido gera alerta, sem bloquear.
- [x] Uma nova tentativa do job de cargos não duplica registros.
- [x] Período padrão, janeiro de 2027 em `57` e as duas legislaturas.
- [x] Período padrão do perfil de quem só exerceu em 2023, só em 2024, só em 2026 e só em meses não consolidados.
- [x] Documento fictício e CPF mascarado nunca juntam fornecedores de nomes diferentes.
- [x] URL normalizada, valor inválido e página além da última.
- [x] Filtro de estado ou partido mantém a posição; o de despesa muda.
- [x] Partido de quem trocou e de quem saiu antes do fim.
- [x] Percentual exibido de 100,0% não mostra o aviso; 100,1% mostra.
- [x] Todos os casos especiais do perfil.
- [x] 301 para o nome certo e 404 para quem não tem mandato, sem guardar no cache.
- [x] Total da página de despesas igual ao do perfil.
- [x] Publicar uma versão troca o HTML. Execução `unchanged` atualiza a data exibida.
- [x] Nenhuma página, dado do Inertia ou log contém CPF completo, e-mail ou nome de passageiro.
- [x] Nenhum link interno das páginas dá 404.
- [x] Nome: acento, maiúscula, ordem das palavras, hífen e apóstrofo.
- [x] Nome: posição igual com e sem o filtro, e combinação com estado, partido, despesa e página.
- [x] Nome: 1 e 61 caracteres descartados, e símbolos ou HTML sem efeito.
- [x] Nome: página fora do cache, e pessoa com 89 dias fora do ranking.
- [x] Perfil acima de 100,0% mostra a explicação; em 100,0%, não.

## Conferência no Mac

1. `expenses:import`, `expenses:verify` e `quota:verify`, com **zero** divergência nos quatro arquivos de referência.
2. Capturas de tela do ranking, do perfil e das despesas, em 390 e 1.280 px, nos dois temas.
3. Um perfil de cada caso especial que existir nos dados reais.
4. Navegação só pelo teclado e contraste mínimo de 4,5:1 nos dois temas.
5. Nenhum erro no console e nenhum aviso de hidratação do React.
6. Tamanho do HTML e tempo de resposta do ranking e do perfil, com e sem cache.

As capturas não vão para o repositório.

### Resultado em 23/12/2026

| Item | Resultado |
|---|---|
| `expenses:verify` | Nenhuma diferença |
| `quota:verify` | Zero diferença nos quatro arquivos: 28 limites, 2.944 linhas do cálculo, 2.789 do ranking e 35 das categorias |
| Importação | Duas seguidas, as duas `unchanged`, em 74 e 67 segundos |
| Job de cargos | 4,8 segundos |
| Ranking | 115 KB, ou 13 KB com gzip. 39 ms sem cache e 5 ms com cache |
| Ranking do mandato | 125 ms sem cache e 6 ms com cache |
| Perfil | 33 KB, ou 6 KB com gzip. 24 ms sem cache e 2 ms com cache |
| Despesas, sem cache | 58 KB, 10 ms |
| Console e hidratação | Nenhum erro ou aviso |
| Largura | Sem rolagem lateral em 320, 390 e 1.280 px |

Tempos medidos no próprio Mac, com o HTML gerado no servidor.

### Resultado na nuvem em 23/12/2026

Commit `0a1632a`.

| Item | Resultado |
|---|---|
| `expenses:verify` e `quota:verify` | Código 0, sem nenhuma diferença |
| Execução 5 | `published` em 76 segundos, versão 3 |
| Ranking e perfil | `X-Page-Cache: MISS` na primeira visita e `HIT` na segunda |

O filtro por nome está no ar no commit `0052771`, conferido na nuvem com nomes reais.

## Pronto quando

- [x] CI verde.
- [x] `expenses:verify` e `quota:verify` corretos na nuvem.
- [x] Ranking, perfil e despesas com dados reais, nos dois temas, no celular e no computador.
- [x] Todo filtro gera um link que abre a mesma tela.
- [x] Segunda visita ao ranking e ao perfil com `X-Page-Cache: HIT`.
- [x] Segunda execução da importação resulta em `unchanged`.

## Pare e me mostre se

- Uma posição ou um total divergir da referência.
- O job de cargos passar de 60 segundos.
- Um texto precisar mudar de sentido para caber na tela.
- A página de um deputado mostrar algo que não esteja nesta especificação.

## Pendências

- **Cargos antes de março de 2026.** O Ato da Mesa 246, de 2/3/2026, mudou parte da lista, e o texto anterior não foi encontrado. O perfil diz que o cargo "pode" aumentar a cota. Confirmar antes do lançamento.
- **Limite de 90 minutos.** Uma execução é considerada parada depois de 90 minutos, e não mais 60. São 13 jobs hoje, ou 49 minutos e 50 segundos no pior caso. Em 2027, com 5 anos e até 1.050 deputados, são 16 jobs, ou 61 minutos e 20 segundos. Cabem 23. Rever se a cadeia passar de 20.
