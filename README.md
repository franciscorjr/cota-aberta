# Cota Aberta

Site gratuito e sem anúncios que vai mostrar quanto cada deputado federal usou da cota parlamentar (CEAP), só com dados oficiais da Câmara dos Deputados e as mesmas regras para todos.

> **Projeto independente.** O Cota Aberta não é um canal oficial da Câmara dos Deputados e não tem vínculo com ela.

> **Em desenvolvimento.** O site ainda não está pronto para uso. O nome é provisório.

As regras e o plano do projeto estão em [`docs/spec.md`](docs/spec.md).

## Como rodar localmente

Você precisa de:

- Rust 1.99 ou mais recente
- Node.js 22.18+, 24.11+ ou 26+
- Docker com Docker Compose, e a porta 5432 livre

Na primeira vez:

```sh
cp .env.example .env
npm ci
docker compose up -d --wait
cargo run -- key:generate
cargo run -- migrate
```

Para iniciar o servidor, a fila e o Vite:

```sh
npm run dev
```

Abra <http://localhost:8000>.

Para rodar os testes, com o banco ligado:

```sh
cargo test --workspace
```

## Licença

Distribuído sob a [licença MIT](LICENSE.md).
