use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, RwLock};

mod arabic;
mod bengali;
mod brazilian_portuguese;
mod brush_names;
mod french;
mod german;
mod hindi;
mod indonesian;
mod italian;
mod japanese;
mod korean;
mod malay;
mod marathi;
mod polish;
mod punjabi;
mod russian;
mod simplified_chinese;
mod spanish;
mod swahili;
mod tagalog;
mod tamil;
mod telugu;
mod thai;
mod traditional_chinese;
mod turkish;
mod ukrainian;
mod urdu;
mod vietnamese;

// The English text at each call site is the fallback and the catalog key.
// Each catalog is a language tag and its English-to-translated pairs.
type Messages = [(&'static str, &'static str)];
type Catalog = (&'static str, &'static Messages);
const CATALOGS: &[Catalog] = &[
    ("ar", arabic::MESSAGES),
    ("bn", bengali::MESSAGES),
    ("de", german::MESSAGES),
    ("es", spanish::MESSAGES),
    ("fil", tagalog::MESSAGES),
    ("fr", french::MESSAGES),
    ("hi", hindi::MESSAGES),
    ("id", indonesian::MESSAGES),
    ("it", italian::MESSAGES),
    ("ja", japanese::MESSAGES),
    ("ko", korean::MESSAGES),
    ("mr", marathi::MESSAGES),
    ("ms", malay::MESSAGES),
    ("pa-Guru", punjabi::MESSAGES),
    ("pl", polish::MESSAGES),
    ("pt-BR", brazilian_portuguese::MESSAGES),
    ("ru", russian::MESSAGES),
    ("sw", swahili::MESSAGES),
    ("ta", tamil::MESSAGES),
    ("te", telugu::MESSAGES),
    ("th", thai::MESSAGES),
    ("tr", turkish::MESSAGES),
    ("uk", ukrainian::MESSAGES),
    ("ur", urdu::MESSAGES),
    ("vi", vietnamese::MESSAGES),
    ("zh-Hans", simplified_chinese::MESSAGES),
    ("zh-Hant", traditional_chinese::MESSAGES),
];

#[derive(Default)]
struct Language {
    preferred: Vec<String>,
    messages: HashMap<&'static str, &'static str>,
    brush_names: brush_names::BrushNames,
}

static LANGUAGE: LazyLock<RwLock<Language>> = LazyLock::new(Default::default);

pub(crate) fn language_tag(tag: &str) -> String {
    let tag = tag.split(['.', '@']).next().unwrap_or_default().replace('_', "-").to_ascii_lowercase();
    let (language, suffix) = tag.split_at(tag.find('-').unwrap_or(tag.len()));
    match language {
        "in" => format!("id{suffix}"),
        "tl" => format!("fil{suffix}"),
        _ => tag,
    }
}

// Prefer a regional or script-specific match before its parent language.
pub(crate) fn locale_chain(languages: &[String]) -> impl Iterator<Item = &str> {
    languages.iter().flat_map(|tag| {
        let mut parts = tag.split('-');
        let language = parts.next();
        let script = match (language, parts.next()) {
            (Some("pa"), None | Some("in")) => Some("pa-guru"),
            (Some("zh"), None | Some("cn" | "sg" | "my")) => Some("zh-hans"),
            (Some("zh"), Some("tw" | "hk" | "mo")) => Some("zh-hant"),
            _ => None,
        };
        let parents = std::iter::successors(Some(tag.as_str()), |tag| tag.rsplit_once('-').map(|(parent, _)| parent));
        parents.flat_map(move |parent| script.filter(|_| Some(parent) == language).into_iter().chain([parent]))
    })
}

pub(crate) fn with_languages<T>(read: impl FnOnce(&[String]) -> T) -> T {
    read(&LANGUAGE.read().unwrap_or_else(|e| e.into_inner()).preferred)
}

fn catalogs(languages: &[String], available: &'static [Catalog]) -> impl Iterator<Item = Catalog> {
    locale_chain(languages)
        .take_while(|tag| *tag != "en")
        .filter_map(|tag| available.iter().copied().find(|(locale, _)| locale.eq_ignore_ascii_case(tag)))
}

