//! Which form of a count key a number takes. A rule maps a whole number to a
//! category; a catalog names its rule, and each count key holds one form per
//! category the rule can give. Counts are whole numbers, so only integer
//! behaviour is modelled. A language whose rule exists costs no code; a new
//! rule is one arm here and its category list.

/// A form's category, as a catalog writes it in `key[category]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl Category {
    pub fn parse(name: &str) -> Option<Category> {
        Some(match name {
            "zero" => Category::Zero,
            "one" => Category::One,
            "two" => Category::Two,
            "few" => Category::Few,
            "many" => Category::Many,
            "other" => Category::Other,
            _ => return None,
        })
    }
}

/// A language's plural rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluralRule {
    /// 1 is one; everything else, 0 included, is other.
    One,
    /// 0 and 1 are one.
    OneWithZero,
    /// Every number is other.
    None,
}

impl PluralRule {
    pub fn parse(name: &str) -> Option<PluralRule> {
        Some(match name {
            "one" => PluralRule::One,
            "one_with_zero" => PluralRule::OneWithZero,
            "none" => PluralRule::None,
            _ => return None,
        })
    }

    pub fn category(self, count: u64) -> Category {
        match self {
            PluralRule::One if count == 1 => Category::One,
            PluralRule::OneWithZero if count <= 1 => Category::One,
            _ => Category::Other,
        }
    }

    /// Every category the rule gives, so every one a count key must have.
    pub fn categories(self) -> &'static [Category] {
        match self {
            PluralRule::One | PluralRule::OneWithZero => &[Category::One, Category::Other],
            PluralRule::None => &[Category::Other],
        }
    }

    /// Whether `category` holds exactly one number, so a form for it may
    /// leave `{count}` out.
    pub fn is_single_number(self, category: Category) -> bool {
        (0..=10_000u64)
            .filter(|count| self.category(*count) == category)
            .take(2)
            .count()
            == 1
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Category, PluralRule};

    #[test]
    fn english_counts_zero_as_other_and_french_as_one() {
        assert_eq!(PluralRule::One.category(0), Category::Other);
        assert_eq!(PluralRule::One.category(1), Category::One);
        assert_eq!(PluralRule::One.category(2), Category::Other);
        assert_eq!(PluralRule::OneWithZero.category(0), Category::One);
        assert_eq!(PluralRule::OneWithZero.category(1), Category::One);
        assert_eq!(PluralRule::OneWithZero.category(2), Category::Other);
        assert_eq!(PluralRule::None.category(1), Category::Other);
    }

    #[test]
    fn only_a_category_of_one_number_may_drop_the_count() {
        assert!(PluralRule::One.is_single_number(Category::One));
        assert!(!PluralRule::OneWithZero.is_single_number(Category::One));
        assert!(!PluralRule::One.is_single_number(Category::Other));
    }

    #[test]
    fn every_rule_gives_exactly_its_categories() {
        for rule in [PluralRule::One, PluralRule::OneWithZero, PluralRule::None] {
            for count in 0..2000 {
                assert!(rule.categories().contains(&rule.category(count)));
            }
            for category in rule.categories() {
                assert!((0..2000).any(|count| rule.category(count) == *category));
            }
        }
    }
}
