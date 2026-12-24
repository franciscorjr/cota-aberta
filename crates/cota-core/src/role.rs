//! Roles that may add an amount to a deputy's quota.

use crate::period::Date;

/// The codes the database and the site use, whatever the Chamber calls them.
macro_rules! codes {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $code:literal,)+ }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            $($variant,)+
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            #[must_use]
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $code,)+
                }
            }

            #[must_use]
            pub fn from_code(code: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|value| value.as_str() == code)
            }
        }
    };
}

codes!(Role {
    Leader => "leader",
    ViceLeader => "vice_leader",
    FirstViceLeader => "first_vice_leader",
    Representative => "representative",
    Chair => "chair",
    ViceChair => "vice_chair",
    FirstViceChair => "first_vice_chair",
    SecondViceChair => "second_vice_chair",
    ThirdViceChair => "third_vice_chair",
    FirstSubstituteSecretary => "first_substitute_secretary",
    SecondSubstituteSecretary => "second_substitute_secretary",
    ThirdSubstituteSecretary => "third_substitute_secretary",
    FourthSubstituteSecretary => "fourth_substitute_secretary",
});

codes!(
    /// A party and a bloc may have the same name, so the name alone doesn't identify the place.
    BodyType {
        Party => "party",
        Bloc => "bloc",
        Majority => "majority",
        Minority => "minority",
        Government => "government",
        Opposition => "opposition",
        Committee => "committee",
        Board => "board",
    }
);

/// What a leadership title of the Chamber means for the quota.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leadership {
    Counts(Role, BodyType),
    /// Known, and doesn't add to the quota.
    Excluded,
    /// In neither list, so a person must look at it.
    Unknown,
}

/// Reads a title and the kind of group it belongs to, such as `Líder` and `Maioria na CD`.
#[must_use]
pub fn leadership(title: &str, group: &str) -> Leadership {
    let body_type = match group {
        "Partido Político" => BodyType::Party,
        "Bloco Parlamentar" => BodyType::Bloc,
        "Maioria na CD" | "Maioria no CN" => BodyType::Majority,
        "Minoria na CD" | "Minoria no CN" => BodyType::Minority,
        "Governo na CD" | "Governo no CN" => BodyType::Government,
        "Oposição na CD" | "Oposição no CN" => BodyType::Opposition,
        _ => return Leadership::Unknown,
    };

    match (title, body_type) {
        ("Líder", _) => Leadership::Counts(Role::Leader, body_type),
        ("Vice-Líder", _) => Leadership::Counts(Role::ViceLeader, body_type),
        ("1º Vice-Líder", _) => Leadership::Counts(Role::FirstViceLeader, body_type),
        ("Representante", BodyType::Party) => Leadership::Counts(Role::Representative, body_type),
        ("Presidente", BodyType::Party | BodyType::Bloc) | ("Líder Administrativo", _) => Leadership::Excluded,
        _ => Leadership::Unknown,
    }
}

/// The role of a permanent committee's member, if it counts. The caller knows which committees
/// are permanent.
#[must_use]
pub fn committee_role(title: &str) -> Option<Role> {
    Some(match title {
        "Presidente" => Role::Chair,
        "Vice-Presidente" => Role::ViceChair,
        "1º Vice-Presidente" => Role::FirstViceChair,
        "2º Vice-Presidente" => Role::SecondViceChair,
        "3º Vice-Presidente" => Role::ThirdViceChair,
        _ => return None,
    })
}

/// The role of a member of the Chamber's board, if it counts. Only substitutes do.
#[must_use]
pub fn board_role(title: &str) -> Option<Role> {
    Some(match title {
        "1º Suplente de Secretário" => Role::FirstSubstituteSecretary,
        "2º Suplente de Secretário" => Role::SecondSubstituteSecretary,
        "3º Suplente de Secretário" => Role::ThirdSubstituteSecretary,
        "4º Suplente de Secretário" => Role::FourthSubstituteSecretary,
        _ => return None,
    })
}

/// The first and the last day of a role, which is open when it has no last day.
pub type Days = (Date, Option<Date>);

/// Joins stretches that overlap or touch, in order.
#[must_use]
pub fn merge(mut stretches: Vec<Days>) -> Vec<Days> {
    stretches.sort_unstable();

    let mut merged: Vec<Days> = Vec::new();
    for (first_day, last_day) in stretches {
        match merged.last_mut() {
            Some((_, last)) if last.is_none_or(|last| first_day <= last.next()) => {
                // An open stretch has no end, so it wins...
                *last = last.zip(last_day).map(|(left, right)| left.max(right));
            }
            _ => merged.push((first_day, last_day)),
        }
    }

    merged
}

