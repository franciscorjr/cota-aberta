use laravel::config::logging::{LogLevel, Logging};
use laravel::config::{self, Env};

/// The MCP library logs what each client says about itself and, at the lower levels, what it asks. The
/// HTTP client logs the start of an answer with an error, where an AI can quote a question. The site
/// promises to keep none of it, so their lines are dropped whatever the level is.
#[config::section]
fn logging(env: &Env) -> Logging {
    let mut logging = Logging::from_env(env);
    logging.level = without_questions(&logging.level);
    for channel in &mut logging.channels {
        channel.level = channel.level.as_ref().map(without_questions);
    }

    logging
}

fn without_questions(level: &LogLevel) -> LogLevel {
    format!("{level},rmcp=off,laravel::http::client=off")
        .parse()
        .expect("a valid level is still valid with more modules")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_level_brings_the_lines_with_questions_back() {
        for (level, expected) in [
            ("info", "info,rmcp=off,laravel::http::client=off"),
            ("debug,app=trace", "debug,app=trace,rmcp=off,laravel::http::client=off"),
        ] {
            assert_eq!(without_questions(&level.parse().unwrap()).as_str(), expected);
        }
    }
}
