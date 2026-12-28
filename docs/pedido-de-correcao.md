# Como tratar um pedido de correção

A Metodologia promete resposta em até **5 dias úteis**, para qualquer pessoa, inclusive o deputado citado. A regra é a mesma para todos.

## 1. Entender o pedido

- Precisamos do link da página, do que está errado e, se houver, do documento que mostra o valor certo. Se faltar algo, pergunte.
- Não peça CPF nem documento pessoal. Se a pessoa mandar mesmo assim, não use, não repasse e apague.
- Não discuta o mandato nem diga se uma despesa é legal. O site só mostra os dados.

## 2. Conferir com a Câmara

1. Abra a página do link e anote o período, o valor e a data da verificação no rodapé.
2. Compare com a página oficial do deputado, no link "Conferir na página da Câmara" do perfil, e com a nota, no link "Ver nota".
3. Lembre as diferenças que são regra, explicadas na Metodologia: mês parcial, crédito de passagem, valor recusado e adicional de cargo.
4. Se a Câmara mudou o dado há pouco, veja em `expenses:status` se a última importação foi publicada ou rejeitada.
5. Para conferir a versão no ar por inteiro, rode `expenses:verify` e `quota:verify`.

## 3. Decidir

| Caso | O que fazer |
|---|---|
| O erro é nosso | Corrigir o código ou a tabela, com um teste que mostre o erro, e publicar uma versão nova |
| O dado está igual ao da Câmara | Manter o valor e indicar quem pode corrigir: a própria Câmara |
| A Câmara já corrigiu | Importar de novo com `expenses:import` |
| A pessoa entendeu diferente | Explicar com o link da Metodologia. Se a dúvida se repetir, melhorar o texto do site |

Nunca altere um valor direto no banco. Nunca apague uma despesa para atender a um pedido.

Se o pedido citar a Justiça, a LGPD ou o direito de resposta, fale com um advogado antes de responder. O prazo continua valendo: avise a pessoa de que o pedido está em análise.

## 4. Responder

Em poucas frases: o que foi conferido, o que foi encontrado, o que mudou e o link da página ou da fonte oficial.

## 5. Registrar

- **No site:** se o erro era nosso, uma linha no "Histórico" da Metodologia, em `resources/methodology.json`, com a data e o que mudou, sem o nome de quem pediu.
- **Fora do repositório:** a data do pedido, o link, a decisão e a data da resposta. Nome, e-mail e mensagens ficam só no e-mail. Nada disso entra no Git.
