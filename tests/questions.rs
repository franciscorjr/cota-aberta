#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/site.rs"]
mod site;

use app::services::questions::deputies::{
    CompareDeputies, ExpensesOfDeputy, FindDeputies, UseOfDeputy, compare, expenses_of_deputy, use_of_deputy,
};
use app::services::questions::methodology::{ExplainSubject, explain};
use app::services::questions::rankings::{AddEveryone, RankDeputies, rank, total};
use app::services::questions::suppliers::{FindSuppliers, SupplierInPeriod, supplier};
use app::services::questions::{self, Amount, Answer, Problem, Proof};
use chamber::{FIRST_DEPUTY, PASSENGER, Row, SUPPLIER_CPF};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;
use site::{ANA, BRUNO, CARLA, FEBRUARY, deputy, expense, publish, registry};

const KNOWN: &str = "11222333000181";
const UNKNOWN: &str = "22333444000181";
const PERSON: &str = "33444555000181";

fn paid(deputy_id: i32, month: &str, amount: &str, cnpj: &str, name: &str) -> Row {
    expense(
        deputy_id,
        month,
        amount,
        &[("txtCNPJCPF", cnpj), ("txtFornecedor", name)],
    )
}

/// Ana is always in office. Bruno leaves on 20/6/2023, and Carla enters in 2024.
async fn publish_three(app: &Application) {
    let registry = registry(&[
        (ANA, deputy(ANA, "Ana Quimera", "SP", &[(FEBRUARY, "Exercício", "AAA")])),
        (
            BRUNO,
            deputy(
                BRUNO,
                "Bruno Quimera",
                "AC",
                &[(FEBRUARY, "Exercício", "BBB"), ("2023-06-20T12:00", "Licença", "BBB")],
            ),
        ),
        (
            CARLA,
            deputy(
                CARLA,
                "Carla Fictícia",
                "RJ",
                &[("2024-02-01T10:00", "Exercício", "AAA")],
            ),
        ),
    ]);
    let mut expenses = vec![
        expense(ANA, "2023-05", "100.00", &[("numSubCota", "998")]),
        expense(ANA, "2023-05", "40.00", &[("numSubCota", "996")]),
        expense(
            ANA,
            "2023-06",
            "25.00",
            &[("txtCNPJCPF", SUPPLIER_CPF), ("txtFornecedor", "FULANA INVENTADA")],
        ),
        expense(ANA, "2023-06", "-5.00", &[("numSubCota", "999")]),
        expense(BRUNO, "2023-06", "900.00", &[]),
        expense(CARLA, "2024-05", "70.00", &[]),
        expense(ANA, "2024-11", "7.00", &[]),
    ];
    // The first company is paid by 20 deputies, and the second by 19.
    for id in FIRST_DEPUTY + 10..FIRST_DEPUTY + 30 {
        expenses.push(paid(id, "2023-07", "10.00", KNOWN, "GRÁFICA CONHECIDA"));
        expenses.push(paid(id, "2023-07", "1.00", PERSON, "MARIA GRÁFICA 12345678909"));
    }
    for id in FIRST_DEPUTY + 10..FIRST_DEPUTY + 29 {
        expenses.push(paid(id, "2023-07", "10.00", UNKNOWN, "GRÁFICA PEQUENA"));
    }
    publish(app, &registry, &expenses).await;
}

fn path(proof: &Proof) -> &str {
    proof.url.strip_prefix("http://localhost").unwrap()
}

fn cents(amount: &Amount) -> i64 {
    amount.centavos
}

fn refusal<T: std::fmt::Debug>(answer: questions::Result<Answer<T>>) -> String {
    match answer.unwrap_err() {
        Problem::Question(text) => text,
        Problem::Internal(error) => panic!("{error:?}"),
    }
}

fn months(first: &str, last: &str) -> (Option<String>, Option<String>) {
    (Some(first.into()), Some(last.into()))
}

fn use_of(
    id: i32,
    periodo: Option<&str>,
    (de, ate): (Option<String>, Option<String>),
    despesa: Option<&str>,
) -> UseOfDeputy {
    UseOfDeputy {
        id,
        periodo: periodo.map(Into::into),
        de,
        ate,
        despesa: despesa.map(Into::into),
    }
}

