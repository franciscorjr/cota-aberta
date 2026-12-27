use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

use laravel::config::Section;

/// The questions in Portuguese, which an AI only interprets. Off until they are measured.
#[derive(Clone, Debug, Section)]
pub struct Ask {
    #[env("ASK_MODE", default = Mode::Off)]
    pub mode: Mode,

    #[env("ASK_MODEL", default = "claude-haiku-5-5")]
    pub model: String,

    /// Questions a day that use the AI, of all visitors together.
    #[env("ASK_DAILY_LIMIT", default = 300)]
    pub daily_limit: i64,

    /// In cents of a dollar.
    #[env("ASK_MONTHLY_BUDGET_CENTS", default = 500)]
    pub monthly_budget_cents: i64,

    #[env("ASK_INPUT_PRICE", default = Price(100))]
    pub input_price: Price,

    #[env("ASK_OUTPUT_PRICE", default = Price(500))]
    pub output_price: Price,

    #[env("ANTHROPIC_API_KEY")]
    key: Option<Secret>,
}

impl Ask {
    /// The key, unless it is missing or blank.
    pub fn key(&self) -> Option<&Secret> {
        self.key.as_ref().filter(|key| !key.0.is_empty())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    /// Works, but no page links to it.
    Preview,
    On,
}

impl Mode {
    pub fn current() -> Self {
        laravel::config().section::<Ask>().mode
    }

    pub fn answers(self) -> bool {
        self != Self::Off
    }

    /// Whether the pages link to the questions.
    pub fn is_public(self) -> bool {
        self == Self::On
    }
}

impl FromStr for Mode {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "off" => Ok(Self::Off),
            "preview" => Ok(Self::Preview),
            "on" => Ok(Self::On),
            _ => Err("use off, preview or on"),
        }
    }
}

/// What a token costs, in billionths of a dollar. The settings have the price of a million tokens in
/// dollars, as the provider publishes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Price(pub i64);

impl FromStr for Price {
    type Err = &'static str;

    /// Read digit by digit, because money is never a floating point number here.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        const WRONG: &str = "use dollars per million tokens, such as 0.10, with up to 3 decimal places";
        let (whole, fraction) = text.split_once('.').unwrap_or((text, "0"));
        let is_number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
        if !is_number(whole) || !is_number(fraction) || fraction.len() > 3 || whole.len() > 6 {
            return Err(WRONG);
        }

        format!("{whole}{fraction:0<3}").parse().map(Self).map_err(|_| WRONG)
    }
}

/// A setting that no message, log or debug output shows.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    /// Only for the header of the request.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl FromStr for Secret {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self(text.trim().to_owned()))
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("***")
    }
}

#[cfg(test)]
mod tests {
    use laravel::config::Env;

    use super::*;

    #[test]
    fn a_price_is_read_without_rounding() {
        for (text, price) in [("0.10", 100), ("0.5", 500), ("2", 2000), ("12.345", 12_345), ("0", 0)] {
            assert_eq!(text.parse(), Ok(Price(price)), "{text}");
        }
        for text in ["", ".", "0,10", "-1", "1.", ".5", "0.0001", "1e3", "9999999"] {
            assert!(text.parse::<Price>().is_err(), "{text}");
        }
    }

    #[test]
    fn it_is_off_and_without_a_key_until_told_otherwise() {
        let ask = Ask::from_env(&Env::from_iter([("ANTHROPIC_API_KEY", " ")]));

        assert_eq!(ask.mode, Mode::Off);
        assert_eq!((ask.daily_limit, ask.monthly_budget_cents), (300, 500));
        assert_eq!((ask.input_price, ask.output_price), (Price(100), Price(500)));
        assert!(ask.key().is_none());
    }

    #[test]
    fn an_unknown_mode_stops_the_start() {
        let env = Env::from_iter([("ASK_MODE", "yes")]);
        Ask::from_env(&env);

        assert!(env.validate().is_err());
    }

    #[test]
    fn the_key_is_never_shown() {
        let ask = Ask::from_env(&Env::from_iter([("ANTHROPIC_API_KEY", "chave-secreta")]));

        assert_eq!(ask.key().unwrap().reveal(), "chave-secreta");
        assert!(!format!("{ask:?}").contains("chave-secreta"));
    }
}
