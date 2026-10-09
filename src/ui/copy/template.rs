//! Filling a sentence's named placeholders: `{name}` in the template takes
//! the value named `name`. The whole sentence stays one piece of copy, so
//! its words can move around the values.

/// `template` with each `{name}` replaced by its value from `values`. A
/// placeholder without a value stays as written.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::with_capacity(template.len() + 32);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        filled.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let value = after.find('}').and_then(|close| {
            let name = &after[..close];
            values
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value, close))
        });
        match value {
            Some((value, close)) => {
                filled.push_str(value);
                rest = &after[close + 1..];
            }
            None => {
                filled.push('{');
                rest = after;
            }
        }
    }
    filled.push_str(rest);
    filled
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::fill;

    #[test]
    fn each_placeholder_takes_its_named_value_wherever_it_stands() {
        let values = [("chord", "Ctrl+K"), ("what", "opens Start")];
        assert_eq!(
            fill("{chord} already {what}.", &values),
            "Ctrl+K already opens Start."
        );
        assert_eq!(fill("{what}: {chord}", &values), "opens Start: Ctrl+K");
        assert_eq!(fill("No placeholder.", &values), "No placeholder.");
    }

    #[test]
    fn an_unknown_or_unclosed_placeholder_stays_as_written() {
        assert_eq!(fill("{missing} and {", &[("name", "x")]), "{missing} and {");
        assert_eq!(fill("{name}{name}", &[("name", "x")]), "xx");
    }
}
