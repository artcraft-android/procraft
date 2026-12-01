"""Check new UI text and print the English messages available for translation."""

import argparse
from collections import Counter
import json
from pathlib import Path
import plistlib
import re
import subprocess
import sys
from xml.etree import ElementTree


ROOT = Path(__file__).resolve().parent.parent
APP_CATALOGS = {
    "ar": "arabic",
    "bn": "bengali",
    "de": "german",
    "es": "spanish",
    "fil": "tagalog",
    "fr": "french",
    "hi": "hindi",
    "id": "indonesian",
    "it": "italian",
    "ja": "japanese",
    "ko": "korean",
    "mr": "marathi",
    "ms": "malay",
    "pa-Guru": "punjabi",
    "pl": "polish",
    "pt-BR": "brazilian_portuguese",
    "ru": "russian",
    "sw": "swahili",
    "ta": "tamil",
    "te": "telugu",
    "th": "thai",
    "tr": "turkish",
    "uk": "ukrainian",
    "ur": "urdu",
    "vi": "vietnamese",
    "zh-Hans": "simplified_chinese",
    "zh-Hant": "traditional_chinese",
}
CODE = {
    "android/app/src/main/": {".kt", ".xml"},
    "desktop/src/": {".rs"},
    "ios/ProCraft/": {".swift"},
    "ios/RecentWidget/": {".swift"},
    "crates/core/src/": {".rs"},
    "crates/engine/src/": {".rs"},
    "plugins/": {".rs"},
}
MARKED = re.compile(
    r'(?:\b(?:tr|trf|tr_key|message|format_message|LocalizedStringKey)\s*!?\s*\(\s*|\bString\(\s*localized:\s*)$'
)
DIRECT_TEXT = re.compile(
    r'\b(?:Text|Label|Button|Heading|CapsuleText|MenuItem|SwitchRow|OptionSlider|'
    r'accessibilityLabel|contentDescription|showNotice|showDone|set_title|setTitle|'
    r'on_hover_text|notice|tell|tell_later|file_error|stopped|stop_with|Inserted::Failed)'
    r'\s*\(\s*(?:verbatim:\s*|&?format!\(\s*)?$'
    r'|\.(?:said|failed)\(\s*$'
    r'|\b(?:title|message|action|extra)\s*[:=]\s*(?:\{\s*)?(?:format!\(\s*)?$'
    r'|\b(?:Align2::[A-Z_]+,|preset_row\([^(),\n]+,[^(),\n]+,)\s*(?:format!\(\s*)?$'
    r'|\bButton::new\(\s*[^,;\n]+,\s*$'
    r'|\bFolderError\.(?:Failed|Unreachable)\(\s*reason:\s*$'
)
VISIBLE = re.compile(
    r'\b(?:Text|Label|Button|Heading|CapsuleText|MenuItem|SwitchRow|OptionSlider|'
    r'accessibilityLabel|contentDescription|showNotice|showDone|set_title|setTitle|'
    r'add_filter|on_hover_text|notice|tell|tell_later|Panel::new|'
    r'button|heading|label|text|wrapped|wrapped_centred|text_width)\s*\(\s*(?:verbatim:\s*)?$'
    r'|\b(?:title|label|caption|description|message|contentDescription|placeholder|hint)\s*[:=]\s*$'
)
INTERNAL = re.compile(
    r'\b(?:trace|debug|info|warn|error|println|eprintln|assert|assert_eq|assert_ne|panic|'
    r'include_bytes|include_str|write|writeln|cfg|env|option_env)\s*!\s*\([^;\n]*$'
    r'|\b(?:NSLog|AppLog\.\w+|Log\.\w+|preconditionFailure|fatalError|Suppress)\([^;\n]*$'
)
TEXT = {
    "name", "label", "description", "unit", "at_least", "names", "choices", "group",
}
TOKEN = re.compile(
    r'''//|/\*|<!--|(?<!\w)(?:br|r)\#{0,12}"|\#{1,12}"|"""|(?<!\w)b"|"
       |(?P<char>'(?:\\(?:u\{[0-9a-fA-F_]+\}|u[0-9a-fA-F]{4}|x[0-9a-fA-F]{2}|.)|[^'\\\n])')''',
    re.VERBOSE,
)
LETTER = re.compile(r'[^\W\d_]', re.UNICODE)
TEST_MODULE = re.compile(r'#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{')
SLOT = re.compile(r"\{\w+\}")
PLIST_TEXT = re.compile(
    r"^\s*(?:-\s+)?(CFBundleDisplayName|NS\w+UsageDescription|CFBundleTypeName|UTTypeDescription):[ \t]+(.+)$",
    re.MULTILINE,
)


