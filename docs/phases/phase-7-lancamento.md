# Fase 7.2: lançamento

Último lote antes de abrir o site. Começa depois que `phase-7-nome.md` estiver publicado. Complementa `docs/spec.md`.

Não entram aqui, porque são configuração feita depois: ligar o domínio, HSTS, plano, réplicas e `ASK_MODE=on`.

---

# 1. Virada de 2027

**É o item mais importante.** Em 1º de fevereiro de 2027, começa a 58ª legislatura, e o Ato da Mesa 281/2026 corrige a cota pela inflação. Os valores ainda não existem: dependem do IPCA de dezembro, previsto para 12/1/2027. Hoje, a segunda tabela de `base_quotas` está sem `valid_until`. O site usaria os valores de 2026 em fevereiro de 2027 e publicaria percentuais errados, sem aviso.

1. Uma migração nova fecha a tabela atual em **31/1/2027**. Não altere a migração antiga.
2. Um mês com deputado em exercício e sem tabela não pode parar tudo, como faria hoje com `NoBaseQuota`. O cálculo **para no último mês com tabela**: os meses seguintes ficam fora da versão publicada, e os anteriores continuam sendo atualizados.
3. Enquanto houver meses de fora por isso, o rodapé de dados e a Metodologia dizem: "Os dados a partir de fevereiro de 2027 aparecem quando a Câmara publicar os novos valores da cota." O mês vem do cálculo, não de um texto fixo.
4. Um alerta novo, `MissingBaseQuota`, com o primeiro mês sem tabela.
5. A tabela nova entrará por migração, com a fonte oficial em um comentário. Deixe o passo a passo em `docs/`, com os testes que precisam ser atualizados.
6. Um mês de outro período sem tabela, como 2024, continua sendo erro que bloqueia. A tolerância vale só para o fim da série.

Teste com o relógio em 1º/1, 31/1, 1º/2, 28/2, 1º/3 e 29/5/2027, com e sem a tabela nova:

- importação diária sem o arquivo de 2027 em janeiro, e com ele;
- período padrão das telas, do chat e do MCP;
- `58` e `2027` sem nenhum mês consolidado;
- ranking, comparador, cartões e "mandato" continuam certos;
- nada mostra valor de 2027 com tabela de 2026.

Para o que `phase-2.md` já lista como bloqueio na virada (lista vazia da 58ª depois de fevereiro, deputado sem estado e arquivo de 2027 inexistente), mantenha o bloqueio. A versão anterior continua no ar, e o aviso do item 2 chega por e-mail.

# 2. Avisos por e-mail

Hoje, uma importação rejeitada só aparece no log. Com o site aberto, o responsável precisa saber.

- Enviar para `ALERT_EMAIL` quando: a importação do dia falhar ou for rejeitada; terminar com um alerta que não existia na execução anterior; ou não houver execução concluída nas últimas 30 horas.
- Só repetir o mesmo problema depois de 24 horas. Avisar uma vez quando voltar ao normal.
- Conteúdo: número da execução, etapa, ano, motivo e o comando para ver os detalhes. **Nunca** conteúdo de linha, nome, documento, chave ou endereço de conexão.
- Falha no envio não pode derrubar nem marcar como falha a importação.
- Use o recurso de e-mail do próprio framework, com `resend`. Sem biblioteca nova. O padrão é `MAIL_MAILER=log`, e sem `ALERT_EMAIL` nada é enviado.
- `alerts:test` envia um e-mail de teste.

A verificação das 30 horas é uma tarefa agendada, uma vez por dia, em horário diferente da importação.

# 3. Deputado que sumiu da lista

Hoje isso bloqueia a publicação, sem saída. Crie `registry:accept-missing <id> --reason="..."`:

- só aceita quem causou a última rejeição;
- mostra a pessoa, os dias de exercício conhecidos e o total de despesas, e pede confirmação;
- mantém os dados já conhecidos da pessoa. **Nunca apaga;**
- guarda data e motivo;
- vale para essa pessoa até ela voltar à lista.

# 4. Limite do MCP para quem usa o Claude

Os pedidos dos conectores saem dos servidores da Anthropic, então muitas pessoas dividem o mesmo endereço e o mesmo limite.

