//! The keys code looks text up by, one const per piece of text beside the
//! surface that shows it. A key's kind fixes how it is looked up: plain text,
//! a template whose placeholders bind in the declared order, or a count that
//! picks its form by number. The arity is the compiler's to check; the key
//! names and placeholder names are checked against `locales/en.txt` by a
//! source scan, so each constructor takes literals only.

/// A piece of text with no placeholder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextKey(&'static str);

impl TextKey {
    pub const fn new(key: &'static str) -> TextKey {
        TextKey(key)
    }

    pub const fn key(self) -> &'static str {
        self.0
    }
}

/// A menu label with an access key, written with `&` before its letter: only
/// the keys of a `[winx]` section, which copy Windows' own menu, and read
/// only through `Catalog::access_label`, so a raw `&` never draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AccessKey(&'static str);

impl AccessKey {
    pub const fn new(key: &'static str) -> AccessKey {
        AccessKey(key)
    }

    pub const fn key(self) -> &'static str {
        self.0
    }
}

/// A sentence with `N` named placeholders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TemplateKey<const N: usize> {
    key: &'static str,
    names: [&'static str; N],
}

impl<const N: usize> TemplateKey<N> {
    pub const fn new(key: &'static str, names: [&'static str; N]) -> TemplateKey<N> {
        TemplateKey { key, names }
    }

    pub const fn key(self) -> &'static str {
        self.key
    }

    pub const fn names(self) -> [&'static str; N] {
        self.names
    }
}

/// A sentence whose form follows `{count}`, with `N` further placeholders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PluralKey<const N: usize> {
    key: &'static str,
    names: [&'static str; N],
}

impl<const N: usize> PluralKey<N> {
    pub const fn new(key: &'static str, names: [&'static str; N]) -> PluralKey<N> {
        PluralKey { key, names }
    }

    pub const fn key(self) -> &'static str {
        self.key
    }

    pub const fn names(self) -> [&'static str; N] {
        self.names
    }
}