def source_file(path):
    name = Path(path).name
    if path.startswith("crates/core/src/i18n/") or name in {"I18n.swift", "I18n.kt", "i18n.rs"} or name.endswith(("_tests.rs", "_test.rs")):
        return False
    return any(path.startswith(folder) and Path(path).suffix in suffixes for folder, suffixes in CODE.items())


def code_string_end(code, start, language):
    i = start + 1
    while i < len(code):
        if code[i] == '"':
            return i + 1
        if language == ".swift" and code.startswith("\\(", i):
            i = expression_end(code, i + 2, language, "(", ")")
        elif language == ".kt" and code.startswith("${", i):
            i = expression_end(code, i + 2, language, "{", "}")
        elif code[i] == "\\":
            i += 2
        else:
            i += 1
    return i


def expression_end(code, start, language, opening, closing):
    depth = 1
    i = start
    while i < len(code) and depth:
        if code[i] == '"':
            i = code_string_end(code, i, language)
            continue
        if code[i] == opening:
            depth += 1
        elif code[i] == closing:
            depth -= 1
        i += 1
    return i


def literals(code, language):
    i = 0
    while token := TOKEN.search(code, i):
        start = token.start()
        opening = token.group()
        i = token.end()
        if token.group("char"):
            continue
        if opening == "//":
            i = code.find("\n", i)
            if i == -1:
                return
        elif opening in ("/*", "<!--"):
            marker = "*/" if opening == "/*" else "-->"
            end = code.find(marker, i)
            i = len(code) if end == -1 else end + len(marker)
        elif opening not in ('"', 'b"'):
            marker = '"""' if opening == '"""' else '"' + "#" * opening.count("#")
            end = code.find(marker, i)
            if end == -1:
                return
            yield start, end + len(marker), code[i:end]
            i = end + len(marker)
        else:
            end = code_string_end(code, i - 1, language)
            yield start, end, code[i:end - 1]
            i = end


def findings(path, code, existing=False):
    language = Path(path).suffix
    if language == ".rs" and (tests := TEST_MODULE.search(code)):
        code = code[:tests.start()]
    for start, end, value in literals(code, language):
        line = code.rfind("\n", 0, start) + 1
        before = code[max(0, start - 250):start]
        if MARKED.search(before):
            yield start, value, True
            continue
        if not LETTER.search(value):
            continue
        if language == ".xml":
            if not re.search(r'\b(?:android:)?(?:label|text|hint|contentDescription|description|title)\s*=\s*$', before):
                continue
            if value.startswith(("@", "?")):
                continue
        else:
            # Machine names, paths, regexes and file formats have no prose to translate.
            visible = DIRECT_TEXT.search(before) or (not existing and VISIBLE.search(before))
            if existing and (not visible or not LETTER.search(without_interpolation(value, language))):
                continue
            if not visible and not re.search(r'[^\W\d_][ \n][^\W\d_]|^[A-Z][a-z]+[.!?]?\s*$', value):
                continue
            if INTERNAL.search(before) or value.startswith(("@", "http:", "https:", "##")):
                continue
        previous = code.rfind("\n", 0, max(line - 1, 0)) + 1
        following = code.find("\n", end)
        if "i18n: literal" in code[previous:following if following != -1 else len(code)]:
            continue
        yield start, value, False