/// The first available language, for choosing a desktop font that matches its script.
pub fn app_language() -> &'static str {
    with_languages(|languages| catalogs(languages, CATALOGS).next().map_or("en", |(language, _)| language))
}

#[uniffi::export]
pub fn configure_app_language(preferred: Vec<String>) -> HashMap<String, String> {
    let preferred = preferred.iter().map(|tag| language_tag(tag)).filter(|tag| !tag.is_empty()).collect::<Vec<_>>();
    let mut messages = HashMap::new();
    for (_, catalog) in catalogs(&preferred, CATALOGS) {
        for &(key, text) in catalog {
            messages.entry(key).or_insert(text);
        }
    }
    let native = messages.iter().map(|(&key, &text)| (key.to_owned(), text.to_owned())).collect();
    let brush_names = brush_names::BrushNames::for_languages(&preferred);
    *LANGUAGE.write().unwrap_or_else(|e| e.into_inner()) = Language { preferred, messages, brush_names };
    native
}

pub fn tr(source: &str) -> &str {
    tr_key(source, source)
}

pub(crate) fn stock_brush_name(source: &str, set: bool) -> String {
    LANGUAGE.read().unwrap_or_else(|e| e.into_inner()).brush_names.name(source, set)
}

pub(crate) fn default_library_suffix(name: &str) -> Option<&str> {
    let source = crate::brush_libraries::STOCK_NAME;
    std::iter::once(source)
        .chain(
            CATALOGS
                .iter()
                .filter_map(|(_, messages)| messages.iter().find_map(|&(key, value)| (key == source).then_some(value))),
        )
        .find_map(|base| {
            name.strip_prefix(base).filter(|suffix| {
                suffix.is_empty() || suffix.strip_prefix(' ').is_some_and(|number| number.parse::<u32>().is_ok())
            })
        })
}

pub(crate) fn tr_key<'a>(key: &str, source: &'a str) -> &'a str {
    LANGUAGE.read().unwrap_or_else(|e| e.into_inner()).messages.get(key).copied().unwrap_or(source)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PluginMessages(Arc<BTreeMap<String, BTreeMap<String, String>>>);

pub(crate) const PLUGIN_TEMPLATE: &str = "@procraft:i18n:";

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum PluginArgument {
    Value(String),
    Message { message: String },
    Messages { messages: Vec<String> },
}

impl PluginMessages {
    pub(crate) fn new(locales: BTreeMap<String, BTreeMap<String, String>>) -> Option<Self> {
        let mut catalogs = BTreeMap::new();
        for (tag, messages) in locales {
            let tag = language_tag(&tag);
            let mut parts = tag.split('-');
            if !parts
                .next()
                .is_some_and(|part| (2..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphabetic()))
                || !parts.all(|part| (1..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric()))
                || messages.iter().any(|(key, text)| {
                    [key, text].into_iter().any(|s| {
                        s.trim().is_empty() || s.chars().count() > 400 || s.chars().any(|c| c.is_control() && c != '\n')
                    })
                })
                || catalogs.insert(tag, messages).is_some()
            {
                return None;
            }
        }
        Some(Self(Arc::new(catalogs)))
    }

    pub(crate) fn lookup(&self, languages: &[String], source: &str) -> Option<&str> {
        locale_chain(languages)
            .take_while(|tag| *tag != "en")
            .find_map(|tag| self.0.get(tag)?.get(source).map(String::as_str))
    }

