//! Which expenses were paid to the same supplier, given only the document and the name in them.

/// A document that starts this way doesn't belong to anyone. The Chamber uses some of them for
/// companies without a CNPJ, such as foreign ones, each shared by many suppliers.
const FICTITIOUS_START: &str = "000000000000";

/// What a document already cleaned by [`crate::privacy::supplier_document`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Document {
    Cnpj,
    MaskedCpf,
    Fictitious,
}

impl Document {
    #[must_use]
    pub fn of(document: &str) -> Self {
        if document.starts_with(FICTITIOUS_START) {
            Self::Fictitious
        } else if document.contains('*') {
            Self::MaskedCpf
        } else {
            Self::Cnpj
        }
    }

    /// Whether the document alone says who the supplier is. Different people may have the same
    /// masked CPF.
    #[must_use]
    pub fn identifies(self) -> bool {
        self == Self::Cnpj
    }
}

/// What two expenses must share to be of the same supplier. The name only matters when the document
/// isn't enough.
#[must_use]
pub fn key<'a>(document: &'a str, name: &'a str) -> (&'a str, Option<&'a str>) {
    (document, (!Document::of(document).identifies()).then_some(name.trim()))
}

/// The document as people read it, or `None` when it belongs to nobody.
#[must_use]
pub fn readable(document: &str) -> Option<String> {
    match Document::of(document) {
        Document::Fictitious => None,
        Document::Cnpj if document.len() == 14 && document.is_ascii() => Some(format!(
            "{}.{}.{}/{}-{}",
            &document[..2],
            &document[2..5],
            &document[5..8],
            &document[8..12],
            &document[12..]
        )),
        _ => Some(document.to_owned()),
    }
}

/// The part of a CNPJ that all the units of a company share.
#[must_use]
pub fn root(cnpj: &str) -> &str {
    cnpj.get(..8).unwrap_or(cnpj)
}

/// Whether a CNPJ is the one of the headquarters, and not of another unit of the company.
#[must_use]
pub fn is_headquarters(cnpj: &str) -> bool {
    cnpj.get(8..12) == Some("0001")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cnpj_is_enough_to_know_the_supplier() {
        assert_eq!(key("11222333000181", "LOJA A"), key("11222333000181", "LOJA B"));
        assert_eq!(readable("11222333000181").as_deref(), Some("11.222.333/0001-81"));
        assert_eq!(readable("12ABC34501DE35").as_deref(), Some("12.ABC.345/01DE-35"));
    }

    #[test]
    fn the_units_of_a_company_share_the_start_of_the_cnpj() {
        assert_eq!(root("11222333000181"), root("11222333001405"));
        assert_ne!(root("11222333000181"), root("11222334000181"));
        assert!(is_headquarters("11222333000181"));
        assert!(!is_headquarters("11222333001405"));
    }

    #[test]
    fn every_document_with_twelve_zeros_is_fictitious() {
        for end in ["00", "01", "02", "06", "07", "10", "99"] {
            let document = format!("000000000000{end}");

            assert_eq!(Document::of(&document), Document::Fictitious);
            assert_eq!(readable(&document), None);
            assert_ne!(key(&document, "LOJA A"), key(&document, "LOJA B"));
            assert_eq!(key(&document, "LOJA A"), key(&document, " LOJA A"));
        }
        assert_eq!(Document::of("00000000000191"), Document::Cnpj);
        assert_eq!(readable("00000000000191").as_deref(), Some("00.000.000/0001-91"));
    }

    #[test]
    fn a_masked_cpf_may_belong_to_several_people() {
        let document = "***.456.789-**";

        assert_eq!(Document::of(document), Document::MaskedCpf);
        assert_ne!(key(document, "PESSOA A"), key(document, "PESSOA B"));
        assert_eq!(readable(document).as_deref(), Some(document));
    }
}