#[laravel::test]
async fn a_ranking_has_the_numbers_of_its_page(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    let (range, year) = (months("2023-05", "2023-06"), (None, None));
    for (periodo, (de, ate), despesa, medida, uf) in [
        (Some("2023"), year.clone(), None, None, None),
        (Some("57"), year.clone(), Some("combustiveis"), Some("total"), None),
        (None, year.clone(), None, Some("media"), Some("SP")),
        (None, range.clone(), None, None, None),
        (None, range, Some("passagens"), Some("percentual"), None),
        // A whole closed year, by its months.
        (None, months("2023-02", "2023-12"), None, None, None),
        (None, months("2024-05", "2024-11"), None, None, None),
    ] {
        let name = format!("{periodo:?} {de:?} {ate:?} {despesa:?} {medida:?} {uf:?}");
        let answer = rank(RankDeputies {
            periodo: periodo.map(Into::into),
            de,
            ate,
            despesa: despesa.map(Into::into),
            medida: medida.map(Into::into),
            uf: uf.map(Into::into),
            quantidade: Some(1),
            ..RankDeputies::default()
        })
        .await
        .unwrap();
        let first = &answer.resposta.deputados[0];
        let path = path(&answer.comprovacao[0]).to_owned();

        app.get(path.clone())
            .await
            .assert_ok()
            .assert_inertia()
            // The page answers in the very address.
            .satisfies("deputies", |lines: Vec<Value>| {
                let line = &lines[0];

                assert_eq!(line["usedCents"], cents(&first.total), "{name}");
                assert_eq!(line["averageCents"], cents(&first.media_por_mes_no_cargo), "{name}");
                assert_eq!(line["name"], first.nome.as_str(), "{name}");
                assert_eq!(
                    line["share"].is_null(),
                    first.percentual_da_cota_base.is_none(),
                    "{name}"
                );
                true
            })
            .equals("compared", answer.resposta.deputados_comparados)
            .equals("shown", answer.resposta.deputados_na_selecao)
            .equals(
                "totalCents",
                answer.resposta.total_de_todos_os_deputados.as_ref().map(cents),
            );
        assert!(path.contains("periodo=") || path.contains("de="), "{path}");
    }

    Ok(())
}

#[laravel::test]
async fn a_range_is_proved_by_the_months_it_adds_up(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    let (de, ate) = months("2024-05", "2024-11");
    let answer = rank(RankDeputies {
        de,
        ate,
        medida: Some("percentual".into()),
        ..RankDeputies::default()
    })
    .await
    .unwrap();
    let period = answer.periodo.unwrap();

    assert_eq!(path(&answer.comprovacao[0]), "/ranking?de=2024-05&ate=2024-08");
    assert_eq!(period.texto, "maio a agosto de 2024");
    assert!(period.ha_meses_parciais_de_fora);
    assert!(period.observacao.unwrap().contains("O pedido ia até novembro de 2024."));
    assert!(answer.avisos.iter().any(|text| text.contains("não tem percentual")));
    assert_eq!(answer.resposta.medida, "Total usado");
    assert_eq!(answer.verificado_em, "24/12/2024");

    Ok(())
}

#[laravel::test]
async fn a_ranking_says_who_is_out_and_keeps_the_ties(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    let (de, ate) = months("2023-06", "2023-06");
    let answer = rank(RankDeputies {
        de,
        ate,
        ..RankDeputies::default()
    })
    .await
    .unwrap();
    assert!(answer.avisos.contains(
        &"Bruno Quimera usou R$ 900,00, mais que o primeiro colocado, mas ficou só 20 dias no cargo e está fora da comparação.".into()
    ));
    assert!(answer.avisos.iter().any(|text| text.contains("Um mês isolado")));
    assert!(answer.avisos.iter().any(|text| text.contains("em todos os 30 dias")));
    // Everyone after the first used nothing, so the answer stops at its limit and says so.
    assert_eq!(answer.resposta.deputados.len(), 50);
    assert!(answer.avisos.iter().any(|text| text.contains("empatados na posição 2")));

    let (de, ate) = months("2023-06", "2023-06");
    let answer = rank(RankDeputies {
        de,
        ate,
        quantidade: Some(1),
        ..RankDeputies::default()
    })
    .await
    .unwrap();
    assert_eq!(answer.resposta.deputados.len(), 1);
    assert!(!answer.avisos.iter().any(|text| text.contains("empatados")));

    Ok(())
}

