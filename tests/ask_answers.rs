#[path = "support/ask.rs"]
mod ask;
#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use app::services::ask::reply::{Kind, Reply};
use ask::{ANA_EXEMPLO, FAMOUS, KNOWN, LUCIANA, SMALL, answer, answer_expecting_share, plain, publish_people};
use chamber::FIRST_DEPUTY;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use site::{ANA, BRUNO, CARLA, FEBRUARY, deputy, expense, publish, registry};

const NO_SHARE: &str = "Um intervalo de meses não tem percentual da cota-base.";
const SOURCE: &str = "Dados Abertos da Câmara, verificados em 24/12/2024.";

fn headline(reply: &Reply) -> String {
    plain(reply.headline.as_deref().unwrap_or_default())
}

fn understood(reply: &Reply) -> &str {
    reply.understood.as_deref().unwrap_or_default()
}

fn rows(reply: &Reply) -> Vec<(Option<usize>, &str, &str, String)> {
    reply
        .rows
        .iter()
        .map(|row| (row.position, row.name.as_str(), row.detail.as_str(), plain(&row.value)))
        .collect()
}

fn notes(reply: &Reply) -> String {
    plain(&reply.notes.join("\n"))
}

fn questions(reply: &Reply) -> Vec<&str> {
    reply
        .suggestions
        .iter()
        .chain(&reply.choices)
        .map(|suggestion| suggestion.question.as_str())
        .collect()
}

async fn follow(reply: &Reply, question: &str) -> Reply {
    let suggestion = reply
        .suggestions
        .iter()
        .chain(&reply.choices)
        .find(|suggestion| suggestion.question == question)
        .unwrap();
    let mut interpretation = serde_json::to_value(&suggestion.interpretation).unwrap();
    let tool = interpretation["ferramenta"].take();

    answer(tool.as_str().unwrap(), interpretation).await
}

