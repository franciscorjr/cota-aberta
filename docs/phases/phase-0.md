# Fase 0: base e riscos

Complementa `docs/spec.md`. Objetivo: provar os dois riscos técnicos antes de construir o resto.

1. O Laravel Cloud consegue baixar os arquivos da Câmara dentro do limite de 90 segundos.
2. O HTML do SSR pode ser guardado, sem sessão e sem quebrar a navegação do Inertia.

Todos os dados de deputados nesta fase são **fictícios**, com um aviso visível na página.

## Fora desta fase

Banco de despesas, importação, cálculo da cota, desenho final, tema escuro, bucket e domínio.

## Tarefas

Uma tarefa por commit. A aprovação de 23/12/2026 vale para este documento e para as tarefas de 0.1 a 0.5, sem parar entre elas. O push e o deploy precisam de aprovação própria.

Pare e pergunte se:

- uma verificação falhar;
- for preciso sair da especificação;
- surgir uma dependência que não estava no plano.

### 0.1 Limpar o modelo

- Remover `inspire` e seu agendamento. Ele roda de hora em hora e acordaria o ambiente 24 vezes por dia.
- Remover autenticação, `User`, canais, rota `/api/version`, CORS, `example_middleware` e a página `Welcome`.
- Remover as migrações de usuários e de sessões. Manter as de cache e filas.
- Trocar `APP_NAME` para `Cota Aberta`, `APP_LOCALE` para `pt_BR` e o `lang` do HTML para `pt-BR`.
- Tirar a fonte externa (`fonts.bunny.net`). Usar Public Sans servida pelo próprio site, para não enviar o IP do visitante a terceiros.
- No CI: usar `--workspace` no Clippy e nos testes, e `npm run build:ssr` no lugar de `npm run build`.

### 0.2 Site sem sessão

- Remover `StartSession`, `EncryptCookies` e `PreventRequestForgery` do grupo `web`.
- Remover de `HandleInertiaRequests` a prop que lê a sessão.
- Nenhuma rota aceita `POST`, `PUT`, `PATCH` ou `DELETE`. Se um formulário surgir no futuro, a proteção contra CSRF volta junto com ele.

### 0.3 Páginas de teste

- `/`: título e link para o ranking.
- `/ranking?periodo=2025&sentido=maior`: 12 deputados fictícios. Aceita `periodo` 2025 ou 2026 e `sentido` maior ou menor. Valor inválido usa o padrão.
- Os links entre páginas e filtros usam `Link` do Inertia.

### 0.4 Cache do HTML

O Inertia monta a página **depois** dos middlewares da rota. Por isso, o cache precisa envolver `HandleInertiaRequests`: ele é o primeiro do grupo `web`, não um middleware de rota.

```rust
// The page cache must wrap Inertia, which renders after route middleware.
middleware.web(|web| {
    web.prepend(page_cache)
        .append(inertia::middleware(HandleInertiaRequests));
});
```

Regras, na ordem:

1. Só `GET` nas rotas públicas de uma lista explícita. O resto passa direto.
2. Requisição com `X-Inertia` passa direto, sem ler nem gravar.
3. A chave é `html:{build}:v0:{caminho}?{parametros}`. `{build}` é um hash que combina o manifesto do Vite, o executável, `resources/views/app.html`, `bootstrap/ssr/app.js`, `APP_NAME` e `APP_LOCALE`, calculado uma vez, na inicialização. Só o manifesto não basta: um deploy que mudasse apenas o Rust ou o `app.html` serviria HTML antigo por até 1 dia. Os parâmetros são validados, com ordem fixa e padrões preenchidos. Desconhecidos são descartados.
4. Achou: responde com o HTML guardado.
5. Não achou: usa uma trava por chave, para gerar a página uma vez só. Se a trava demorar, gera sem gravar.
6. Só grava se o status for 200, o tipo for HTML, não houver `Set-Cookie` e a página tiver sido renderizada pelo SSR.
7. Validade de 1 dia.
8. Se o cache falhar, a página é gerada normalmente e o erro vai para o log.

O Inertia grava a URL da visita dentro do HTML. Use `resolve_url_using` com a mesma URL normalizada da chave, para que um visitante nunca receba os parâmetros de outro. Por isso, a barra de endereço pode passar a mostrar a URL completa.

Para saber se houve SSR, use `RootPage::ssr()` no `root_view` e marque o HTML. Não deduza pelo tamanho.

Toda resposta HTML dessas rotas envia:

- `Cache-Control: private, no-cache`
- `Vary: X-Inertia`
- `X-Page-Cache: HIT`, `MISS` ou `BYPASS`. `BYPASS` é a página gerada sem gravar porque a trava demorou ou o cache falhou.

### 0.5 Teste de download