#[laravel::test]
async fn the_use_of_a_deputy_is_the_one_of_the_page(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    let answer = use_of_deputy(use_of(ANA, Some("2023"), (None, None), None))
        .await
        .unwrap();
    let used = &answer.resposta;
    assert_eq!(used.principais_fornecedores.len(), 2);
    app.get(path(&answer.comprovacao[0]))
        .await
        .assert_inertia()
        .component("Profile")
        .equals("usage.usedCents", used.total.as_ref().map(cents))
        .equals("usage.baseQuotaCents", used.cota_base.as_ref().map(cents))
        .equals("usage.averageCents", used.media_por_mes_no_cargo.as_ref().map(cents))
        .equals("usage.position", used.posicao)
        .equals("usage.compared", used.deputados_comparados)
        .equals("usage.exerciseDays", used.dias_no_cargo)
        .satisfies("categories", |categories: Vec<Value>| {
            let answered: Vec<_> = used
                .tipos_de_despesa
                .iter()
                .map(|part| (part.tipo.as_str(), cents(&part.total)))
                .collect();

            categories
                .iter()
                .map(|category| {
                    (
                        category["label"].as_str().unwrap(),
                        category["usedCents"].as_i64().unwrap(),
                    )
                })
                .eq(answered)
        });

    // In a range, or with a kind of expense, the page is the one of the expenses.
    for (period, range, expense, cents) in [
        (None, months("2023-05", "2023-06"), None, 16_000),
        (None, months("2023-05", "2023-06"), Some("passagens"), 13_500),
        (Some("2023"), (None, None), Some("passagens"), 13_500),
    ] {
        let answer = use_of_deputy(use_of(ANA, period, range, expense)).await.unwrap();

        assert_eq!(answer.resposta.total, Some(cents.into()));
        assert_eq!(answer.resposta.percentual_da_cota_base.is_some(), period.is_some());
        app.get(path(&answer.comprovacao[0]))
            .await
            .assert_inertia()
            .component("DeputyExpenses")
            .equals("settledCents", cents)
            .equals("hasPartial", false);
    }

    Ok(())
}

#[laravel::test]
async fn few_or_no_days_in_office_are_explained(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    let answer = use_of_deputy(use_of(BRUNO, None, months("2023-06", "2023-06"), None))
        .await
        .unwrap();
    assert_eq!((answer.resposta.dias_no_cargo, answer.resposta.posicao), (20, None));
    assert!(
        answer
            .avisos
            .iter()
            .any(|text| text.contains("Bruno Quimera ficou 20 dias no cargo"))
    );
    let answer = use_of_deputy(use_of(BRUNO, Some("2024"), (None, None), None))
        .await
        .unwrap();
    assert_eq!(answer.resposta.total, None);
    assert!(answer.avisos.iter().any(|text| text.contains("não exerceu o cargo")));

    Ok(())
}

#[laravel::test]
async fn a_comparison_has_a_page_for_everyone_or_one_for_each(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;
    let ask = |ids: &[i32], (de, ate)| CompareDeputies {
        ids: ids.to_vec(),
        periodo: None,
        de,
        ate,
        despesa: None,
    };

    let answer = compare(ask(&[BRUNO, ANA], (None, None))).await.unwrap();
    assert_eq!(answer.comprovacao.len(), 1);
    app.get(path(&answer.comprovacao[0]))
        .await
        .assert_inertia()
        .component("Comparison")
        .satisfies("deputies", |deputies: Vec<Value>| {
            deputies
                .iter()
                .zip(&answer.resposta.deputados)
                .all(|(shown, answered)| {
                    shown["name"] == answered.deputado.nome.as_str()
                        && shown["usage"]["usedCents"] == answered.total.as_ref().map(cents).unwrap()
                })
                && deputies.len() == 2
        });

    let answer = compare(ask(&[BRUNO, ANA], months("2023-05", "2023-06"))).await.unwrap();
    assert_eq!(answer.comprovacao.len(), 2);
    for (proof, used) in answer.comprovacao.iter().zip(&answer.resposta.deputados) {
        app.get(path(proof))
            .await
            .assert_inertia()
            .equals("name", &used.deputado.nome)
            .equals("settledCents", used.total.as_ref().map(cents));
    }

    for ids in [&[ANA][..], &[ANA, ANA], &[ANA, BRUNO, CARLA, ANA + 5]] {
        assert!(refusal(compare(ask(ids, (None, None))).await).starts_with("Compare 2 ou 3"));
    }

    Ok(())
}

