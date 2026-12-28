# Medição de carga

Feita em 28/12/2026, em um Mac com 8 núcleos e 16 GB, com o executável de produção, a geração de páginas em Node e uma cópia do banco no Docker. Cada linha durou 30 segundos. O gerador de carga (`oha`, e um script para o MCP, com um endereço de visitante sorteado por pedido) rodou na mesma máquina.

**Os números servem para comparar as páginas entre si, não para prever a nuvem.** Lá o processador e o banco são menores.

- **Frio:** o cache é esvaziado antes de começar, e se enche durante os 30 segundos.
- **Quente:** todas as páginas já foram abertas uma vez.
- Ranking usa 20 endereços; Perfil, todos os deputados; Despesas, 300; Comparador, 200 pares; Cartão, 200 imagens; e o MCP, cinco consultas diferentes.

| Página | Conexões | Cache | Pedidos/s | Mediana | 95% | 99% | Memória do site |
|---|---|---|---|---|---|---|---|
| Início | 50 | frio | 4.968 | 9 ms | 14 ms | 20 ms | 259 MB |
| Início | 50 | quente | 5.048 | 9 ms | 14 ms | 21 ms | 170 MB |
| Início | 200 | frio | 5.009 | 37 ms | 47 ms | 55 ms | 88 MB |
| Início | 200 | quente | 4.911 | 39 ms | 52 ms | 67 ms | 84 MB |
| Início | 500 | frio | 5.044 | 93 ms | 107 ms | 130 ms | 110 MB |
| Início | 500 | quente | 5.278 | 93 ms | 109 ms | 118 ms | 111 MB |
| Ranking | 50 | frio | 1.710 | 29 ms | 35 ms | 41 ms | 195 MB |
| Ranking | 50 | quente | 1.717 | 29 ms | 36 ms | 42 ms | 210 MB |
| Ranking | 200 | frio | 1.707 | 112 ms | 132 ms | 147 ms | 240 MB |
| Ranking | 200 | quente | 1.680 | 116 ms | 142 ms | 165 ms | 239 MB |
| Ranking | 500 | frio | 1.666 | 287 ms | 325 ms | 578 ms | 253 MB |
| Ranking | 500 | quente | 1.707 | 291 ms | 324 ms | 338 ms | 242 MB |
| Perfil | 50 | frio | 2.917 | 16 ms | 20 ms | 30 ms | 270 MB |
| Perfil | 50 | quente | 3.075 | 16 ms | 20 ms | 23 ms | 250 MB |
| Perfil | 200 | frio | 2.784 | 63 ms | 77 ms | 372 ms | 301 MB |
| Perfil | 200 | quente | 3.060 | 64 ms | 75 ms | 84 ms | 278 MB |
| Perfil | 500 | frio | 2.569 | 158 ms | 180 ms | 1.004 ms | 371 MB |
| Perfil | 500 | quente | 3.034 | 163 ms | 184 ms | 195 ms | 367 MB |
| Despesas | 50 | frio | 883 | 54 ms | 93 ms | 106 ms | 315 MB |
| Despesas | 50 | quente | 897 | 53 ms | 91 ms | 104 ms | 281 MB |
| Despesas | 200 | frio | 811 | 203 ms | 230 ms | 5.006 ms | 285 MB |
| Despesas | 200 | quente | 791 | 239 ms | 309 ms | 583 ms | 344 MB |
| Despesas | 500 | frio | 831 | 598 ms | 662 ms | 1.059 ms | 357 MB |
| Despesas | 500 | quente | 816 | 588 ms | 763 ms | 1.075 ms | 413 MB |
| Comparador | 50 | frio | 785 | 59 ms | 78 ms | 107 ms | 410 MB |
| Comparador | 50 | quente | 827 | 59 ms | 75 ms | 87 ms | 305 MB |
| Comparador | 200 | frio | 777 | 230 ms | 260 ms | 279 ms | 382 MB |
| Comparador | 200 | quente | 863 | 229 ms | 263 ms | 274 ms | 381 MB |
| Comparador | 500 | frio | 665 | 577 ms | 667 ms | 7.773 ms | 495 MB |
| Comparador | 500 | quente | 762 | 647 ms | 783 ms | 1.439 ms | 409 MB |
| Cartão | 50 | frio | 204 | 241 ms | 274 ms | 313 ms | 364 MB |
| Cartão | 50 | quente | 201 | 240 ms | 296 ms | 399 ms | 218 MB |
| Cartão | 200 | frio | 209 | 960 ms | 1.070 ms | 1.162 ms | 106 MB |
| Cartão | 200 | quente | 217 | 946 ms | 978 ms | 1.005 ms | 129 MB |
| Cartão | 500 | frio | 226 | 2.365 ms | 2.383 ms | 2.396 ms | 153 MB |
| Cartão | 500 | quente | 226 | 2.364 ms | 2.406 ms | 2.426 ms | 166 MB |
| MCP | 50 | frio | 690 | 58 ms | 111 ms | 126 ms | 259 MB |
| MCP | 50 | quente | 712 | 58 ms | 108 ms | 121 ms | 260 MB |
| MCP | 200 | frio | 675 | 222 ms | 421 ms | 1.179 ms | 294 MB |
| MCP | 200 | quente | 720 | 223 ms | 422 ms | 452 ms | 271 MB |
| MCP | 500 | frio | 607 | 565 ms | 1.047 ms | 5.427 ms | 384 MB |
| MCP | 500 | quente | 717 | 563 ms | 1.033 ms | 1.073 ms | 344 MB |

- **Erros:** nenhuma resposta de erro em nenhuma linha. Uma página de Despesas foi montada no navegador, porque o Node demorou a responder.
- **Conexões do banco:** 10, o limite do site.
- **Memória do Node:** até 212 MB.

## O que limita primeiro

1. **Início, Ranking e Perfil:** a leitura do cache, que fica no PostgreSQL. Cada visita lê a versão no ar e o HTML pronto, de 19 a 150 KB. Sem tocar no banco, o mesmo executável responde mais de 130 mil pedidos por segundo. Aumentar de 10 para 30 conexões não trouxe ganho claro: Início subiu 14%, e as outras ficaram iguais ou piores.
2. **Despesas e Comparador:** o Node, que gera cada página em um só núcleo e ficou perto de 100%. Essas páginas não são guardadas, porque há combinações demais.
3. **Cartões:** o limite de dois desenhos ao mesmo tempo, que é de propósito, para sobrar processador para as páginas. O endereço de cada imagem nunca muda de conteúdo, então navegadores e redes de distribuição podem guardá-la.
4. **MCP:** cada consulta lê listas grandes do cache e grava a contagem do limite por visitante no banco.

## O que fazer

Nada foi mudado no código: não há correção simples e segura que resolva o primeiro limite. Em ordem de efeito:

1. **Cache fora do PostgreSQL** (`CACHE_STORE=redis`, com Valkey). Já é o plano para o lançamento, e tem custo.
2. **Mais de uma réplica**, para Despesas e Comparador.
3. **Guardar a versão no ar na memória do processo por alguns segundos.** Tira uma leitura de cada visita, mas uma versão nova demoraria esses segundos para aparecer em cada réplica.