def plugin_messages(value, path=()):
    if isinstance(value, dict):
        for key, item in value.items():
            if key != "locales":
                yield from plugin_messages(item, (*path, key))
    elif isinstance(value, list):
        for item in value:
            yield from plugin_messages(item, (*path, "[]"))
    elif isinstance(value, str) and path and value.strip():
        field = next((part for part in reversed(path) if part != "[]"), "")
        if field in TEXT and (path == ("name",) or field != "name"):
            yield value


def catalog_errors(catalog, messages, complete=()):
    if not isinstance(catalog, dict):
        yield "locales must be a map of language tags to messages"
        return
    for locale in complete:
        if locale not in catalog:
            yield f"{locale}: missing locale"
    for locale, entries in catalog.items():
        if not isinstance(entries, dict):
            yield f"{locale}: expected a map of messages"
            continue
        for source, text in entries.items():
            if source not in messages:
                yield f"{locale}: unknown message {source!r}"
            elif not isinstance(text, str) or not text.strip():
                yield f"{locale}: missing translation for {source!r}"
            elif Counter(SLOT.findall(text)) != Counter(SLOT.findall(source)):
                yield f"{locale}: check the placeholders in {source!r}"
        if locale in complete:
            for source in sorted(messages - entries.keys()):
                yield f"{locale}: missing translation for {source!r}"


def app_catalog_errors(file, locale, messages):
    if not file.is_file():
        yield f"{locale}: missing catalog"
        return
    strings = [displayed(text, ".rs") for _, _, text in literals(file.read_text(encoding="utf-8"), ".rs")]
    pairs = list(zip(strings[::2], strings[1::2]))
    if len(strings) % 2 or len(dict(pairs)) != len(pairs):
        yield f"{locale}: expected unique source and translation pairs"
    yield from catalog_errors({locale: dict(pairs)}, messages, complete=(locale,))


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT).decode("utf-8")


def source_at(base, path):
    result = subprocess.run(["git", "show", f"{base}:{path}"], cwd=ROOT, capture_output=True, check=False)
    return result.stdout.decode("utf-8") if result.returncode == 0 else ""


def without_interpolation(value, language):
    if language == ".rs":
        return re.sub(r"\{[^{}]*\}", "", value)
    pattern = r"\\\(" if language == ".swift" else r"\$\{|\$[A-Za-z_]\w*"
    opening, closing = ("(", ")") if language == ".swift" else ("{", "}")
    parts = []
    start = 0
    while match := re.search(pattern, value[start:]):
        parts.append(value[start:start + match.start()])
        start += match.end()
        if match[0].endswith(opening):
            start = expression_end(value, start, language, opening, closing)
    return "".join(parts) + value[start:]


def displayed(value, language):
    if language == ".rs":
        value = re.sub(r"\\\n\s*", "", value)
    escapes = {"n": "\n", "r": "\r", "t": "\t", '"': '"', "'": "'", "\\": "\\", "$": "$"}

    def unescape(match):
        escaped = match[0][1:]
        if escaped.startswith("u{"):
            return chr(int(escaped[2:-1], 16))
        if len(escaped) > 1:
            return chr(int(escaped[1:], 16))
        return escapes[escaped]

    return re.sub(r"""\\(?:u\{[0-9a-fA-F]{1,6}\}|u[0-9a-fA-F]{4}|x[0-9a-fA-F]{2}|[nrt"'\\$])""", unescape, value)