fn cents(text: &str) -> i64 {
    text.chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

#[laravel::test]
async fn a_ranking_says_who_is_first_and_the_page_shows_the_same(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    let reply = answer("ranking", json!({"periodo": "2023", "medida": "total"})).await;
    assert_eq!(reply.kind, Kind::Answer);
    assert_eq!(understood(&reply), "2023, maior total");
    assert_eq!(
        headline(&reply),
        "Ana Quimera foi quem mais usou a cota em 2023: R$ 1.234,50."
    );
    assert_eq!(
        rows(&reply),
        [
            (Some(1), "Ana Quimera", "AAA, Amazonas", "R$ 1.234,50".into()),
            (Some(2), "Bruno Quimera", "BBB, Bahia", "R$ 900,00".into()),
            (Some(3), "Ana Exemplo", "Sem partido, Amazonas", "R$ 300,00".into()),
            (Some(3), "Luciana Amostra", "BBB, Goiás", "R$ 300,00".into()),
            (Some(5), "Deputada Inventada", rows(&reply)[4].2, "R$ 29,00".into()),
        ]
    );
    assert_eq!(
        reply.notes,
        [
            "Usar mais não indica irregularidade.",
            "Compara só quem ficou pelo menos 90 dias no cargo no período.",
            SOURCE
        ]
    );
    assert_eq!(questions(&reply), ["E só do Amazonas?", "E quem menos gastou?"]);
    assert_eq!(reply.links[0].label, "Conferir no ranking");
    app.get(reply.links[0].url.clone())
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("deputies", |lines: Vec<Value>| {
            reply.rows.iter().zip(&lines).all(|(row, line)| {
                line["name"] == row.name.as_str()
                    && line["position"] == row.position.unwrap()
                    && line["usedCents"] == cents(&row.value)
            })
        });
    app.get(reply.rows[0].url.clone()).await.assert_ok();

    // The place goes on being the one in the country.
    let reply = follow(&reply, "E só do Amazonas?").await;
    assert_eq!(understood(&reply), "2023, Amazonas, maior total");
    assert_eq!(
        headline(&reply),
        "No Amazonas, Ana Quimera foi quem mais usou a cota em 2023: R$ 1.234,50."
    );
    assert_eq!(rows(&reply)[1].0, Some(3));
    assert!(notes(&reply).contains("O lugar é entre os deputados de todo o país."));
    assert_eq!(questions(&reply), ["E em todo o país?", "E quem menos gastou?"]);

    Ok(())
}

#[laravel::test]
async fn what_the_question_does_not_say_is_said_in_the_answer(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    let reply = answer("ranking", json!({})).await;
    assert_eq!(understood(&reply), "2023, maior percentual da cota-base");
    assert_eq!(
        reply.notes[..2],
        [
            "Você não disse o período, então usei 2023.",
            "Você não disse a medida, então usei o percentual, que considera a cota de cada estado."
        ]
    );
    assert!(headline(&reply).ends_with("% da cota-base."));
    assert!(reply.rows.iter().all(|row| row.value.ends_with('%')));

    let reply = answer("ranking", json!({"despesa": "passagens", "periodo": "57"})).await;
    assert_eq!(
        understood(&reply),
        "passagens aéreas, mandato de 2023 a 2027, maior total"
    );
    assert_eq!(reply.notes[0], "Você não disse a medida, então usei o total em reais.");
    assert!(notes(&reply).contains("Conta só meses consolidados, até agosto de 2024."));
    assert_eq!(
        headline(&reply),
        "Ana Quimera foi quem mais usou a cota com passagens aéreas no mandato de 2023 a 2027: R$ 1.000,00."
    );

    // A share of some months would mislead, which only matters to who expects one.
    for fields in [
        json!({"de": "2023-05", "ate": "2023-06"}),
        json!({"de": "2023-05", "ate": "2023-06", "medida": "percentual"}),
        json!({"de": "2023-05", "ate": "2023-06", "medida": "total"}),
    ] {
        let reply = answer("ranking", fields.clone()).await;
        assert_eq!(understood(&reply), "maio a junho de 2023, maior total");
        assert!(!notes(&reply).contains("percentual"), "{fields}");
        assert!(!notes(&reply).contains("Você não disse"), "{fields}");

        let reply = answer_expecting_share("ranking", fields.clone()).await;
        assert_eq!(understood(&reply), "maio a junho de 2023, maior total");
        assert!(reply.notes[0].starts_with(NO_SHARE), "{fields}");
        assert!(reply.notes[0].ends_with("Por isso, usei o total em reais."), "{fields}");
    }
    let months = json!({"de": "2023-05", "ate": "2023-06", "medida": "media"});
    let reply = answer_expecting_share("ranking", months).await;
    assert!(!notes(&reply).contains("percentual"));
    for (tool, mut fields) in [
        ("deputado", json!({"nome": "luciana"})),
        ("comparar", json!({"nomes": ["luciana", "bruno"]})),
    ] {
        fields["periodo"] = json!("2023");
        let year = answer_expecting_share(tool, fields.clone()).await;
        assert!(!notes(&year).contains(NO_SHARE), "{tool}");

        fields["periodo"] = Value::Null;
        fields["de"] = json!("2023-05");
        fields["ate"] = json!("2023-06");
        assert!(!notes(&answer(tool, fields.clone()).await).contains(NO_SHARE), "{tool}");
        let months = answer_expecting_share(tool, fields).await;
        assert_eq!(notes(&months).matches(NO_SHARE).count(), 1, "{tool}");
    }
    let reply = answer("ranking", json!({"de": "2023-05", "ate": "2023-06"})).await;
    assert_eq!(
        headline(&reply),
        "Ana Quimera foi quem mais usou a cota de maio a junho de 2023: R$ 1.234,50."
    );

    let reply = answer("ranking", json!({"medida": "media", "periodo": "2023"})).await;
    assert!(headline(&reply).starts_with("Ana Quimera foi quem mais usou a cota por mês no cargo em 2023: R$ "));
    assert!(headline(&reply).ends_with(", em média."));

    Ok(())
}

#[laravel::test]
async fn a_tie_never_names_only_one(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    let reply = answer(
        "ranking",
        json!({"periodo": "2023", "medida": "total", "sentido": "menor", "despesa": "passagens"}),
    )
    .await;
    let page = app.get(reply.links[0].url.clone()).await;
    let props = page.assert_inertia();
    let mut compared = 0;
    props.satisfies("compared", |count: usize| {
        compared = count;
        true
    });
    // Only Ana, Bruno and Ana Exemplo flew...
    let tied = compared - 3;
    assert_eq!(
        headline(&reply),
        format!("{tied} deputados empataram: nenhum usou a cota com passagens aéreas em 2023.")
    );
    assert!(reply.rows.is_empty());
    assert_eq!(reply.links[0].label, format!("Ver os {tied} no ranking"));
    assert!(notes(&reply).contains("Usar menos não significa trabalhar melhor."));
    assert!(!notes(&reply).contains("Usar mais"));
    assert_eq!(questions(&reply), ["E quem mais gastou?"]);

    // Few enough to be shown.
    let reply = answer(
        "ranking",
        json!({"periodo": "2023", "medida": "total", "partido": "BBB"}),
    )
    .await;
    assert_eq!(
        headline(&reply),
        "No partido BBB, Bruno Quimera foi quem mais usou a cota em 2023: R$ 900,00."
    );
    let reply = answer(
        "ranking",
        json!({"de": "2023-06", "ate": "2023-06", "despesa": "combustiveis", "medida": "total", "uf": "GO"}),
    )
    .await;
    assert!(headline(&reply).starts_with("Em Goiás, "));

    Ok(())
}

#[laravel::test]
async fn a_deputy_has_the_numbers_of_the_profile(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    let reply = answer("deputado", json!({"nome": "luciana", "periodo": "2023"})).await;
    assert_eq!(understood(&reply), "Luciana Amostra, 2023");
    let headline_text = headline(&reply);
    assert!(
        headline_text.starts_with("Luciana Amostra usou R$ 300,00 em 2023, ou ")
            && headline_text.ends_with("% da cota-base de Goiás."),
        "{headline_text}"
    );
    assert!(reply.texts[0].starts_with("BBB, Goiás. 3º lugar entre ") || reply.texts[0].contains("º lugar entre "));
    assert_eq!(reply.links.len(), 1);
    assert_eq!(reply.links[0].label, "Conferir no perfil");
    app.get(reply.links[0].url.clone())
        .await
        .assert_inertia()
        .component("Profile")
        .equals("usage.usedCents", 30_000);

    // With a kind of expense or with months there is no share.
    let reply = answer(
        "deputado",
        json!({"nome": "Ana Quimera", "periodo": "2023", "despesa": "passagens"}),
    )
    .await;
    assert_eq!(
        headline(&reply),
        "Ana Quimera usou R$ 1.000,00 com passagens aéreas em 2023."
    );
    assert_eq!(reply.links[0].label, "Conferir nas despesas");
    app.get(reply.links[0].url.clone())
        .await
        .assert_inertia()
        .component("DeputyExpenses")
        .equals("settledCents", 100_000);
    assert_eq!(questions(&reply), ["E no mandato inteiro?", "E com todas as despesas?"]);
    let reply = answer(
        "deputado",
        json!({"nome": "Ana Quimera", "de": "2023-05", "ate": "2023-06"}),
    )
    .await;
    assert_eq!(
        headline(&reply),
        "Ana Quimera usou R$ 1.234,50 de maio a junho de 2023."
    );
    assert_eq!(reply.parts.len(), 2);

    // The default depends on the person.
    let reply = answer("deputado", json!({"nome": "Carla"})).await;
    assert_eq!(understood(&reply), "Carla Fictícia, 2024");
    assert_eq!(reply.notes[0], "Você não disse o período, então usei 2024.");
    assert!(
        headline(&reply).starts_with("Carla Fictícia usou R$ 80,00 de janeiro a agosto de 2024, ou "),
        "{}",
        headline(&reply)
    );
    let reply = answer("deputado", json!({"nome": "Carla", "periodo": "2023"})).await;
    assert_eq!(headline(&reply), "Carla Fictícia não tem despesas em 2023.");
    assert!(notes(&reply).contains("não exerceu o cargo"));

    Ok(())
}

#[laravel::test]
async fn a_name_of_several_people_is_asked_about(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    let reply = answer("deputado", json!({"nome": "ana", "periodo": "2023"})).await;
    assert_eq!(reply.kind, Kind::Message);
    assert_eq!(headline(&reply), "Há 2 pessoas com esse nome. Qual delas?");
    assert_eq!(questions(&reply), ["Ana Exemplo", "Ana Quimera"]);
    assert_eq!(reply.choices[1].detail.as_deref(), Some("AAA, Amazonas"));
    assert_eq!(reply.interpretation, None);
    let reply = follow(&reply, "Ana Quimera").await;
    assert_eq!(understood(&reply), "Ana Quimera, 2023");

    let reply = answer("deputado", json!({"nome": "Davi"})).await;
    assert_eq!(reply.texts, ["Há 6 pessoas com esse nome. Escreva o nome completo."]);
    let reply = answer("deputado", json!({"nome": "Ninguém"})).await;
    assert_eq!(
        reply.texts,
        ["Não encontrei esse nome entre os deputados desde fevereiro de 2023. Confira a grafia."]
    );
    let reply = answer("deputado", json!({"nome": "Ana", "id": 1})).await;
    assert!(reply.texts[0].starts_with("Não entendi"));

    Ok(())
}

#[laravel::test]
async fn a_comparison_keeps_the_order_and_solves_one_doubt_at_a_time(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    let reply = answer(
        "comparar",
        json!({"nomes": ["quimera", "Luciana", "ana"], "periodo": "2023"}),
    )
    .await;
    assert_eq!(headline(&reply), "Há 2 pessoas com o nome “quimera”. Qual delas?");
    let reply = follow(&reply, "Bruno Quimera").await;
    assert_eq!(headline(&reply), "Há 2 pessoas com o nome “ana”. Qual delas?");
    let reply = follow(&reply, "Ana Quimera").await;
    assert_eq!(understood(&reply), "Bruno Quimera, Luciana Amostra e Ana Quimera, 2023");
    let shown: Vec<_> = rows(&reply)
        .into_iter()
        .map(|(position, name, _, value)| (position, name.to_owned(), value))
        .collect();
    assert_eq!(
        shown,
        [
            (None, "Bruno Quimera".into(), "R$ 900,00".into()),
            (None, "Luciana Amostra".into(), "R$ 300,00".into()),
            (None, "Ana Quimera".into(), "R$ 1.234,50".into()),
        ]
    );
    assert_eq!(headline(&reply), "Quanto cada pessoa usou da cota em 2023:");
    assert_eq!(reply.links[0].label, "Conferir no comparador");
    app.get(reply.links[0].url.clone())
        .await
        .assert_ok()
        .assert_inertia()
        .component("Comparison");

    // The period is the same for everyone, even for who only came later.
    let reply = answer("comparar", json!({"nomes": ["Carla", "Bruno"]})).await;
    assert_eq!(reply.notes[0], "Você não disse o período, então usei 2023.");
    assert_eq!(plain(&reply.rows[0].value), "Fora do cargo");

    // Two names of the same person are one.
    let reply = answer("comparar", json!({"nomes": ["Bruno", "Bruno Quimera"]})).await;
    assert_eq!(reply.texts, ["Quem você quer comparar? Escreva dois ou três nomes."]);
    let reply = answer(
        "comparar",
        json!({"nomes": ["a", "b"], "ids": [ANA, BRUNO], "de": "2023-05", "ate": "2023-06"}),
    )
    .await;
    assert_eq!(reply.links[1].label, "Conferir as despesas de Bruno Quimera");
    let reply = answer("comparar", json!({"nomes": ["Bruno", "Ninguém"]})).await;
    assert!(reply.texts[0].starts_with("Não encontrei o nome “Ninguém”"));

    Ok(())
}

#[laravel::test]
async fn the_total_is_the_one_of_the_ranking_page(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    let reply = answer("total", json!({"periodo": "2024"})).await;
    assert_eq!(understood(&reply), "todos os deputados, 2024");
    assert_eq!(
        headline(&reply),
        "Juntos, os deputados usaram R$ 150,00 de janeiro a agosto de 2024."
    );
    assert_eq!(reply.parts.len(), 6);
    assert!(!notes(&reply).contains("Usar menos"));
    app.get(reply.links[0].url.clone())
        .await
        .assert_inertia()
        .equals("totalCents", 15_000);

    let reply = answer("total", json!({"periodo": "2023", "despesa": "passagens"})).await;
    assert_eq!(
        headline(&reply),
        "Juntos, os deputados usaram R$ 2.200,00 com passagens aéreas em 2023."
    );
    assert!(reply.parts.is_empty());
    let reply = follow(&reply, "E quem mais gastou?").await;
    assert_eq!(understood(&reply), "passagens aéreas, 2023, maior total");

    Ok(())
}

#[laravel::test]
async fn a_supplier_is_found_by_the_name_that_other_ais_also_find(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    let reply = answer("fornecedor", json!({"fornecedor": "gráfica", "periodo": "2023"})).await;
    assert_eq!(headline(&reply), "Há 2 empresas com esse nome. Qual delas?");
    assert_eq!(questions(&reply), ["GRÁFICA CONHECIDA LTDA", "GRÁFICA FAMOSA"]);
    assert_eq!(
        reply.choices[0].detail.as_deref(),
        Some("CNPJ 11.222.333/0001-81, matriz")
    );
    let reply = follow(&reply, "GRÁFICA CONHECIDA LTDA").await;
    assert_eq!(understood(&reply), "GRÁFICA CONHECIDA LTDA, 2023");
    assert_eq!(
        headline(&reply),
        "GRÁFICA CONHECIDA LTDA recebeu R$ 405,00 da cota em 2023."
    );
    assert_eq!(
        reply.texts,
        ["20 deputados pagaram a essa empresa. Os que mais pagaram:"]
    );
    assert_eq!(reply.rows.len(), 5);
    assert_eq!(plain(&reply.rows[0].value), "R$ 25,00");
    assert!(notes(&reply).contains("Receber da cota não indica irregularidade."));
    app.get(reply.links[0].url.clone())
        .await
        .assert_inertia()
        .component("Supplier")
        .equals("received.usedCents", 40_500);

    let reply = answer("fornecedor", json!({"fornecedor": "Conhecida"})).await;
    assert_eq!(
        reply.notes[0],
        "Você não disse o período, então usei o mandato de 2023 a 2027."
    );
    let reply = answer("fornecedor", json!({"fornecedor": "pequena"})).await;
    assert!(reply.texts[0].contains("escreva o CNPJ completo"));
    let reply = answer("fornecedor", json!({"fornecedor": SMALL})).await;
    assert!(headline(&reply).starts_with("GRÁFICA PEQUENA recebeu R$ 3,00"));
    let reply = answer("fornecedor", json!({"fornecedor": "00.000.000/0001-91"})).await;
    assert!(reply.texts[0].starts_with("Nenhum deputado pagou"));

    let reply = answer(
        "fornecedor",
        json!({"fornecedor": FAMOUS, "de": "2023-05", "ate": "2023-07"}),
    )
    .await;
    assert!(reply.texts[0].contains("e não por meses"));
    let reply = follow(&reply, "E em 2023?").await;
    assert!(headline(&reply).starts_with("GRÁFICA FAMOSA recebeu R$ 20,00"));

    Ok(())
}

#[laravel::test]
async fn the_rest_is_answered_with_fixed_texts(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    let reply = answer("explicar", json!({"assunto": "acima-de-100"})).await;
    assert_eq!(
        (reply.kind, reply.links[0].label.as_str()),
        (Kind::Answer, "Ler na metodologia")
    );
    assert_eq!(reply.links[0].url, "/metodologia#casos");
    assert_eq!(reply.interpretation, None);

    for (reason, text) in [
        ("julgamento", "não avalia pessoas"),
        ("grupo", "Não comparamos partidos nem estados."),
        ("dados_pessoais", "Não mostramos dados pessoais"),
        ("genero", "Não temos essa informação"),
        ("outro_assunto", "Só respondemos sobre a cota"),
    ] {
        let reply = answer("nao_responde", json!({"motivo": reason})).await;
        assert!(reply.texts[0].contains(text), "{reason}");
        assert_eq!((reply.kind, reply.interpretation), (Kind::Message, None));
    }
    for (what, text) in [
        ("assunto", "Sobre o que é a pergunta?"),
        ("nomes", "Quem você quer comparar?"),
        ("nomes_demais", "até três deputados"),
        ("periodo", "De qual período?"),
    ] {
        let reply = answer("falta_informacao", json!({"o_que": what})).await;
        assert!(reply.texts[0].contains(text), "{what}");
    }

    let reply = answer("total", json!({"periodo": "2019"})).await;
    assert_eq!(
        reply.texts,
        ["O site só tem dados a partir de fevereiro de 2023. Você pode perguntar sobre 2023 ou 2024."]
    );
    let reply = answer("total", json!({"de": "2024-11", "ate": "2024-11"})).await;
    assert_eq!(
        reply.texts,
        ["Ainda não há dados completos para esses meses. O último mês consolidado é agosto de 2024."]
    );
    let reply = answer("ranking", json!({"partido": "<script>"})).await;
    assert!(reply.texts[0].starts_with("Não encontrei esse partido"));
    let reply = answer("ranking", json!({"uf": "ZZ"})).await;
    assert!(reply.texts[0].starts_with("Não entendi"));
    assert_eq!(
        questions(&reply),
        [
            "Quem mais gastou com passagens aéreas em 2023?",
            "Quanto todos os deputados usaram em 2024?"
        ]
    );

    Ok(())
}

/// The answers for other AIs name their tools and fields. Nobody reads that on the page.
#[laravel::test]
async fn no_answer_talks_to_an_ai(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    let mut texts = String::new();
    for (tool, fields) in [
        ("ranking", json!({"sentido": "menor"})),
        ("ranking", json!({"de": "2023-06", "ate": "2023-06"})),
        ("ranking", json!({"de": "2023-06", "ate": "2023-07", "partido": "CCC"})),
        ("deputado", json!({"nome": "Carla", "periodo": "2023"})),
        (
            "deputado",
            json!({"nome": "Luciana", "de": "2024-05", "ate": "2024-12"}),
        ),
        ("comparar", json!({"nomes": ["x", "y"], "ids": [LUCIANA, ANA_EXEMPLO]})),
        ("comparar", json!({"nomes": ["x", "y"], "ids": [CARLA, 5]})),
        ("total", json!({"de": "2023-06", "ate": "2023-06"})),
        ("fornecedor", json!({"fornecedor": KNOWN, "periodo": "2024"})),
    ] {
        let reply = answer(tool, fields).await;
        for text in reply.texts.iter().chain(&reply.notes).chain(&reply.headline) {
            texts += &format!("{text}\n");
        }
    }

    for word in [
        "buscar_",
        "Use ",
        "periodo",
        "nesta resposta",
        "Nenhum período foi pedido",
        "identificador",
    ] {
        assert!(!texts.contains(word), "{word}: {texts}");
    }

    Ok(())
}

#[laravel::test]
async fn going_over_the_quota_is_explained_only_next_to_such_a_percentage(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let people = [(ANA, "Ana Quimera", "900000.00"), (BRUNO, "Bruno Quimera", "1000.00")];
    let deputies = people.map(|(id, name, _)| (id, deputy(id, name, "AM", &[(FEBRUARY, "Exercício", "AAA")])));
    let expenses = people.map(|(id, _, amount)| expense(id, "2023-05", amount, &[]));
    publish(&app, &registry(&deputies), &expenses).await;

    let both = json!(["Ana Quimera", "Bruno Quimera"]);
    for (tool, fields, is_explained) in [
        ("ranking", json!({"periodo": "2023"}), true),
        ("ranking", json!({"periodo": "2023", "medida": "total"}), false),
        ("ranking", json!({"periodo": "2023", "medida": "media"}), false),
        ("deputado", json!({"nome": "Ana Quimera", "periodo": "2023"}), true),
        (
            "deputado",
            json!({"nome": "Ana Quimera", "periodo": "2023", "despesa": "combustiveis"}),
            false,
        ),
        ("deputado", json!({"nome": "Bruno Quimera", "periodo": "2023"}), false),
        ("comparar", json!({"nomes": both, "periodo": "2023"}), true),
        (
            "comparar",
            json!({"nomes": both, "periodo": "2023", "despesa": "combustiveis"}),
            false,
        ),
        (
            "comparar",
            json!({"nomes": both, "de": "2023-04", "ate": "2023-06"}),
            false,
        ),
    ] {
        let reply = answer(tool, fields.clone()).await;
        assert_eq!(reply.kind, Kind::Answer, "{tool} {fields}");
        assert_eq!(
            notes(&reply).contains("Passar de 100%"),
            is_explained,
            "{tool} {fields}"
        );
        assert!(notes(&reply).contains("Usar mais não indica irregularidade."));
    }

    Ok(())
}

#[laravel::test]
async fn the_units_of_a_company_are_not_called_other_companies(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let units = [
        ("11222333000181", "VOE INVENTADA"),
        ("11222333001405", "VOE INVENTADA S.A."),
    ];
    let mut expenses = Vec::new();
    for id in FIRST_DEPUTY..FIRST_DEPUTY + 20 {
        for (cnpj, name) in units {
            let supplier = [("txtCNPJCPF", cnpj), ("txtFornecedor", name)];
            expenses.push(expense(id, "2023-07", "20.00", &supplier));
        }
    }
    let ana = deputy(ANA, "Ana Quimera", "AM", &[(FEBRUARY, "Exercício", "AAA")]);
    publish(&app, &registry(&[(ANA, ana)]), &expenses).await;

    let reply = answer("fornecedor", json!({"fornecedor": "voe", "periodo": "2023"})).await;
    assert_eq!(headline(&reply), "Há 2 CNPJs com esse nome. Qual deles?");
    let details: Vec<_> = reply
        .choices
        .iter()
        .map(|choice| choice.detail.as_deref().unwrap())
        .collect();
    assert_eq!(
        details,
        ["CNPJ 11.222.333/0001-81, matriz", "CNPJ 11.222.333/0014-05, filial"]
    );

    Ok(())
}

#[laravel::test]
async fn too_many_units_of_a_company_ask_for_the_cnpj(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut expenses = Vec::new();
    for id in FIRST_DEPUTY..FIRST_DEPUTY + 20 {
        for unit in 1..=6 {
            let same = format!("11222333{unit:04}81");
            let other = format!("{unit}2333444000181");
            for (cnpj, name) in [(same, "VOE INVENTADA"), (other, "POSTO INVENTADO")] {
                let supplier = [("txtCNPJCPF", cnpj.as_str()), ("txtFornecedor", name)];
                expenses.push(expense(id, "2023-07", "20.00", &supplier));
            }
        }
    }
    let ana = deputy(ANA, "Ana Quimera", "AM", &[(FEBRUARY, "Exercício", "AAA")]);
    publish(&app, &registry(&[(ANA, ana)]), &expenses).await;

    for (name, text) in [
        ("voe", "Há 6 CNPJs com esse nome. Escreva o CNPJ completo."),
        ("posto", "Há 6 empresas com esse nome. Escreva mais do nome, ou o CNPJ."),
    ] {
        let reply = answer("fornecedor", json!({"fornecedor": name})).await;
        assert_eq!((reply.kind, reply.texts), (Kind::Message, vec![text.to_owned()]));
        assert!(reply.choices.is_empty());
    }

    Ok(())
}

#[laravel::test]
async fn a_person_taken_for_a_company_is_only_offered(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;
    const OFFER: &str = "Não encontrei uma empresa com esse nome. Você quis dizer:";

    let reply = answer("fornecedor", json!({"fornecedor": "quimera", "periodo": "2023"})).await;
    assert_eq!((reply.kind, headline(&reply).as_str()), (Kind::Message, OFFER));
    assert_eq!(questions(&reply), ["Ana Quimera", "Bruno Quimera"]);
    assert_eq!(reply.choices[0].detail.as_deref(), Some("AAA, Amazonas"));
    assert_eq!(reply.interpretation, None);
    assert_eq!(
        understood(&follow(&reply, "Bruno Quimera").await),
        "Bruno Quimera, 2023"
    );

    // Not even a single one is answered directly, and the months aren't lost.
    let months = json!({"fornecedor": "Luciana", "de": "2023-05", "ate": "2023-06"});
    let reply = answer("fornecedor", months).await;
    assert_eq!(headline(&reply), OFFER);
    assert!(reply.rows.is_empty());
    let reply = follow(&reply, "Luciana Amostra").await;
    assert_eq!(understood(&reply), "Luciana Amostra, maio a junho de 2023");

    let reply = answer("fornecedor", json!({"fornecedor": "Davi"})).await;
    assert_eq!(
        reply.texts,
        [
            "Não encontrei uma empresa com esse nome, mas há 6 pessoas com ele entre os deputados. Escreva o nome completo."
        ]
    );
    for months in [json!({}), json!({"de": "2023-05", "ate": "2023-06"})] {
        for supplier in ["Ninguém", "gráfica", "00.000.000/0001-91"] {
            let mut fields = months.clone();
            fields["fornecedor"] = json!(supplier);

            assert_ne!(headline(&answer("fornecedor", fields).await), OFFER, "{supplier}");
        }
    }

    Ok(())
}

#[laravel::test]
async fn a_company_taken_for_a_person_is_only_offered(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;
    const OFFER: &str = "Não encontrei uma pessoa com esse nome entre os deputados. Você quis dizer:";

    let reply = answer("deputado", json!({"nome": "gráfica famosa", "periodo": "2023"})).await;
    assert_eq!((reply.kind, headline(&reply).as_str()), (Kind::Message, OFFER));
    assert_eq!(questions(&reply), ["GRÁFICA FAMOSA"]);
    assert_eq!(
        reply.choices[0].detail.as_deref(),
        Some("CNPJ 33.444.555/0001-81, matriz")
    );
    assert_eq!(
        understood(&follow(&reply, "GRÁFICA FAMOSA").await),
        "GRÁFICA FAMOSA, 2023"
    );

    // A company has no months, and the answer to the option says so.
    let months = json!({"nome": "gráfica", "de": "2023-05", "ate": "2023-06"});
    let reply = answer("deputado", months).await;
    assert_eq!(questions(&reply), ["GRÁFICA CONHECIDA LTDA", "GRÁFICA FAMOSA"]);
    let reply = follow(&reply, "GRÁFICA FAMOSA").await;
    assert!(reply.texts[0].contains("só pode ser visto por ano ou por mandato"));

    // Only the ones that the search by name may show.
    let reply = answer("deputado", json!({"nome": "gráfica pequena"})).await;
    assert!(reply.choices.is_empty());
    assert!(reply.texts[0].starts_with("Não encontrei esse nome entre os deputados"));

    Ok(())
}

#[laravel::test]
async fn parties_and_states_are_not_compared(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_people(&app).await;

    for names in [
        json!(["AAA", "BBB"]),
        json!(["aaa", "S.PART."]),
        json!(["Amazonas", "ba"]),
        json!(["São Paulo", "AAA", "Goias"]),
        json!(["AM", "BA", "GO", "SP"]),
    ] {
        for period in ["2023", "2019"] {
            let reply = answer("comparar", json!({"nomes": names, "periodo": period})).await;

            assert!(
                reply.texts[0].starts_with("Não comparamos partidos nem estados."),
                "{names}"
            );
            assert_eq!(reply.links[0].url, "/ranking");
        }
    }
    let reply = answer("comparar", json!({"nomes": ["Bruno", "AAA"], "periodo": "2023"})).await;
    assert!(reply.texts[0].starts_with("Não encontrei o nome “AAA”"));
    // Who was already chosen is a person.
    let reply = answer(
        "comparar",
        json!({"nomes": ["Amazonas", "Bahia"], "ids": [ANA, BRUNO], "periodo": "2023"}),
    )
    .await;
    assert_eq!(reply.kind, Kind::Answer);

    Ok(())
}