#[laravel::test]
async fn expenses_are_the_ones_of_the_page_without_people(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;
    let ask = |periodo: Option<&str>, (de, ate), pagina| ExpensesOfDeputy {
        id: ANA,
        periodo: periodo.map(Into::into),
        de,
        ate,
        despesa: None,
        pagina,
    };

    for (period, range) in [(None, months("2023-05", "2023-06")), (Some("2024"), (None, None))] {
        let answer = expenses_of_deputy(ask(period, range, None)).await.unwrap();
        let found = &answer.resposta;

        app.get(path(&answer.comprovacao[0]))
            .await
            .assert_inertia()
            .equals("count", found.quantidade)
            .equals("settledCents", cents(&found.total_dos_meses_consolidados))
            .equals("partialCents", cents(&found.total_dos_meses_parciais))
            .satisfies("expenses", |expenses: Vec<Value>| {
                expenses
                    .iter()
                    .map(|expense| expense["usedCents"].as_i64().unwrap())
                    .eq(found.despesas.iter().map(|expense| cents(&expense.total)))
            });
        let text = serde_json::to_string(&answer).unwrap();
        for secret in ["FULANA", SUPPLIER_CPF, "456.789", PASSENGER] {
            assert!(!text.contains(secret), "{secret}");
        }
    }
    let refused = refusal(expenses_of_deputy(ask(Some("2023"), (None, None), Some(2))).await);
    assert_eq!(refused, "Essa página não existe. A última é a 1.");

    Ok(())
}

#[laravel::test]
async fn the_total_of_everyone_is_in_the_ranking(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    for (periodo, (de, ate), despesa) in [
        (Some("2023"), (None, None), None),
        (None, months("2023-05", "2023-06"), None),
        (None, months("2023-05", "2023-06"), Some("passagens")),
    ] {
        let answer = total(AddEveryone {
            periodo: periodo.map(Into::into),
            de,
            ate,
            despesa: despesa.map(Into::into),
        })
        .await
        .unwrap();
        let kinds = &answer.resposta.tipos_de_despesa;

        assert_eq!(
            kinds.iter().map(|kind| cents(&kind.total)).sum::<i64>(),
            cents(&answer.resposta.total)
        );
        app.get(path(&answer.comprovacao[0]))
            .await
            .assert_inertia()
            .equals("totalCents", cents(&answer.resposta.total));
        app.get(kinds[0].comprovacao.strip_prefix("http://localhost").unwrap())
            .await
            .assert_inertia()
            .equals("totalCents", cents(&kinds[0].total));
    }

    Ok(())
}

#[laravel::test]
async fn names_only_find_companies_that_many_deputies_paid(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;
    let find = async |text: &str| {
        questions::suppliers::find(FindSuppliers {
            nome_ou_cnpj: text.into(),
        })
        .await
    };
    let names = async |text: &str| -> Vec<String> {
        let answer = find(text).await.unwrap();

        answer
            .resposta
            .empresas
            .into_iter()
            .map(|company| company.nome)
            .collect()
    };

    assert_eq!(names("grafica").await, ["GRÁFICA CONHECIDA"]);
    assert_eq!(names("conhecida GRÁF").await, ["GRÁFICA CONHECIDA"]);
    // One deputy less, a name with a CPF and a name that doesn't exist get the very same words.
    let missing = find("inexistente").await.unwrap();
    for text in ["pequena", "maria grafica", "maria"] {
        let answer = find(text).await.unwrap();

        assert_eq!(answer.resposta.encontrados, 0);
        assert_eq!(answer.avisos, missing.avisos);
    }
    assert!(
        missing
            .avisos
            .iter()
            .any(|text| text.contains("pelo menos 20 deputados"))
    );
    // The whole CNPJ finds any of them.
    assert_eq!(names("22.333.444/0001-81").await, ["GRÁFICA PEQUENA"]);
    assert_eq!(names(PERSON).await, ["Nome omitido por conter um CPF"]);
    for text in ["gr", "223334440001", "", "123.456.789-09"] {
        assert!(refusal(find(text).await).contains("Use de 3 letras"), "{text}");
    }

    Ok(())
}

