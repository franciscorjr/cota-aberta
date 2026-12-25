//! What each error page says, in its `h1` and in its title. `Error.tsx` has the same sentences.

pub const ERROR_TITLES: [(u16, &str); 2] = [
    (404, "Página não encontrada"),
    (503, "Os dados ainda não foram carregados"),
];
pub const OTHER_ERROR_TITLE: &str = "Não foi possível abrir a página";

pub fn error_title(status: u16) -> &'static str {
    ERROR_TITLES
        .iter()
        .find(|(known, _)| *known == status)
        .map_or(OTHER_ERROR_TITLE, |(_, title)| title)
}