- Comando `chamber:probe {ano}`, que só coloca um job na fila.
- O job baixa o arquivo oficial, calcula o SHA-256 do ZIP e o do CSV e **descarta o conteúdo**. Nada do conteúdo é gravado em disco, banco ou log.
- Baixar em fluxo. No cliente HTTP, o `timeout` de um download em fluxo vale por bloco, não pelo total. Por isso, o job limita o download inteiro a 80 segundos. O job usa `timeout = 85.seconds()` e `tries = 1`.
- Descompactar em fluxo, direto para o cálculo do hash, sem guardar o CSV inteiro na memória.
- Abortar se o ZIP passar de 50 MB, se o CSV passar de 300 MB ou se o ZIP não tiver exatamente um CSV.
- Registrar no log: status, tipo do conteúdo, bytes e SHA-256 do ZIP e do CSV, tempo e pico de memória. O pico é o do processo, lido no Linux; em outros sistemas, aparece como indisponível.
- O endereço fica em uma constante: `https://www.camara.leg.br/cotas/Ano-{ano}.csv.zip`, confirmado na página de Dados Abertos em 23/12/2026. **O arquivo vem compactado**; o `.csv` puro responde 404. A fase 1 vai precisar disso.
- Aceitar só anos de 2023 a 2027.

### 0.6 Primeiro deploy

Feito pelo MCP do Laravel Cloud, depois de aprovados os recursos abaixo.

| Recurso | Configuração |
|---|---|
| Aplicação | us-east-1, Flex 1 GB, 1 réplica, scale to zero, SSR ligado |
| Postgres | Serverless 19, 0,25 CU fixo, hiberna após 5 minutos, 1 dia de retenção |
| Fila | Gerenciada, Flex 512 MiB, 0 a 1 worker |
| Agendador | Desligado nesta fase |

Build: `npm ci`, `npm run build:ssr` e `cargo build --release`. Deploy: `cota-aberta migrate --force`.

## Testes automáticos

- [x] Primeira visita é `MISS` e a segunda é `HIT`, com o mesmo HTML. Use um SSR simulado.
- [x] Com SSR desligado, a segunda visita continua `MISS`.
- [x] `X-Inertia` recebe JSON, mesmo com o HTML já guardado, e nunca altera o cache.
- [x] `?sentido=maior&periodo=2025`, `?periodo=2025&sentido=maior` e `/ranking` usam a mesma chave.
- [x] `?utm_source=x` não cria outra entrada.
- [x] Depois de `/ranking?utm_source=x`, o HTML de `/ranking` não contém `utm_source`.
- [x] Mudar o manifesto, o executável, o `app.html`, o `bootstrap/ssr/app.js`, o `APP_NAME` ou o `APP_LOCALE` muda a chave.
- [x] 2025 e 2026 nunca trocam de conteúdo.
- [x] Nenhuma resposta tem `Set-Cookie`.
- [x] Página 404 e erro 500 não são guardados.
- [x] O job lida com 200, 403, 404 e tempo esgotado, usando o cliente HTTP falso.
- [x] O job recusa ZIP ou CSV acima do limite e ZIP sem exatamente um CSV.

## Conferência na nuvem

```bash
# Keep the real address out of the repository
read -r SITE

# Expected: MISS, then HIT
curl -sD - -o /dev/null "$SITE/ranking?periodo=2025&sentido=maior" | grep -iE 'x-page-cache|set-cookie|cache-control|x-robots-tag'
curl -sD - -o /dev/null "$SITE/ranking?periodo=2025&sentido=maior" | grep -iE 'x-page-cache|set-cookie|cache-control|x-robots-tag'

# The names must be in the HTML before any JavaScript runs
curl -s "$SITE/ranking?periodo=2025&sentido=maior" | grep -c 'Exemplo'
```

No navegador: ir do início ao ranking, trocar os filtros, usar o botão voltar e recarregar. Nenhuma tela pode mostrar JSON, ficar vazia ou abrir uma janela de erro.

## Pronto quando

- [x] CI verde.
- [x] `HIT` na segunda visita na nuvem, sem `Set-Cookie` e com `noindex`. A aplicação não grava cookies, mas a rede do Laravel Cloud adiciona o cookie `__cf_bm`.
- [x] Navegação do Inertia sem erros depois de o cache estar cheio.
- [x] O download dos quatro anos funciona na nuvem, com tempo e memória registrados aqui.
- [x] Os quatro SHA-256 dos CSV foram comparados com os da especificação. Diferença é esperada se a Câmara atualizou o arquivo.

## Pare e me mostre se

- A Câmara bloquear o download a partir da nuvem.
- Um arquivo levar mais de 60 segundos, porque faltaria tempo para gravar os dados na fase 1.
- O cache não puder envolver o Inertia como descrito em 0.4.
- Alguma solução exigir sessão, cookie ou outro serviço pago.

## Resultados

Medidos no Laravel Cloud.

| Ano | Status | Formato | Bytes | Tempo | Memória |
|---|---|---|---:|---:|---:|
| 2023 | 200 | application/zip | 7.888.956 | 2.264 ms | 63.124 kB |
| 2024 | 200 | application/zip | 8.154.507 | 612 ms | 83.744 kB |
| 2025 | 200 | application/zip | 8.540.375 | 610 ms | 83.496 kB |
| 2026 | 200 | application/zip | 7.412.748 | 582 ms | 93.364 kB |

- Os bytes são os do ZIP.
- Os quatro CSV são idênticos aos da especificação.
- A memória é o pico do processo, que atendeu os quatro jobs em sequência. Por isso, não é o consumo isolado de cada ano.
