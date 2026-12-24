# Fase 5: compartilhamento

Complementa `docs/spec.md`. Objetivo: criar uma imagem com o uso da cota de um deputado, que continue correta e clara quando circular sozinha.

O modelo está em `cartao-referencia.zip`: quatro SVGs com dados inventados, as imagens que eles geram e as fontes. Foi testado com o mesmo motor desta fase. Os textos, as cores e as posições dos SVGs são a referência.

## Fora desta fase

Botões próprios de Facebook, X e outras redes, contador de compartilhamentos e qualquer script de terceiros. Cartão de ranking, comparador ou fornecedor. Mapa do site e lançamento (fase 6).

## Decisões que mudam a especificação

Atualize `docs/spec.md` no primeiro commit:

1. **Sem foto.** Foto e número grande juntos lembram cartaz de acusação. Além disso, a imagem não depende do site da Câmara para ser criada.
2. **Sem posição no ranking.** Parte das primeiras posições vem de adicionais de cargo, e o cartão não tem espaço para explicar isso. A posição continua no perfil.
3. **Aviso sempre presente.** Todo cartão traz uma frase contra a leitura errada. Acima de 100%, traz a explicação completa.
4. **Três formatos:** `cartao` (1080 × 1350), para enviar e salvar; `previa` (1200 × 630), para links; e `site` (1200 × 630), para as outras páginas.
5. **Rota:** `/cartoes/{marca}/{id}/{periodo}/{formato}.png` e `/cartoes/{marca}/site.png`, no lugar de `/cartoes/{versao}/{id}/{periodo}.png`.
6. **Uso negativo não tem cartão.** São quatro casos reais, todos em 2024 e com 2 a 8 dias no cargo.
7. **Sem bucket público para cartões.** As imagens não são guardadas.

## Tarefas

Um commit por tarefa, sem parar entre elas. Valem as regras de parada das fases anteriores.

**Biblioteca nova autorizada, só esta:** `resvg` 0.51, com `default-features = false` e `features = ["text"]`. A licença é Apache-2.0 ou MIT. Confira que as dependências dela têm licenças compatíveis e que nada lê fontes do sistema.

### 5.1 Montar o cartão

Um módulo que recebe os dados prontos e devolve o SVG, sem acessar banco nem rede. As regras de texto ficam em `cota-core`.

**Dados**

| Campo | Exemplo |
|---|---|
| Nome | Marina Exemplo |
| Partido e estado, os do período | PEX, Goiás |
| Quando | "Em 2025, usou", "De janeiro a agosto de 2026, usou" ou "De fevereiro de 2023 a agosto de 2026, usou". Com um só mês consolidado, "Em janeiro de 2028, usou" |
| Percentual, igual ao do perfil | 75,4% |
| Estado com preposição | da cota-base de Goiás |
| Valores | R$ 373.600,00 de R$ 495.610,32 |
| Situação | "Dados consolidados." ou "Só meses consolidados." |
| Menos de 90 dias | "Ficou 13 dias no cargo." Vai também na descrição e no texto enviado |
| Data | A mesma do rodapé do site |
| Nome do site e endereço | Nome de `APP_NAME` e domínio de `APP_URL`, sem `https://` |

**Aviso**

| Situação | `cartao` | `previa` |
|---|---|---|
| Até 100,0% exibido | "Usar mais não indica irregularidade. Usar menos não significa trabalhar melhor." | A mesma frase |
| Acima de 100,0% exibido | O texto `OVER_QUOTA`, inteiro | "Passar de 100% não indica irregularidade. Entenda no site." |

**Aparência**

- Sempre no tema claro, com as mesmas cores para todos.
- A barra para em 100% e fica vazia com valor zero.
- Nome em até duas linhas. Se não couber, diminuir a letra até caber. Nunca cortar um nome. O endereço do site também diminui até caber.
- Todo texto externo é escapado antes de entrar no SVG.

