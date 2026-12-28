use laravel::config::Section;

/// Who answers for the site, which may be missing until the launch, and its address.
#[derive(Clone, Section)]
pub struct Site {
    #[env("SITE_OWNER")]
    owner: Option<String>,

    #[env("CONTACT_EMAIL")]
    contact_email: Option<String>,

    /// Whether a page opened at another address goes to `APP_URL`.
    #[env("REDIRECT_TO_APP_URL", default = false)]
    pub redirects_to_app_url: bool,
}

impl Site {
    pub fn owner(&self) -> Option<&str> {
        filled(self.owner.as_deref())
    }

    pub fn contact_email(&self) -> Option<&str> {
        filled(self.contact_email.as_deref())
    }
}

fn filled(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}
