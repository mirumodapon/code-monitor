use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub struct Language {
    pub name: &'static str,
    pub color: (u8, u8, u8),
    pub line_comments: &'static [&'static str],
    pub block_comments: &'static [(&'static str, &'static str)],
    pub quotes: &'static [&'static str],
}

const C_LINE: &[&str] = &["//"];
const C_BLOCK: &[(&str, &str)] = &[("/*", "*/")];
const HASH: &[&str] = &["#"];
const DOUBLE_QUOTE: &[&str] = &["\""];
const BOTH_QUOTES: &[&str] = &["\"", "'"];
const NONE: &[&str] = &[];
const NO_BLOCK: &[(&str, &str)] = &[];
const HTML_BLOCK: &[(&str, &str)] = &[("<!--", "-->")];

const fn lang(
    name: &'static str,
    color: (u8, u8, u8),
    line_comments: &'static [&'static str],
    block_comments: &'static [(&'static str, &'static str)],
    quotes: &'static [&'static str],
) -> Language {
    Language {
        name,
        color,
        line_comments,
        block_comments,
        quotes,
    }
}

pub static RUST: Language = lang("Rust", (222, 165, 132), C_LINE, C_BLOCK, DOUBLE_QUOTE);
pub static C: Language = lang("C", (85, 85, 85), C_LINE, C_BLOCK, BOTH_QUOTES);
pub static C_HEADER: Language = lang("C/C++ Header", (160, 160, 160), C_LINE, C_BLOCK, BOTH_QUOTES);
pub static CPP: Language = lang("C++", (243, 75, 125), C_LINE, C_BLOCK, BOTH_QUOTES);
pub static CSHARP: Language = lang("C#", (23, 134, 0), C_LINE, C_BLOCK, DOUBLE_QUOTE);
pub static GO: Language = lang("Go", (0, 173, 216), C_LINE, C_BLOCK, DOUBLE_QUOTE);
pub static JAVA: Language = lang("Java", (176, 114, 25), C_LINE, C_BLOCK, DOUBLE_QUOTE);
pub static KOTLIN: Language = lang("Kotlin", (169, 123, 255), C_LINE, C_BLOCK, DOUBLE_QUOTE);
pub static SWIFT: Language = lang("Swift", (240, 81, 56), C_LINE, C_BLOCK, DOUBLE_QUOTE);
pub static JAVASCRIPT: Language = lang("JavaScript", (241, 224, 90), C_LINE, C_BLOCK, BOTH_QUOTES);
pub static TYPESCRIPT: Language = lang("TypeScript", (49, 120, 198), C_LINE, C_BLOCK, BOTH_QUOTES);
pub static JSX: Language = lang("JSX", (97, 218, 251), C_LINE, C_BLOCK, BOTH_QUOTES);
pub static TSX: Language = lang("TSX", (49, 120, 198), C_LINE, C_BLOCK, BOTH_QUOTES);
pub static VUE: Language = lang(
    "Vue",
    (65, 184, 131),
    C_LINE,
    &[("/*", "*/"), ("<!--", "-->")],
    BOTH_QUOTES,
);
pub static CSS: Language = lang("CSS", (102, 51, 153), NONE, C_BLOCK, BOTH_QUOTES);
pub static SCSS: Language = lang("SCSS", (198, 83, 140), C_LINE, C_BLOCK, BOTH_QUOTES);
pub static HTML: Language = lang("HTML", (227, 76, 38), NONE, HTML_BLOCK, NONE);
pub static XML: Language = lang("XML", (0, 96, 172), NONE, HTML_BLOCK, NONE);
pub static PHP: Language = lang("PHP", (79, 93, 149), &["//", "#"], C_BLOCK, BOTH_QUOTES);
pub static PYTHON: Language = lang(
    "Python",
    (53, 114, 165),
    HASH,
    &[("\"\"\"", "\"\"\""), ("'''", "'''")],
    BOTH_QUOTES,
);
pub static RUBY: Language = lang("Ruby", (112, 21, 22), HASH, &[("=begin", "=end")], BOTH_QUOTES);
pub static SHELL: Language = lang("Shell", (137, 224, 81), HASH, NO_BLOCK, BOTH_QUOTES);
pub static LUA: Language = lang("Lua", (0, 0, 128), &["--"], &[("--[[", "]]")], BOTH_QUOTES);
pub static SQL: Language = lang("SQL", (227, 140, 0), &["--"], C_BLOCK, &["'"]);
pub static HASKELL: Language = lang("Haskell", (94, 80, 134), &["--"], &[("{-", "-}")], DOUBLE_QUOTE);
pub static ZIG: Language = lang("Zig", (236, 145, 92), C_LINE, NO_BLOCK, DOUBLE_QUOTE);
pub static DART: Language = lang("Dart", (0, 180, 171), C_LINE, C_BLOCK, BOTH_QUOTES);
pub static SCALA: Language = lang("Scala", (194, 45, 64), C_LINE, C_BLOCK, DOUBLE_QUOTE);
pub static ELIXIR: Language = lang("Elixir", (110, 74, 126), HASH, NO_BLOCK, DOUBLE_QUOTE);
pub static TOML: Language = lang("TOML", (156, 66, 33), HASH, NO_BLOCK, BOTH_QUOTES);
pub static YAML: Language = lang("YAML", (203, 23, 30), HASH, NO_BLOCK, BOTH_QUOTES);
pub static JSON: Language = lang("JSON", (41, 41, 41), NONE, NO_BLOCK, DOUBLE_QUOTE);
pub static MARKDOWN: Language = lang("Markdown", (8, 63, 161), NONE, HTML_BLOCK, NONE);
pub static MAKEFILE: Language = lang("Makefile", (66, 120, 25), HASH, NO_BLOCK, NONE);
pub static DOCKERFILE: Language = lang("Dockerfile", (56, 77, 84), HASH, NO_BLOCK, NONE);
pub static CMAKE: Language = lang("CMake", (218, 52, 52), HASH, NO_BLOCK, DOUBLE_QUOTE);
pub static NIX: Language = lang("Nix", (126, 126, 255), HASH, C_BLOCK, DOUBLE_QUOTE);