**Quando não há cartão:** sem mês consolidado, sem exercício no período, só com acertos de períodos anteriores ou com total negativo. Total zero tem cartão, com 0,0%.

**Textos repetidos.** Toda frase que existir em Rust e em TypeScript tem um teste que exige textos iguais.

### 5.2 Gerar a imagem

- Fontes Public Sans Medium, SemiBold, Bold e ExtraBold, em TTF, embutidas no executável. Ficam em `resources/fonts/`, com o arquivo de licença (SIL OFL 1.1). São carregadas uma vez só.
- A geração usa `spawn_blocking`, com no máximo duas ao mesmo tempo. Quem esperar mais de 5 segundos recebe 503 com `Retry-After`.
- Meta: menos de 300 ms na nuvem e no máximo 300 KB por imagem. O protótipo ficou entre 52 e 145 KB.
- Não guardar imagens no Postgres nem no bucket.

### 5.3 Rotas das imagens

- `{marca}`: 12 caracteres de um SHA-256 do build, da versão, da execução e de `APP_URL`. Muda quando qualquer texto do cartão puder mudar.
- **Marca atual:** 200, com `Cache-Control: public, max-age=31536000, immutable`.
- **Marca antiga ou desconhecida:** 302 para a atual, com `no-store`. O destino nunca é a própria URL pedida. Assim, um link antigo nunca mostra erro nem número velho.
- Identificador, período ou formato inválido, ou período sem cartão: 404, com `no-store`.
- As rotas ficam fora do grupo `web`.
- A resposta não grava cookie, não passa por Inertia e não entra no cache de HTML.
- `Content-Disposition: inline; filename="cota-aberta-{nome}-{periodo}.png"`, só com letras sem acento, números e hífen.

### 5.4 Metadados das páginas

| Página | Imagem | Descrição |
|---|---|---|
| Perfil com cartão | `previa` do período | "Usou 75,4% da cota-base de Goiás em 2025: R$ 373.600,00 de R$ 495.610,32. Dados oficiais da Câmara, verificados em 23/12/2026. Usar mais não indica irregularidade." Acima de 100,0%, a última frase é "Passar de 100% não indica irregularidade." |
| Todas as outras | `site` | A descrição atual |

- `og:title`, `og:description`, `og:url`, `og:site_name`, `og:locale` (`pt_BR`), `og:type` e `twitter:card` com imagem grande.
- `og:image` com endereço completo, largura, altura, tipo e texto alternativo.
- O texto alternativo do cartão traz tudo o que está escrito nele.
- Título neutro: "Marina Exemplo: uso da cota parlamentar em 2025".
- Na legislatura, o período do título é o do perfil: "uso da cota parlamentar de 2023 a 2026".
- `canonical` é o endereço normalizado. `og:url` do perfil sempre leva `periodo`, porque algumas redes usam esse endereço no lugar do link enviado, e o período padrão muda com o tempo.
- Todo endereço completo vem de `APP_URL`, nunca do host da visita. `APP_URL` entra na chave do cache de HTML.
- Os metadados já vêm no HTML inicial, sem JavaScript, também quando ele sai do cache.

### 5.5 Tela de compartilhar

`/deputados/{id}-{nome}/compartilhar?periodo=`, com o mesmo redirecionamento de nome e as mesmas regras de período do perfil.

1. "Voltar ao perfil" e o título "Compartilhar".
2. Períodos.
3. O cartão, com texto alternativo e tamanho reservado, para a página não pular.
4. "O cartão leva sempre o período, a fonte e a data, para continuar claro fora do site."
5. Botões:

| Botão | O que faz |
|---|---|
| Enviar cartão | Abre o menu de compartilhar do aparelho com a imagem, o texto e o link. Se ele não aceitar arquivos, envia o texto e o link |
| Enviar pelo WhatsApp | Link comum para `https://wa.me/?text=`, com o texto e o link. Funciona sem JavaScript |
| Salvar imagem | Link com `download`. Funciona sem JavaScript |
| Copiar link | Copia o endereço e confirma em texto. Sem permissão, mostra o endereço em um campo |

