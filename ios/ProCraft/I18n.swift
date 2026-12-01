import Foundation

private enum AppLanguage {
    static let messages = configureAppLanguage(preferred: Bundle.main.preferredLocalizations)
    static let slot = try? NSRegularExpression(pattern: #"\{([0-9]+)\}"#)
}

func prepareLanguage() {
    _ = AppLanguage.messages
}

func tr(_ source: String) -> String {
    AppLanguage.messages[source] ?? source
}

func message(_ source: String) -> String { source }

func tr(_ source: String, _ args: Any...) -> String {
    let text = tr(source)
    let range = NSRange(text.startIndex..., in: text)
    let result = NSMutableString(string: text)
    for match in (AppLanguage.slot?.matches(in: text, range: range) ?? []).reversed() {
        if let range = Range(match.range(at: 1), in: text), let index = Int(text[range]), args.indices.contains(index) {
            result.replaceCharacters(in: match.range, with: String(describing: args[index]))
        }
    }
    return result as String
}
