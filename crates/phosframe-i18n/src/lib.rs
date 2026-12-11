//! Runtime-switchable localization backed by Fluent (.ftl) files.
//! The files live in `i18n/`; they are embedded at build time and can be
//! overridden by an `i18n/` folder next to the executable.

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Lang {
    Hu,
    En,
    De,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::Hu, Lang::En, Lang::De];

    pub fn code(self) -> &'static str {
        match self {
            Lang::Hu => "hu",
            Lang::En => "en",
            Lang::De => "de",
        }
    }

    /// Native name, shown in the language picker regardless of the UI language.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::Hu => "Magyar",
            Lang::En => "English",
            Lang::De => "Deutsch",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == code)
    }

    pub fn detect_system() -> Lang {
        let locale = sys_locale::get_locale().unwrap_or_default().to_lowercase();
        if locale.starts_with("hu") {
            Lang::Hu
        } else if locale.starts_with("de") {
            Lang::De
        } else {
            Lang::En
        }
    }

    fn embedded(self) -> &'static str {
        match self {
            Lang::Hu => include_str!("../../../i18n/hu/app.ftl"),
            Lang::En => include_str!("../../../i18n/en/app.ftl"),
            Lang::De => include_str!("../../../i18n/de/app.ftl"),
        }
    }
}

pub struct I18n {
    bundles: HashMap<Lang, FluentBundle<FluentResource>>,
    pub lang: Lang,
}

impl I18n {
    /// Bundles from embedded sources only (the installer uses its own `setup.ftl`).
    pub fn embedded(lang: Lang, source: fn(Lang) -> &'static str) -> Self {
        let mut bundles = HashMap::new();
        for l in Lang::ALL {
            let resource = FluentResource::try_new(source(l).to_owned()).unwrap_or_else(|(r, _)| r);
            let mut bundle = FluentBundle::new(vec![l.code().parse().expect("valid language id")]);
            bundle.set_use_isolating(false);
            let _ = bundle.add_resource(resource);
            bundles.insert(l, bundle);
        }
        Self { bundles, lang }
    }

    pub fn new(lang: Lang) -> Self {
        let override_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("i18n")));
        let mut bundles = HashMap::new();
        for l in Lang::ALL {
            let source = override_dir
                .as_ref()
                .and_then(|d| read_override(&d.join(l.code()).join("app.ftl")))
                .unwrap_or_else(|| l.embedded().to_owned());
            let resource = match FluentResource::try_new(source) {
                Ok(r) => r,
                Err((r, errors)) => {
                    eprintln!("i18n: {} parse errors in {}.ftl", errors.len(), l.code());
                    r
                }
            };
            let langid = l.code().parse().expect("valid language id");
            let mut bundle = FluentBundle::new(vec![langid]);
            bundle.set_use_isolating(false);
            if let Err(errors) = bundle.add_resource(resource) {
                eprintln!("i18n: {} duplicate keys in {}.ftl", errors.len(), l.code());
            }
            bundles.insert(l, bundle);
        }
        Self { bundles, lang }
    }

    pub fn t(&self, key: &str) -> String {
        self.format(key, None)
    }

    pub fn ta(&self, key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
        let mut fa = FluentArgs::new();
        for (k, v) in args {
            fa.set(*k, v.clone());
        }
        self.format(key, Some(&fa))
    }

    fn format(&self, key: &str, args: Option<&FluentArgs<'_>>) -> String {
        // Fall back to English, then to the key itself, so a missing string is visible but never fatal.
        for lang in [self.lang, Lang::En] {
            let bundle = &self.bundles[&lang];
            if let Some(pattern) = bundle.get_message(key).and_then(|m| m.value()) {
                let mut errors = vec![];
                return bundle
                    .format_pattern(pattern, args, &mut errors)
                    .into_owned();
            }
        }
        key.to_owned()
    }
}

/// Largest translation file read from next to the program; the shipped ones are about 35 KB.
const MAX_OVERRIDE: u64 = 1024 * 1024;

/// A translation file next to the program, if it is there and not larger than [`MAX_OVERRIDE`]
/// (a large file copied there by mistake is not read: the built-in translation is used).
fn read_override(path: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let mut s = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_OVERRIDE + 1)
        .read_to_string(&mut s)
        .ok()?;
    if s.len() as u64 > MAX_OVERRIDE {
        eprintln!(
            "i18n: {} is too large, using the built-in text",
            path.display()
        );
        return None;
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn keys(src: &str) -> BTreeSet<String> {
        src.lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with(' ') && l.contains(" = "))
            .map(|l| l.split(" = ").next().unwrap().trim().to_owned())
            .collect()
    }

    #[test]
    fn oversized_override_is_not_read() {
        let p = std::env::temp_dir().join(format!("sl-ftl-{}.ftl", std::process::id()));
        std::fs::write(&p, "app-title = X").unwrap();
        let small = read_override(&p);
        std::fs::write(&p, vec![b'#'; MAX_OVERRIDE as usize + 1]).unwrap();
        let big = read_override(&p);
        let _ = std::fs::remove_file(&p);
        assert_eq!(small.as_deref(), Some("app-title = X"));
        assert_eq!(big, None);
    }

    #[test]
    fn all_languages_have_the_same_keys() {
        let en = keys(Lang::En.embedded());
        for l in [Lang::Hu, Lang::De] {
            let other = keys(l.embedded());
            let missing: Vec<_> = en.difference(&other).collect();
            let extra: Vec<_> = other.difference(&en).collect();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "{}: missing {missing:?}, extra {extra:?}",
                l.code()
            );
        }
    }

    #[test]
    fn files_parse_and_format_with_arguments() {
        for l in Lang::ALL {
            assert!(
                FluentResource::try_new(l.embedded().to_owned()).is_ok(),
                "{} has syntax errors",
                l.code()
            );
            let mut i = I18n::new(l);
            i.lang = l;
            let s = i.ta(
                "capture-done",
                &[
                    ("width", FluentValue::from(10)),
                    ("height", FluentValue::from(20)),
                ],
            );
            assert!(s.contains("10") && s.contains("20"), "{s}");
        }
    }
}
