use laravel::config::logging::{LogLevel, Logging};
use laravel::config::{self, Env};

/// The MCP library logs what each client says about itself and, at the lower levels, what it asks. The
/// site promises to keep neither, so its lines are dropped whatever the level is.
#[config::section]
fn logging(env: &Env) -> Logging {
    let mut logging = Logging::from_env(env);
    logging.level = without_mcp_library(&logging.level);
    for channel in &mut logging.channels {
        channel.level = channel.level.as_ref().map(without_mcp_library);
    }

    logging
}

fn without_mcp_library(level: &LogLevel) -> LogLevel {
    format!("{level},rmcp=off")
        .parse()
        .expect("a valid level is still valid with one more module")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_level_brings_the_lines_of_the_mcp_library_back() {
        for (level, expected) in [
            ("info", "info,rmcp=off"),
            ("debug,app=trace", "debug,app=trace,rmcp=off"),
        ] {
            assert_eq!(without_mcp_library(&level.parse().unwrap()).as_str(), expected);
        }
    }
}