def plist_messages(project):
    result = {}
    for field, value in PLIST_TEXT.findall(project.read_text(encoding="utf-8")):
        value = value.strip()
        if value.startswith('"'):
            value = json.loads(value)
        elif value.startswith("'") and value.endswith("'"):
            value = value[1:-1].replace("''", "'")
        key = value if field in {"CFBundleTypeName", "UTTypeDescription"} else field
        result[key] = value
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", help="check newly added literals against this revision")
    parser.add_argument("--check-existing", action="store_true", help="check direct UI text throughout the tree")
    parser.add_argument("--catalog", action="store_true", help="print English text grouped by app and plugin")
    args = parser.parse_args()
    if not (args.base or args.catalog or args.check_existing):
        parser.error("supply --base, --catalog or --check-existing")
    untracked = set(git("ls-files", "-z", "--others", "--exclude-standard").split("\0"))
    paths = set(git("ls-files", "-z", "--cached").split("\0")) | untracked
    changed = paths
    if args.base and not args.catalog:
        changed = set(git("diff", "--name-only", "--diff-filter=ACMRT", "-z", args.base).split("\0")) | untracked
    app = set()
    widget = set()
    plugins = {}
    failed = False
    for path in sorted(paths):
        file = ROOT / path
        if not file.is_file() or not source_file(path):
            continue
        code = file.read_text(encoding="utf-8")
        seen = Counter()
        check = args.base and path in changed
        if check:
            seen.update(value for _, value, marked in findings(path, source_at(args.base, path)) if not marked)
        existing = {start for start, _, marked in findings(path, code, existing=True) if not marked} if args.check_existing else set()
        for start, value, marked in findings(path, code):
            if marked:
                message = displayed(value, file.suffix)
                if path.startswith("plugins/"):
                    plugins.setdefault(path.split("/")[1], set()).add(message)
                elif path.startswith("ios/RecentWidget/"):
                    widget.add(message)
                else:
                    app.add(message)
            elif start in existing:
                print(f"{path}:{code.count(chr(10), 0, start) + 1}: localize {value!r}", file=sys.stderr)
                failed = True
            elif seen[value]:
                seen[value] -= 1
            elif check:
                print(f"{path}:{code.count(chr(10), 0, start) + 1}: localize {value!r}", file=sys.stderr)
                failed = True
    for file in sorted((ROOT / "plugins").glob("*/craft-extension.json")):
        manifest = json.loads(file.read_text(encoding="utf-8"))
        messages = plugins.setdefault(file.parent.name, set())
        messages.update(plugin_messages(manifest))
        packed = ROOT / "crates/core/bundled-plugins" / (file.parent.name + ".procraft-plugin")
        for error in catalog_errors(manifest.get("locales", {}), messages, complete=APP_CATALOGS if packed.is_file() else ()):
            print(f"{file.relative_to(ROOT).as_posix()}: {error}", file=sys.stderr)
            failed = True
    for locale, name in APP_CATALOGS.items():
        path = f"crates/core/src/i18n/{name}.rs"
        for error in app_catalog_errors(ROOT / path, locale, app):
            print(f"{path}: {error}", file=sys.stderr)
            failed = True
    if args.catalog:
        resources = ROOT / "android/app/src/main/res/values/strings.xml"
        android = {item.attrib["name"]: "".join(item.itertext()) for item in ElementTree.parse(resources).findall("string")}
        with (ROOT / "ios/Settings.bundle/Root.plist").open("rb") as file:
            ios_settings = plistlib.load(file)["PreferenceSpecifiers"]
        settings = {text for row in ios_settings for text in [row.get("Title"), row.get("FooterText"), *row.get("Titles", [])] if text}
        content = {
            "app": sorted(app),
            "plugins": {key: sorted(value) for key, value in sorted(plugins.items())},
            "android_resources": android,
            "ipad_info": plist_messages(ROOT / "ios/project.yml"),
            "ipad_settings": sorted(settings),
            "ipad_widget_info": plist_messages(ROOT / "ios/widget.yml"),
            "ipad_widget": sorted(widget),
        }
        print(json.dumps(content, ensure_ascii=False, indent=2))
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
