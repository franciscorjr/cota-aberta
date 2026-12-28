# Como incluir uma nova tabela da cota

A cota-base muda quando a Câmara publica novos valores. A tabela atual vale até 31/1/2027. Enquanto a nova não entra, o site mostra os dados até janeiro de 2027, avisa no rodapé e na Metodologia, e cada execução traz o alerta `MissingBaseQuota`.

## Antes

1. Use só uma fonte oficial: o ato publicado ou a página da Câmara com os valores por estado. Nunca calcule os valores pela inflação.
2. Confira os 27 estados e o primeiro mês em que os valores valem. O site só aceita tabelas que começam no dia 1º e terminam no último dia de um mês.

## No código

1. Crie uma migração, por exemplo `database/migrations/2027_02_10_000001_add_the_base_quotas_of_2027.rs`. Não altere as antigas. Copie a forma de `2026_12_23_000003_create_base_quotas_table.rs`:
   - um comentário com o endereço da fonte oficial e a data da consulta;
   - os 27 estados, com os valores em centavos;
   - `valid_from` com o primeiro dia, como `2027-02-01`, e `valid_until` vazio, ou com o último dia, se ele já for conhecido.
2. Se os valores valerem a partir de outro mês, não deixe um intervalo sem tabela: ele impede a publicação.
3. Em `docs/spec.md`, seção 6, acrescente a coluna com os valores, escreva o fim da coluna anterior e risque a pendência da seção 15.
4. Em `resources/methodology.json`, acrescente uma linha ao histórico.

## Testes que precisam mudar

| Arquivo | O que muda |
|---|---|
| `tests/base_quotas.rs` | A leitura da tabela da especificação passa a ter três colunas, e a lista de datas ganha a nova |
| `tests/methodology.rs` | `quotas.columns` ganha a nova coluna, e o exemplo de Goiás, o novo valor |
| `tests/quota_table_turnover.rs` | `add_table_of_2027` sai, porque a migração já inclui a tabela. O teste sem ela passa a apagar as linhas de 2027 antes de começar. Troque `SP_2027` pelo valor oficial |
| `tests/turnover.rs` | `cover_february` sai |

Rode também `cargo test --workspace`, porque a página inicial mostra o menor e o maior valor.

## Depois de publicar

1. A execução diária seguinte inclui os meses que faltavam. Para não esperar, rode `expenses:import`.
2. Confira com `expenses:status`: o alerta `MissingBaseQuota` não aparece mais.
3. Rode `expenses:verify` e `quota:verify`.
4. Abra o Início, a Metodologia e o perfil de um deputado, e compare a cota-base com a fonte oficial.