pub fn detect(path: &Path) -> Option<&'static Language> {
    let file_name = path.file_name()?.to_str()?;
    if let Some(language) = by_file_name(file_name) {
        return Some(language);
    }
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    by_extension(&extension)
}

fn by_file_name(name: &str) -> Option<&'static Language> {
    match name {
        "Makefile" | "makefile" | "GNUmakefile" => Some(&MAKEFILE),
        "Dockerfile" | "Containerfile" => Some(&DOCKERFILE),
        "CMakeLists.txt" => Some(&CMAKE),
        _ => None,
    }
}

fn by_extension(extension: &str) -> Option<&'static Language> {
    let language = match extension {
        "rs" => &RUST,
        "c" => &C,
        "h" | "hpp" | "hh" | "hxx" => &C_HEADER,
        "cc" | "cpp" | "cxx" | "c++" => &CPP,
        "cs" => &CSHARP,
        "go" => &GO,
        "java" => &JAVA,
        "kt" | "kts" => &KOTLIN,
        "swift" => &SWIFT,
        "js" | "mjs" | "cjs" => &JAVASCRIPT,
        "ts" | "mts" | "cts" => &TYPESCRIPT,
        "jsx" => &JSX,
        "tsx" => &TSX,
        "vue" => &VUE,
        "css" => &CSS,
        "scss" | "sass" | "less" => &SCSS,
        "html" | "htm" => &HTML,
        "xml" | "svg" => &XML,
        "php" => &PHP,
        "py" | "pyi" => &PYTHON,
        "rb" => &RUBY,
        "sh" | "bash" | "zsh" | "fish" => &SHELL,
        "lua" => &LUA,
        "sql" => &SQL,
        "hs" => &HASKELL,
        "zig" => &ZIG,
        "dart" => &DART,
        "scala" | "sc" => &SCALA,
        "ex" | "exs" => &ELIXIR,
        "toml" => &TOML,
        "yml" | "yaml" => &YAML,
        "json" => &JSON,
        "md" | "markdown" => &MARKDOWN,
        "mk" => &MAKEFILE,
        "cmake" => &CMAKE,
        "nix" => &NIX,
        _ => return None,
    };
    Some(language)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_by_extension_case_insensitively() {
        assert_eq!(detect(Path::new("src/main.RS")), Some(&RUST));
        assert_eq!(detect(Path::new("a/b/index.tsx")), Some(&TSX));
    }

    #[test]
    fn detects_by_file_name_before_extension() {
        assert_eq!(detect(Path::new("CMakeLists.txt")), Some(&CMAKE));
        assert_eq!(detect(Path::new("docker/Dockerfile")), Some(&DOCKERFILE));
    }

    #[test]
    fn unknown_files_are_skipped() {
        assert_eq!(detect(Path::new("notes.txt")), None);
        assert_eq!(detect(Path::new("LICENSE")), None);
    }
}
