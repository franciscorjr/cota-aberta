use laravel::config::Section;

/// The MCP server, which can be turned off without another deploy of the code.
#[derive(Clone, Section)]
pub struct Mcp {
    #[env("MCP_ENABLED", default = true)]
    pub enabled: bool,
}