- "Enviar cartão" só aparece quando o navegador tem esse recurso. Cancelar o envio não é erro.
- A imagem é baixada antes do toque, porque o Safari exige que o menu abra logo após o toque.
- **Texto enviado:** "Uso da cota parlamentar de Marina Exemplo em 2025: 75,4% da cota-base de Goiás. Dados da Câmara, verificados em 23/12/2026." e, em outra linha, o link. Acima de 100,0%, acrescentar "Passar de 100% não indica irregularidade." Com menos de 90 dias, acrescentar "Ficou 13 dias no cargo."
- **O link é o do perfil,** e não o desta tela.
- **O link sempre leva `periodo`,** mesmo quando for o padrão. O padrão muda com o tempo, e o link precisa continuar mostrando o que foi compartilhado.
- Sem cartão no período: explicar o motivo e mostrar só "Copiar link". Com total negativo: "Não há cartão para este período, porque os créditos foram maiores que as despesas."
- A tela responde com `noindex` e não entra no cache de HTML.

### 5.6 Botão no perfil

"Compartilhar" ao lado de "Comparar", com o mesmo período. Só aparece quando há cartão.

### 5.7 Cache dos links compartilhados

Hoje, um perfil aberto com o período padrão escrito na URL não é guardado, porque o endereço normalizado é outro. Os links compartilhados são assim. Ajuste para que `?periodo=` válido, mesmo o padrão, seja servido do cache:

- usa uma entrada própria, para o `periodo` continuar na barra de endereços;
- período inválido e nome errado continuam sem criar entrada;
- parâmetros que as redes acrescentam, como `fbclid` e `utm_source`, são ignorados na chave e não aparecem no HTML guardado.

## Testes automáticos

Use deputados inventados.

- [x] Textos de cada tipo de período, situação e aviso.
- [x] 100,0% exibido sem a explicação longa; 100,1% com ela.
- [x] Percentual 0,0% e maior que 100%. Total negativo sem cartão: imagem 404, sem botão no perfil e com a imagem do site.
- [x] Frases iguais em Rust e em TypeScript.
- [x] Nome com 35 caracteres, com `&`, `<`, aspas e acentos. Estado e partido mais longos.
- [x] Nenhum texto passa das margens, medido no resultado do `usvg`.
- [x] A imagem tem o tamanho certo e é um PNG válido.
- [x] Marca atual, antiga e inventada; período sem cartão; identificador e formato inválidos.
- [x] O 302 nunca leva à mesma URL pedida.
- [x] Nenhum cookie na resposta da imagem.
- [x] Metadados no HTML inicial, sem JavaScript, na primeira visita e do cache.
- [x] Perfil com e sem cartão nos metadados. Endereço completo em `og:image`.
- [x] Percentual e valores do cartão, do texto e da descrição iguais aos do perfil.
- [x] Link compartilhado com `periodo`, também no período padrão.
- [x] Segunda visita a um link compartilhado com `HIT`, inclusive com `fbclid`.
- [x] Versão nova muda a marca, e a antiga redireciona.

## Conferência no Mac

1. Gerar `cartao` e `previa` de **todos** os deputados com cartão, em todos os períodos, por um teste ou comando local. Devem ser 2.935 cartões, ou 5.870 imagens. Mostrar quantas saíram, o tempo total, a maior imagem e se algum texto passou da margem.
2. Imagens de: nome mais longo, maior percentual, 0,0%, menos de 90 dias e legislatura inteira.
3. Capturas da tela de compartilhar em 390 e 1.280 px, nos dois temas, e varredura em 320 px.
4. Botões com teclado e com o JavaScript desligado.
5. `expenses:verify` e `quota:verify` sem divergência.
6. Memória do processo antes e depois de 200 imagens, e aumento no tamanho do executável.

