use laravel::config::Section;

/// Who answers for the site. Both may be missing until the launch.
#[derive(Clone, Section)]
pub struct Site {
    #[env("SITE_OWNER")]
    owner: Option<String>,

    #[env("CONTACT_EMAIL")]
    contact_email: Option<String>,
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