    pub(crate) fn apply(&self, languages: &[String], text: &mut String) {
        if let Some((source, args)) = text
            .strip_prefix(PLUGIN_TEMPLATE)
            .and_then(|json| serde_json::from_str::<(String, Vec<PluginArgument>)>(json).ok())
        {
            if source.chars().count() > 400 || args.len() > 16 {
                text.clear();
                return;
            }
            let template = self.lookup(languages, &source).unwrap_or(&source);
            *text = format_message(template, |name, to| {
                match name.parse::<usize>().ok().and_then(|i| args.get(i)) {
                    Some(PluginArgument::Value(value)) => to.extend(value.chars().take(400)),
                    Some(PluginArgument::Message { message }) => {
                        to.push_str(self.lookup(languages, message).unwrap_or(message));
                    }
                    Some(PluginArgument::Messages { messages }) => {
                        for (i, message) in messages.iter().take(16).enumerate() {
                            if i != 0 {
                                to.push_str(", ");
                            }
                            to.push_str(self.lookup(languages, message).unwrap_or(message));
                        }
                    }
                    None => return false,
                }
                true
            });
        } else if !text.starts_with('@')
            && let Some(message) = self.lookup(languages, text)
        {
            *text = message.to_owned();
        }
    }
}

pub fn trf(source: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    use std::fmt::Write as _;

    format_message(tr(source), |name, to| {
        args.iter().find(|(key, _)| *key == name).is_some_and(|(_, value)| write!(to, "{value}").is_ok())
    })
}