- `MCP_SHARED_NETWORKS`: redes com limite próprio. Padrão: `160.79.104.0/21,153.61.216.0/21`. Fonte: https://platform.claude.com/docs/en/api/ip-addresses
- Para essas redes, somadas: 600 por minuto e 20.000 por dia, em contagem separada.
- Todos os outros continuam com 60 por minuto e 1.000 por dia.
- Um cabeçalho falso não pode colocar ninguém nessas redes. Use o mesmo endereço confiável que o limite atual já usa.
- Valor inválido na variável impede o início, com erro claro.

# 5. Contato e correções

`SITE_OWNER` e `CONTACT_EMAIL` já existem. Os valores ficam só nas variáveis de ambiente, nunca no repositório.

- Em "Correções", na Metodologia: responsável, e-mail, **resposta em até 5 dias úteis** e o que enviar (link da página, o que está errado e, se houver, o documento que mostra o valor certo).
- O link de e-mail já abre com o assunto "Correção no Linceu Parlamentar".
- Diga que o site não pede CPF nem documento pessoal para receber uma correção.
- No rodapé: "Responsável: {nome}" e "Pedir uma correção".
- `docs/` ganha o roteiro para tratar um pedido: conferir com a Câmara, responder e registrar.

# 6. Página "Conectar uma IA"

`/conectar-ia`, com link no rodapé e na Metodologia. Siga `DESIGN.md` e os componentes atuais.

1. O que é: perguntar sobre a cota no assistente de IA que a pessoa já usa.
2. O endereço, `{APP_URL}/mcp`, com botão de copiar. Sem cadastro e sem senha.
3. No Claude: adicionar um conector personalizado e colar o endereço, com link para https://claude.com/docs/connectors/custom/add-unlisted. Não descreva cada botão, porque as telas mudam. Para outros programas: "Funciona em programas que aceitam servidores MCP remotos."
4. Três perguntas de exemplo, sem nome de deputado.
5. Dois avisos: a resposta é escrita pela IA da pessoa e pode ter erro, então confira no link que ela traz; e o site não recebe a conversa, só as consultas.
6. Não mostrar com `MCP_ENABLED=false`.

# 7. Buscadores e endereço oficial

- `sitemap.xml` com Início, Ranking, Metodologia, "Conectar uma IA" e o perfil de cada deputado, sempre com `APP_URL`. "Perguntar" só com `ASK_MODE=on`. Sem fornecedores, comparações, despesas nem filtros.
- `robots.txt` passa a indicar o mapa. Ele vem de uma rota, por causa de `APP_URL`.
- `/perguntar` perde o `noindex` só com `ASK_MODE=on`.
- Fornecedores e comparações continuam com `noindex`.
- `REDIRECT_TO_APP_URL`, padrão `false`. Ligada, uma página aberta em outro endereço vai para o mesmo caminho em `APP_URL`, com 301. Vale só para GET e HEAD. `/mcp` responde nos dois endereços, para não quebrar conectores. Um `Host` inventado nunca pode escolher o destino. Confira que a verificação de saúde da hospedagem continua funcionando.
- `.well-known/security.txt` com o contato, gerado das variáveis, só se houver e-mail.

# 8. Preparar para muitos acessos

Sem mudar o plano. Meça no Mac, com o executável de produção e uma ferramenta instalada só na sua máquina, fora do projeto:

- Início, Ranking, Perfil, Despesas, Comparador, um cartão e o MCP;
- 50, 200 e 500 conexões ao mesmo tempo, por 30 segundos, com o cache frio e quente;
- pedidos por segundo, mediana, 95% e 99%, erros, memória e conexões do banco.

Mostre a tabela e o primeiro gargalo. Corrija só o que for simples e seguro. O resto, me explique antes.

---

# Regras

- Continuam valendo todas as regras de dados pessoais, imparcialidade e segurança da especificação.
- Nenhuma biblioteca nova. Comentários do código em inglês. Não altere `tests/fixtures` para passar.
- Rotas e parâmetros novos entram em `tests/hostile_input.rs`.
- `expenses:verify`, `quota:verify` e as respostas do MCP continuam idênticos.
- Atualize a seção 15 de `docs/spec.md`: risque o que foi resolvido.

# Ordem

Um commit por item, de 1 a 8. Pare depois do **item 1** e me mostre o resultado dos testes de datas. Depois da minha aprovação, siga até o fim, sem push.

# Relatório final

Resultado dos testes, capturas das telas novas em 390 e 1.280 px nos dois temas, tabela de carga, variáveis novas com os valores padrão, tempo do CI estimado e pendências.
