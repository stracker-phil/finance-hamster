//! The filter field's matching, one rule for every list: case and accents don't count, the same as the page's
//! own `fold` (`src/lib/rank.ts`).

/// `text` in lower case without accents: `Müller Café` → `muller cafe`.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(base)
        .collect()
}

/// The letter without its accent, for the Latin letters that decompose into one; any other stays.
fn base(c: char) -> char {
    match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' => 'd',
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' => 'h',
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò'..='ö' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ţ' | 'ť' => 't',
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    }
}

/// The filter field's text, folded once.
pub struct Filter(String);

impl Filter {
    pub fn new(query: &str) -> Filter {
        Filter(fold(query.trim()))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether one of `fields` contains the filter; an empty filter keeps everything.
    pub fn keeps<'a>(&self, fields: impl IntoIterator<Item = &'a str>) -> bool {
        self.is_empty() || fields.into_iter().any(|f| fold(f).contains(&self.0))
    }
}

/// Whether one of `fields` contains `query`, folded; an empty query keeps everything.
pub fn matches<'a>(query: &str, fields: impl IntoIterator<Item = &'a str>) -> bool {
    Filter::new(query).keeps(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_ignores_case_and_accents() {
        for (text, expected) in [
            ("Müller Café", "muller cafe"),
            ("ÄÖÜ äöü", "aou aou"),
            ("Škoda Łódź", "skoda łodz"),
            ("Señor Çelik", "senor celik"),
            ("STREAMFLIX 7", "streamflix 7"),
            ("", ""),
        ] {
            assert_eq!(fold(text), expected, "{text:?}");
        }
    }

    #[test]
    fn an_empty_filter_keeps_everything_even_without_fields() {
        for query in ["", "   "] {
            let filter = Filter::new(query);
            assert!(filter.is_empty(), "{query:?}");
            assert!(filter.keeps(["Gym"]), "{query:?}");
            assert!(filter.keeps([]), "{query:?}");
        }
    }

    #[test]
    fn a_filter_keeps_what_contains_it_ignoring_case_and_accents() {
        for (query, fields, expected) in [
            ("muller", vec!["Café Müller"], true),
            ("MÜLLER", vec!["cafe muller"], true),
            ("cafe", vec!["Gym", "Café Linde"], true),
            ("  gym ", vec!["Gym"], true),
            ("yoga", vec!["Gym", "Café Linde"], false),
            ("yoga", vec![], false),
        ] {
            assert_eq!(
                Filter::new(query).keeps(fields.clone()),
                expected,
                "{query:?} {fields:?}"
            );
        }
    }

    #[test]
    fn matching_by_query_text_follows_the_filter() {
        assert!(matches("ÜBER", ["Uber Eats"]));
        assert!(!matches("lumen", ["Streamflix"]));
        assert!(matches("", ["Streamflix"]));
    }
}