fn format_message(template: &str, mut append: impl FnMut(&str, &mut String) -> bool) -> String {
    let mut message = String::new();
    let mut rest = template;
    while let Some((before, argument)) = rest.split_once('{') {
        message.push_str(before);
        let Some((name, after)) = argument.split_once('}') else {
            message.push('{');
            message.push_str(argument);
            return message;
        };
        if !append(name, &mut message) {
            message.push('{');
            message.push_str(name);
            message.push('}');
        }
        rest = after;
    }
    message.push_str(rest);
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_chain_prefers_region_and_respects_english_fallback() {
        let tags = ["es_MX.UTF-8", "en-GB", "de"].map(language_tag);
        let available: &[Catalog] =
            &[("es", &[("one", "uno")]), ("es-mx", &[("one", "uno (MX)")]), ("de", &[("one", "eins")])];
        let messages =
            catalogs(&tags, available).map(|(_, catalog)| catalog.first().map(|entry| entry.1)).collect::<Vec<_>>();
        assert_eq!(messages, [Some("uno (MX)"), Some("uno")]);
    }

    #[test]
    fn regional_arabic_uses_the_app_catalog() {
        let tags = ["ar_EG.UTF-8", "en-GB"].map(language_tag);
        let (_, ar) = catalogs(&tags, CATALOGS).next().unwrap();
        let (_, copy) = ar.iter().find(|(source, _)| *source == "Copy the layer").unwrap();
        let (_, share) = ar.iter().find(|(source, _)| *source == "Share as {0}").unwrap();
        assert_eq!(*copy, "نسخ الطبقة");
        assert_eq!(
            format_message(share, |_, to| {
                to.push_str("PNG");
                true
            }),
            "مشاركة بتنسيق PNG"
        );
    }

    #[test]
    fn bangladesh_and_india_use_the_bengali_catalog() {
        for preferred in ["bn_BD.UTF-8", "bn-IN"] {
            let tags = [preferred, "en-GB"].map(language_tag);
            let (_, catalog) = catalogs(&tags, CATALOGS).next().unwrap();
            let (_, layer) = catalog.iter().find(|(source, _)| *source == "Layer").unwrap();
            let (_, saved) = catalog.iter().find(|(source, _)| *source == "Saved {0} of {1} to Gallery").unwrap();
            assert_eq!(*layer, "স্তর");
            assert_eq!(
                format_message(saved, |index, to| {
                    to.push_str(if index == "0" { "৩" } else { "৫" });
                    true
                }),
                "৫টির মধ্যে ৩টি গ্যালারিতে সংরক্ষিত হয়েছে"
            );
        }
    }

    #[test]
    fn regional_german_uses_the_same_catalog() {
        for preferred in ["de", "de_DE.UTF-8", "de-AT", "de-CH"] {
            let (locale, messages) = catalogs(&[language_tag(preferred)], CATALOGS).next().unwrap();
            assert_eq!(locale, "de");
            let messages: HashMap<_, _> = messages.iter().copied().collect();
            assert_eq!(messages["Screen"], "Bildschirm");
            assert_eq!(messages["Screen (blend mode)"], "Negativ multiplizieren");
        }
    }

    #[test]
    fn regional_hindi_uses_the_app_catalog() {
        for preferred in ["hi", "hi_IN.UTF-8", "hi-Deva-IN"] {
            let (locale, messages) = catalogs(&[language_tag(preferred)], CATALOGS).next().unwrap();
            assert_eq!(locale, "hi");
            let messages: HashMap<_, _> = messages.iter().copied().collect();
            assert_eq!(messages["Screen"], "डिस्प्ले");
            assert_eq!(messages["Screen (blend mode)"], "स्क्रीन");
        }
    }

    #[test]
    fn indonesian_accepts_current_and_legacy_language_tags() {
        let plugin = PluginMessages::new(BTreeMap::from([(
            "id".to_owned(),
            BTreeMap::from([("View tools".to_owned(), "Alat tampilan".to_owned())]),
        )]))
        .unwrap();
        for preferred in ["id", "id_ID.UTF-8", "id-ID", "in", "in-ID"] {
            let tags = [language_tag(preferred)];
            let (locale, messages) = catalogs(&tags, CATALOGS).next().unwrap();
            let messages: HashMap<_, _> = messages.iter().copied().collect();
            assert_eq!(locale, "id");
            assert_eq!(messages["Clear layer"], "Kosongkan lapisan");
            assert_eq!(messages["Delete layer"], "Hapus lapisan");
            assert_eq!(plugin.lookup(&tags, "View tools"), Some("Alat tampilan"));
        }
    }

    #[test]
    fn tagalog_accepts_current_and_legacy_language_tags() {
        let plugin = PluginMessages::new(BTreeMap::from([(
            "fil".to_owned(),
            BTreeMap::from([("View tools".to_owned(), "Mga tool sa pagtingin".to_owned())]),
        )]))
        .unwrap();
        for preferred in ["fil", "fil-PH", "tl", "tl_PH.UTF-8", "tl-Latn-PH"] {
            let tags = [language_tag(preferred)];
            let (locale, messages) = catalogs(&tags, CATALOGS).next().unwrap();
            assert_eq!(locale, "fil");
            let (_, reference) = messages.iter().find(|(key, _)| *key == "Reference layer").unwrap();
            assert_eq!(*reference, "Sangguniang layer");
            assert_eq!(plugin.lookup(&tags, "View tools"), Some("Mga tool sa pagtingin"));
        }
    }

    #[test]
    fn punjabi_gurmukhi_matches_indian_punjabi() {
        let plugin = PluginMessages::new(BTreeMap::from([(
            "pa-Guru".to_owned(),
            BTreeMap::from([("View tools".to_owned(), "ਝਲਕ ਟੂਲ".to_owned())]),
        )]))
        .unwrap();
        for preferred in ["pa", "pa_IN.UTF-8", "pa-Guru", "pa-Guru-IN"] {
            let tags = [language_tag(preferred)];
            let (locale, messages) = catalogs(&tags, CATALOGS).next().unwrap();
            let messages: HashMap<_, _> = messages.iter().copied().collect();
            assert_eq!(locale, "pa-Guru");
            assert_eq!(messages["Reference"], "ਹਵਾਲਾ");
            assert_eq!(messages["Reference layer"], "ਹਵਾਲਾ ਪਰਤ");
            assert_eq!(plugin.lookup(&tags, "View tools"), Some("ਝਲਕ ਟੂਲ"));
        }
        for preferred in ["pa-PK", "pa-Arab", "pa-Arab-PK"] {
            let tags = [language_tag(preferred), "en".to_owned()];
            assert!(catalogs(&tags, CATALOGS).next().is_none());
            assert_eq!(plugin.lookup(&tags, "View tools"), None);
        }
    }

    #[test]
    fn regional_french_uses_the_same_catalog() {
        for preferred in ["fr", "fr_FR.UTF-8", "fr-CA"] {
            let (locale, messages) = catalogs(&[language_tag(preferred)], CATALOGS).next().unwrap();
            assert_eq!(locale, "fr");
            let messages: HashMap<_, _> = messages.iter().copied().collect();
            assert_eq!(messages["Screen"], "Écran");
            assert_eq!(messages["Screen (blend mode)"], "Superposition");
        }
    }

    #[test]
    fn brazilian_portuguese_uses_the_regional_catalog() {
        for preferred in ["pt_BR.UTF-8", "pt-BR"] {
            let (_, catalog) = catalogs(&[language_tag(preferred)], CATALOGS).next().unwrap();
            let (_, gallery) = catalog.iter().find(|(source, _)| *source == "Gallery").unwrap();
            let (_, exported) = catalog
                .iter()
                .find(|(source, _)| *source == "{0} of {1} artworks couldn't be exported and were left out.")
                .unwrap();
            assert_eq!(*gallery, "Galeria");
            assert_eq!(
                format_message(exported, |index, to| {
                    to.push_str(if index == "0" { "2" } else { "5" });
                    true
                }),
                "Das 5 artes, 2 ficaram de fora porque não puderam ser exportadas."
            );
        }
        assert!(catalogs(&[language_tag("pt-PT")], CATALOGS).next().is_none());
    }

    #[test]
    fn chinese_catalogs_match_script_and_region_in_app_and_plugins() {
        let plugin = PluginMessages::new(BTreeMap::from([
            ("zh-Hans".to_owned(), BTreeMap::from([("View tools".to_owned(), "视图工具".to_owned())])),
            ("zh-Hant".to_owned(), BTreeMap::from([("View tools".to_owned(), "檢視工具".to_owned())])),
        ]))
        .unwrap();
        let cases: [(&[&str], &str, &str, &str); 2] = [
            (&["zh", "zh-CN", "zh_SG.UTF-8", "zh-MY", "zh-Hans", "zh-Hans-TW"], "zh-Hans", "滤色", "视图工具"),
            (&["zh-Hant", "zh_TW.UTF-8", "zh-HK", "zh-MO", "zh-Hant-CN"], "zh-Hant", "濾色", "檢視工具"),
        ];
        for (preferred, language, screen, view_tools) in cases {
            for tag in preferred {
                let tags = [language_tag(tag)];
                let (matched, catalog) = catalogs(&tags, CATALOGS).next().unwrap();
                let (_, mode) = catalog.iter().find(|(key, _)| *key == "Screen (blend mode)").unwrap();
                assert_eq!(matched, language);
                assert_eq!(*mode, screen);
                assert_eq!(plugin.lookup(&tags, "View tools"), Some(view_tools));
            }
        }
    }

    #[test]
    fn placeholders_can_repeat_and_arguments_stay_literal() {
        let args: &[(&str, &dyn std::fmt::Display)] = &[("name", &"{count}"), ("count", &12)];
        assert_eq!(trf("{count}: {name} ({count})", args), "12: {count} (12)");
    }

    #[test]
    fn plugin_messages_are_scoped_and_templates_reorder_arguments() {
        let languages = vec!["fr-ca".to_owned()];
        let first = PluginMessages::new(BTreeMap::from([(
            "fr".to_owned(),
            BTreeMap::from([
                ("Paper".to_owned(), "Papier".to_owned()),
                ("{0} has {1} pages".to_owned(), "{1} pages dans {0}".to_owned()),
            ]),
        )]))
        .unwrap();
        let other = PluginMessages::default();
        let mut name = "Paper".to_owned();
        other.apply(&languages, &mut name);
        assert_eq!(name, "Paper");
        first.apply(&languages, &mut name);
        assert_eq!(name, "Papier");
        let mut text = r#"@procraft:i18n:["{0} has {1} pages",["Paper","4"]]"#.to_owned();
        first.apply(&languages, &mut text);
        assert_eq!(text, "4 pages dans Paper");
        let mut label = r#"@procraft:i18n:["{0} has {1} pages",[{"message":"Paper"},"4"]]"#.to_owned();
        first.apply(&languages, &mut label);
        assert_eq!(label, "4 pages dans Papier");
    }
}
