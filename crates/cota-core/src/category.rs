/// How the site groups the Chamber's expense codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Publicity,
    AirTravel,
    OfficialMissionTravel,
    VehicleRental,
    SupportOffice,
    Fuel,
    Other,
}

/// Every expense code the specification assigns to a category.
pub const ASSIGNED_CODES: [(i32, Category); 22] = [
    (1, Category::SupportOffice),
    (3, Category::Fuel),
    (4, Category::Other),
    (5, Category::Publicity),
    (8, Category::Other),
    (9, Category::AirTravel),
    (10, Category::Other),
    (11, Category::Other),
    (12, Category::Other),
    (13, Category::Other),
    (14, Category::Other),
    (40, Category::Other),
    (119, Category::Other),
    (120, Category::VehicleRental),
    (121, Category::Other),
    (122, Category::Other),
    (123, Category::Other),
    (137, Category::Other),
    (145, Category::Other),
    (996, Category::OfficialMissionTravel),
    (998, Category::AirTravel),
    (999, Category::AirTravel),
];

impl Category {
    pub const ALL: [Self; 7] = [
        Self::Publicity,
        Self::AirTravel,
        Self::OfficialMissionTravel,
        Self::VehicleRental,
        Self::SupportOffice,
        Self::Fuel,
        Self::Other,
    ];

    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|category| category.as_str() == code)
    }

    /// The category of a code. The Chamber may create new codes, which count as other expenses.
    #[must_use]
    pub fn of(code: i32) -> Self {
        assigned(code).unwrap_or(Self::Other)
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Publicity => "publicity",
            Self::AirTravel => "air_travel",
            Self::OfficialMissionTravel => "official_mission_travel",
            Self::VehicleRental => "vehicle_rental",
            Self::SupportOffice => "support_office",
            Self::Fuel => "fuel",
            Self::Other => "other",
        }
    }
}

/// Whether the specification assigns the code to a category.
#[must_use]
pub fn is_known(code: i32) -> bool {
    assigned(code).is_some()
}

fn assigned(code: i32) -> Option<Category> {
    ASSIGNED_CODES
        .iter()
        .find(|(assigned, _)| *assigned == code)
        .map(|(_, category)| *category)
}

#[cfg(test)]
mod tests {
    use super::{Category, is_known};

    #[test]
    fn only_the_listed_codes_are_known() {
        assert!([1, 3, 5, 9, 120, 145, 996, 998, 999].into_iter().all(is_known));
        assert!(![0, 2, 997, 1000].into_iter().any(is_known));
    }

    #[test]
    fn stored_codes_are_read_back() {
        for (index, category) in Category::ALL.into_iter().enumerate() {
            assert_eq!(Category::from_code(category.as_str()), Some(category));
            assert_eq!(category as usize, index);
        }
        assert_eq!(Category::from_code("travel"), None);
    }

    #[test]
    fn codes_are_grouped_and_unknown_ones_count_as_other() {
        for code in [9, 998, 999] {
            assert_eq!(Category::of(code), Category::AirTravel);
        }
        assert_eq!(Category::of(996), Category::OfficialMissionTravel);
        assert_eq!(Category::of(5), Category::Publicity);
        assert_eq!(Category::of(120), Category::VehicleRental);
        assert_eq!(Category::of(1), Category::SupportOffice);
        assert_eq!(Category::of(3), Category::Fuel);
        assert_eq!(Category::of(145), Category::Other);
        assert_eq!(Category::of(777), Category::Other);
    }
}