#[laravel::test]
async fn a_supplier_has_the_numbers_of_its_page(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;
    let ask = async |cnpj: &str, periodo: Option<&str>| {
        supplier(SupplierInPeriod {
            cnpj: cnpj.into(),
            periodo: periodo.map(Into::into),
        })
        .await
    };

    for period in [None, Some("2023")] {
        let answer = ask(KNOWN, period).await.unwrap();
        let found = &answer.resposta;

        assert_eq!((found.deputados_que_pagaram, found.quem_mais_pagou.len()), (20, 10));
        app.get(path(&answer.comprovacao[0]))
            .await
            .assert_inertia()
            .equals("name", &found.nome)
            .equals("received.usedCents", found.total_recebido.as_ref().map(cents))
            .equals("received.deputies", found.deputados_que_pagaram)
            .equals("payers.0.usedCents", cents(&found.quem_mais_pagou[0].total))
            .equals("payers.0.name", &found.quem_mais_pagou[0].nome);
        app.get(
            found.quem_mais_pagou[0]
                .comprovacao
                .strip_prefix("http://localhost")
                .unwrap(),
        )
        .await
        .assert_inertia()
        .equals("settledCents", 1000);
    }
    assert_eq!(ask(KNOWN, Some("2024")).await.unwrap().resposta.total_recebido, None);
    assert!(refusal(ask("99888777000166", None).await).contains("Confira os números"));
    assert!(refusal(ask("gráfica", None).await).contains("14 caracteres"));

    Ok(())
}

#[laravel::test]
async fn deputies_are_found_as_in_the_home_page(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;
    let find = async |nome: &str, uf: Option<&str>, partido: Option<&str>| {
        questions::deputies::find(FindDeputies {
            nome: nome.into(),
            uf: uf.map(Into::into),
            partido: partido.map(Into::into),
        })
        .await
    };

    let answer = find("quimera", None, None).await.unwrap();
    assert_eq!(answer.resposta.encontrados, 2);
    assert!(
        answer
            .avisos
            .iter()
            .any(|text| text.contains("pergunte de quem se trata"))
    );
    let answer = find("quimera", Some("sp"), Some("aaa")).await.unwrap();
    assert_eq!(answer.resposta.deputados[0].id, ANA);
    app.get(path(&answer.comprovacao[0]))
        .await
        .assert_inertia()
        .equals("results.count", 1);
    assert_eq!(find("ninguém assim", None, None).await.unwrap().resposta.encontrados, 0);
    for (name, uf, party) in [
        ("q", None, None),
        ("quimera", Some("XX"), None),
        ("quimera", None, Some("ZZZ")),
    ] {
        refusal(find(name, uf, party).await);
    }

    Ok(())
}

#[laravel::test]
async fn what_is_not_understood_is_never_guessed(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    publish_three(&app).await;

    let text = |value: &str| (!value.is_empty()).then(|| value.to_owned());
    for (period, first, last, reason) in [
        (
            "1999",
            "",
            "",
            "O site só tem dados a partir de fevereiro de 2023. Use um destes anos: 2023, 2024. Ou uma legislatura: 57 (mandato de 2023 a 2027). Para meses, use de e ate.",
        ),
        ("2023", "2023-03", "2023-04", "mas não os dois"),
        ("", "2023-03", "", "precisa dos dois meses"),
        ("", "março", "2023-04", "como 2025-03"),
        ("", "2023-13", "2023-13", "como 2025-03"),
        ("", "2023-05", "2023-03", "vir antes"),
        ("", "2022-12", "2023-03", "a partir de fevereiro de 2023"),
        ("", "2024-05", "2025-01", "ainda não começaram"),
        ("", "2024-10", "2024-11", "O último mês consolidado é agosto de 2024"),
    ] {
        let refused = refusal(
            rank(RankDeputies {
                periodo: text(period),
                de: text(first),
                ate: text(last),
                ..RankDeputies::default()
            })
            .await,
        );
        assert!(refused.contains(reason), "{refused}");
    }
    for (medida, sentido, despesa, uf, partido, quantidade) in [
        (Some("nota"), None, None, None, None, None),
        (None, Some("pior"), None, None, None, None),
        (None, None, Some("cafe"), None, None, None),
        (None, None, None, Some("Bahia"), None, None),
        (None, None, None, None, Some("ZZZ"), None),
        (None, None, None, None, None, Some(51)),
        (None, None, None, None, None, Some(0)),
    ] {
        refusal(
            rank(RankDeputies {
                medida: medida.map(Into::into),
                sentido: sentido.map(Into::into),
                despesa: despesa.map(Into::into),
                uf: uf.map(Into::into),
                partido: partido.map(Into::into),
                quantidade,
                ..RankDeputies::default()
            })
            .await,
        );
    }
    let refused = refusal(use_of_deputy(use_of(1, None, (None, None), None)).await);
    assert!(refused.contains("Use buscar_deputados"));
    refusal(
        explain(ExplainSubject {
            assunto: "clima".into(),
        })
        .await,
    );

    Ok(())
}
