use std::collections::BTreeMap;

use serde::Deserialize;

macro_rules! names {
    ($locale:literal) => {
        ($locale, include_str!(concat!("brush_names/", $locale, ".json")))
    };
}

const CATALOGS: &[(&str, &str)] = &[
    names!("ar"),
    names!("bn"),
    names!("de"),
    names!("es-419"),
    names!("es-ES"),
    names!("fil"),
    names!("fr"),
    names!("hi"),
    names!("id"),
    names!("it"),
    names!("ja"),
    names!("ko"),
    names!("mr"),
    names!("ms"),
    names!("pa-Guru"),
    names!("pl"),
    names!("pt-BR"),
    names!("ru"),
    names!("sw"),
    names!("ta"),
    names!("te"),
    names!("th"),
    names!("tr"),
    names!("uk"),
    names!("ur"),
    names!("vi"),
    names!("zh-Hans"),
    names!("zh-Hant"),
];

#[derive(Default, Deserialize)]
pub(super) struct BrushNames {
    brushes: BTreeMap<String, String>,
    sets: BTreeMap<String, String>,
}

impl BrushNames {
    pub(super) fn for_languages(languages: &[String]) -> Self {
        for tag in super::locale_chain(languages).take_while(|tag| *tag != "en") {
            let tag = match tag {
                "es" => "es-419",
                "es-latn-es" => "es-es",
                _ => tag,
            };
            if let Some((_, catalog)) = CATALOGS.iter().find(|(locale, _)| locale.eq_ignore_ascii_case(tag)) {
                match serde_json::from_str(catalog) {
                    Ok(names) => return names,
                    Err(err) => log::error!("brush names for {tag}: {err}"),
                }
            }
        }
        Self::default()
    }

    pub(super) fn name(&self, source: &str, set: bool) -> String {
        let names = if set { &self.sets } else { &self.brushes };
        names.get(source).map_or_else(|| source.to_owned(), String::clone)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::brush_library::BUNDLED_BRUSH_NAMES;
    use crate::stock_library::{LEGACY_SET, shipped};

    #[test]
    fn catalogs_cover_shipped_brush_names() {
        let locales: BTreeSet<_> = CATALOGS.iter().map(|(locale, _)| *locale).collect();
        let expected: BTreeSet<_> = super::super::CATALOGS
            .iter()
            .map(|(locale, _)| *locale)
            .filter(|locale| *locale != "es")
            .chain(["es-419", "es-ES"])
            .collect();
        assert_eq!(locales, expected);
        let shipped = shipped();
        let sets: BTreeSet<_> = shipped
            .iter()
            .map(|set| set.name)
            .chain(std::iter::once(LEGACY_SET))
            .chain(BUNDLED_BRUSH_NAMES.values().map(|names| names.set.as_str()))
            .collect();
        let brushes: BTreeSet<_> = shipped
            .iter()
            .flat_map(|set| set.brushes.iter().map(|brush| brush.name.as_str()))
            .chain(BUNDLED_BRUSH_NAMES.values().flat_map(|names| names.brushes.iter().map(String::as_str)))
            .collect();
        for &(locale, text) in CATALOGS {
            let catalog: BrushNames = serde_json::from_str(text).unwrap();
            for (labels, source) in [(&catalog.sets, &sets), (&catalog.brushes, &brushes)] {
                let keys: BTreeSet<_> = labels.keys().map(String::as_str).collect();
                let missing: Vec<_> = source.difference(&keys).copied().collect();
                let unused: Vec<_> = keys.difference(source).copied().collect();
                assert!(missing.is_empty() && unused.is_empty(), "{locale}: missing {missing:?}, unused {unused:?}");
                assert!(labels.values().all(|text| !text.trim().is_empty()), "{locale}: empty name");
            }
        }
    }

    #[test]
    fn spanish_brush_names_follow_the_region() {
        for (locale, expected) in [("es-ES", "Rotuladores"), ("es-MX", "Marcadores"), ("es-419", "Marcadores")] {
            let names = BrushNames::for_languages(&[super::super::language_tag(locale)]);
            assert_eq!(names.name("Markers", true), expected);
        }
        let names = BrushNames::for_languages(&["en-us".to_owned(), "es-es".to_owned()]);
        assert_eq!(names.name("Markers", true), "Markers");
    }
}
