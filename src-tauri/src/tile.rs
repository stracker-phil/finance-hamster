//! The colored letter tiles of accounts and subscriptions.

/// How many tile colors there are (`acct-0` to `acct-5` in `statements.css`).
pub const TONES: i64 = 6;

/// The tile color of the account at `index` in the account list.
pub fn tone(index: usize) -> i64 {
    (index as i64).rem_euclid(TONES)
}

/// The tile's letter: the name's first letter or digit, upper case; empty for none.
pub fn letter(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tone_cycles_through_the_six_colors() {
        for (index, expected) in [(0, 0), (1, 1), (5, 5), (6, 0), (7, 1), (20, 2)] {
            assert_eq!(tone(index), expected, "{index}");
        }
    }

    #[test]
    fn letters_are_the_first_letter_or_digit_in_upper_case() {
        for (name, expected) in [
            ("Streamflix", "S"),
            ("lumen AI", "L"),
            ("  7 Days", "7"),
            ("- élan", "É"),
            ("ß", "SS"),
            ("", ""),
            ("--", ""),
        ] {
            assert_eq!(letter(name), expected, "{name:?}");
        }
    }
}