#[cfg(test)]
mod tests {
    use super::{BodyType, Leadership, Role, board_role, committee_role, leadership, merge};
    use crate::period::Date;

    #[test]
    fn every_listed_leadership_counts() {
        for (group, body_type) in [
            ("Partido Político", BodyType::Party),
            ("Bloco Parlamentar", BodyType::Bloc),
            ("Maioria na CD", BodyType::Majority),
            ("Maioria no CN", BodyType::Majority),
            ("Minoria na CD", BodyType::Minority),
            ("Minoria no CN", BodyType::Minority),
            ("Governo na CD", BodyType::Government),
            ("Governo no CN", BodyType::Government),
            ("Oposição na CD", BodyType::Opposition),
            ("Oposição no CN", BodyType::Opposition),
        ] {
            for (title, role) in [
                ("Líder", Role::Leader),
                ("Vice-Líder", Role::ViceLeader),
                ("1º Vice-Líder", Role::FirstViceLeader),
            ] {
                assert_eq!(leadership(title, group), Leadership::Counts(role, body_type));
            }
        }
        assert_eq!(
            leadership("Representante", "Partido Político"),
            Leadership::Counts(Role::Representative, BodyType::Party)
        );
    }

    #[test]
    fn excluded_titles_are_told_apart_from_unknown_ones() {
        for (title, group) in [
            ("Presidente", "Partido Político"),
            ("Presidente", "Bloco Parlamentar"),
            ("Líder Administrativo", "Partido Político"),
        ] {
            assert_eq!(leadership(title, group), Leadership::Excluded);
        }
        for (title, group) in [
            ("Título Inventado", "Partido Político"),
            ("Representante", "Bloco Parlamentar"),
            ("Presidente", "Maioria na CD"),
            ("Líder", "Grupo Inventado"),
        ] {
            assert_eq!(leadership(title, group), Leadership::Unknown);
        }
    }

    #[test]
    fn committees_and_the_board_have_their_own_titles() {
        assert_eq!(committee_role("Presidente"), Some(Role::Chair));
        assert_eq!(committee_role("Vice-Presidente"), Some(Role::ViceChair));
        assert_eq!(committee_role("1º Vice-Presidente"), Some(Role::FirstViceChair));
        assert_eq!(committee_role("2º Vice-Presidente"), Some(Role::SecondViceChair));
        assert_eq!(committee_role("3º Vice-Presidente"), Some(Role::ThirdViceChair));
        for title in ["Titular", "Suplente", "Relator", "Coordenador"] {
            assert_eq!(committee_role(title), None);
        }

        for (title, role) in [
            ("1º Suplente de Secretário", Role::FirstSubstituteSecretary),
            ("2º Suplente de Secretário", Role::SecondSubstituteSecretary),
            ("3º Suplente de Secretário", Role::ThirdSubstituteSecretary),
            ("4º Suplente de Secretário", Role::FourthSubstituteSecretary),
        ] {
            assert_eq!(board_role(title), Some(role));
        }
        for title in ["Presidente", "1º Vice-Presidente", "1º Secretário"] {
            assert_eq!(board_role(title), None);
        }
    }

    #[test]
    fn codes_are_read_back() {
        for role in Role::ALL {
            assert_eq!(Role::from_code(role.as_str()), Some(*role));
        }
        for body_type in BodyType::ALL {
            assert_eq!(BodyType::from_code(body_type.as_str()), Some(*body_type));
        }
        assert_eq!(Role::from_code("other"), None);
    }

    #[test]
    fn stretches_that_touch_or_overlap_become_one() {
        let day = |day| Date::new(2025, 3, day);

        assert_eq!(
            merge(vec![
                (day(20), None),
                (day(1), Some(day(5))),
                (day(1), Some(day(5))),   // the same record, twice
                (day(6), Some(day(8))),   // the next day
                (day(8), Some(day(9))),   // the same day
                (day(2), Some(day(3))),   // inside
                (day(11), Some(day(12))), // a day apart
                (day(25), Some(day(26))), // after an open one
            ]),
            [(day(1), Some(day(9))), (day(11), Some(day(12))), (day(20), None),]
        );
        assert_eq!(merge(vec![(day(1), None), (day(1), Some(day(2)))]), [(day(1), None)]);
    }
}