As imagens e capturas não vão para o repositório.

## Pronto quando

- [x] CI verde. O job Rust não passa do dobro do tempo de antes da `resvg`.
- [x] Imagem em menos de 300 ms na nuvem.
- [x] Prévia correta no WhatsApp, com imagem, título e descrição.
- [x] Enviar, salvar e copiar funcionam em um iPhone.
- [x] Um link com marca antiga abre a imagem atual.

## Pare e me mostre se

- A biblioteca `resvg` trouxer uma licença incompatível ou não compilar no CI.
- Algum nome real não couber em duas linhas com letra legível.
- O cartão mostrar um número diferente do perfil.
- Um texto precisar mudar para caber.
- O job Rust do CI passar do dobro do tempo.

## Pendências para o lançamento

- **Só divulgar os cartões depois do domínio definitivo.** Cada imagem mostra o endereço do site, e hoje ele é provisório. Até lá, testar só em conversas privadas.

## Resultados da conferência no Mac (24/12/2026)

Com a versão local 12, em um Mac M2 e na compilação final.

| Conferência | Resultado |
|---|---|
| Cartões | 2.935: 566 em 2023, 576 em 2024, 578 em 2025, 568 em 2026 e 647 na legislatura |
| Imagens | 5.870 |
| Textos fora da margem | Nenhum |
| Letras que faltam na fonte | Nenhuma |
| Cartões com número diferente do perfil | Nenhum |
| Nomes que precisaram de letra menor que a do modelo | Nenhum. No `cartao`, 34 ocupam duas linhas; na `previa`, 4 |
| Total negativo | 4 casos, todos em 2024, sem cartão |
| Tempo só de gerar as imagens | 70 s, uma de cada vez: 14,6 ms por `cartao` e 9,3 ms por `previa`. A mais lenta levou 64 ms |
| Tempo total, com a comparação com o perfil | 97 s |
| Maior imagem | 118 KB |
| 200 imagens pedidas ao servidor, uma por vez | 2,8 s. Média de 14 ms e máximo de 21 ms |
| 200 pedidos, 50 ao mesmo tempo | Todos com 200. O mais lento levou 275 ms |
| Memória do servidor | 24 MB ao iniciar e 82 MB depois de 200 imagens. Para de crescer perto de 116 MB, com 1.600 imagens, e cai para 62 MB depois de 30 s parado |
| Executável | De 58,1 MB para 62,0 MB |
| Tela de compartilhar | Sem rolagem horizontal em 320, 390 e 1.280 px, nos dois temas |
| Teclado | Todos os botões recebem foco visível, na ordem da tela |
| Sem JavaScript | WhatsApp e salvar aparecem como links comuns, e o endereço aparece em um campo |
| `expenses:verify` e `quota:verify` | Sem divergência |

O menu de envio foi testado com uma simulação do navegador: com imagem, sem suporte a arquivos, cancelado e com erro. O envio real foi conferido depois, em um iPhone.

## Resultado na nuvem em 24/12/2026

Commit `a9f107f`.

| Conferência | Resultado |
|---|---|
| Tempo do job Rust no CI | De 6 min 1 s, antes da `resvg`, para 7 min 31 s |
| Tempo das imagens | Entre 0,08 e 0,28 s |
| Marca antiga | 302 para a imagem atual |
| Metadados | Certos, também quando a página sai do cache e com `fbclid` |
| `APP_URL` | Certo |
| `expenses:verify` e `quota:verify` | Sem diferença |

**Conferido em uso real:** o envio por um iPhone e a prévia no WhatsApp, sem problemas.

**Fase 5 concluída em 24/12/2026.** Continua valendo a pendência para o lançamento: só divulgar os cartões depois do domínio definitivo.
