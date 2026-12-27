/// Every state, in alphabetical order of its name, which also comes after its preposition.
pub const STATES: [(&str, &str, &str); 27] = [
    ("AC", "Acre", "do Acre"),
    ("AL", "Alagoas", "de Alagoas"),
    ("AP", "Amapá", "do Amapá"),
    ("AM", "Amazonas", "do Amazonas"),
    ("BA", "Bahia", "da Bahia"),
    ("CE", "Ceará", "do Ceará"),
    ("DF", "Distrito Federal", "do Distrito Federal"),
    ("ES", "Espírito Santo", "do Espírito Santo"),
    ("GO", "Goiás", "de Goiás"),
    ("MA", "Maranhão", "do Maranhão"),
    ("MT", "Mato Grosso", "de Mato Grosso"),
    ("MS", "Mato Grosso do Sul", "de Mato Grosso do Sul"),
    ("MG", "Minas Gerais", "de Minas Gerais"),
    ("PA", "Pará", "do Pará"),
    ("PB", "Paraíba", "da Paraíba"),
    ("PR", "Paraná", "do Paraná"),
    ("PE", "Pernambuco", "de Pernambuco"),
    ("PI", "Piauí", "do Piauí"),
    ("RJ", "Rio de Janeiro", "do Rio de Janeiro"),
    ("RN", "Rio Grande do Norte", "do Rio Grande do Norte"),
    ("RS", "Rio Grande do Sul", "do Rio Grande do Sul"),
    ("RO", "Rondônia", "de Rondônia"),
    ("RR", "Roraima", "de Roraima"),
    ("SC", "Santa Catarina", "de Santa Catarina"),
    ("SP", "São Paulo", "de São Paulo"),
    ("SE", "Sergipe", "de Sergipe"),
    ("TO", "Tocantins", "do Tocantins"),
];

/// Other ways to name each state, by how their words start: what its people are called and, for the
/// Distrito Federal, Brasília. Without accents, in the order of [`STATES`].
pub const OTHER_NAMES: [(&str, &[&str]); 27] = [
    ("AC", &["acrean", "acrian"]),
    ("AL", &["alagoan"]),
    ("AP", &["amapaens"]),
    ("AM", &["amazonens"]),
    ("BA", &["baian"]),
    ("CE", &["cearens"]),
    ("DF", &["brasilia", "brasiliens", "candang"]),
    ("ES", &["capixab"]),
    ("GO", &["goian"]),
    ("MA", &["maranhens"]),
    ("MT", &["matogrossens"]),
    ("MS", &["matogrossens"]),
    ("MG", &["mineir"]),
    ("PA", &["paraens"]),
    ("PB", &["paraiban"]),
    ("PR", &["paranaens"]),
    ("PE", &["pernambucan"]),
    ("PI", &["piauiens"]),
    ("RJ", &["fluminens", "carioca"]),
    ("RN", &["potiguar"]),
    ("RS", &["gauch"]),
    ("RO", &["rondoniens", "rondonian"]),
    ("RR", &["roraimens"]),
    ("SC", &["catarinens"]),
    ("SP", &["paulist"]),
    ("SE", &["sergipan"]),
    ("TO", &["tocantinens"]),
];

pub fn name(code: &str) -> Option<&'static str> {
    find(code).map(|(_, name, _)| *name)
}

/// The state after its preposition, such as `da Bahia`.
pub fn of(code: &str) -> Option<&'static str> {
    find(code).map(|(.., name)| *name)
}

/// The state after "in", such as `na Bahia` or `em Goiás`.
pub fn inside(code: &str) -> Option<String> {
    let (preposition, name) = of(code)?.split_once(' ')?;
    let inside = match preposition {
        "do" => "no",
        "da" => "na",
        _ => "em",
    };

    Some(format!("{inside} {name}"))
}

fn find(code: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    STATES.iter().find(|(state, ..)| *state == code)
}
