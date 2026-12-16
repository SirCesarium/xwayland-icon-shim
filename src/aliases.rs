//! Icon theme aliases keyed by `WM_CLASS` glob patterns.

use std::collections::BTreeMap;
use std::fs::{create_dir_all, read_to_string, write};
use std::path::{Path, PathBuf};

use toml::from_str;

use crate::errors::Error;
use crate::xdg;

const NAME: &str = "xwayland-icon-shim";
const FILENAME: &str = "aliases.toml";
const TEMPLATE: &str = "\
# WM_CLASS pattern = icon theme name, or false to keep the icon published by the window.
# Supports * and ? wildcards; escape them with \\ to match literally.
# Exact matches win over patterns, then the most specific pattern wins.
#
# Examples:
# \"minecraft*\" = \"minecraft\"
# 'Minecraft\\* *' = false # use extracted png icon for modded Minecraft
#
# Wine:
# \"notepad*.exe\" = \"accessories-text-editor\"
# \"winecfg*\" = \"preferences-system\"
# \"control.exe\" = \"preferences-system\"
# \"regedit*.exe\" = \"applications-system\"
# \"cmd.exe\" = \"utilities-terminal\"
# \"explorer.exe\" = \"folder\"
# \"winemine*.exe\" = \"applications-games\"
# \"mspaint*.exe\" = \"image-x-generic\"
# \"iexplore*.exe\" = \"web-browser\"
# \"wineboot.exe\" = \"wine\"
";

/// User-defined mappings from `WM_CLASS` patterns to icon theme names.
pub struct Aliases {
    entries: Vec<(String, Option<String>)>,
}

impl Aliases {
    /// Loads `aliases.toml`, creating a commented template when it does not exist.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be created or read, or when its TOML is invalid.
    pub fn load() -> Result<Self, Error> {
        let path = path()?;

        if !path.exists() {
            write_template(&path)?;
        }

        let body = read_to_string(&path).map_err(|source| Error::Read {
            path: path.clone(),
            source,
        })?;

        Self::parse(&path, &body)
    }

    fn parse(path: &Path, body: &str) -> Result<Self, Error> {
        let raw: BTreeMap<String, toml::Value> = from_str(body).map_err(|source| Error::Parse {
            path: path.to_path_buf(),
            source,
        })?;

        let mut entries = Vec::with_capacity(raw.len());

        for (pattern, value) in raw {
            let pattern = pattern.trim().to_owned();

            if pattern.is_empty() {
                return Err(Error::InvalidAliasPattern(pattern));
            }

            let icon = match value {
                toml::Value::String(icon) => {
                    if icon.is_empty() || icon.chars().any(char::is_control) {
                        return Err(Error::InvalidIconName(icon));
                    }

                    Some(icon)
                }
                toml::Value::Boolean(false) => None,
                _ => return Err(Error::InvalidAliasValue(pattern)),
            };

            entries.push((pattern, icon));
        }

        entries.sort_by(|(left, _), (right, _)| {
            let left_exact = is_exact(left);
            let right_exact = is_exact(right);

            right_exact
                .cmp(&left_exact)
                .then_with(|| literal_len(right).cmp(&literal_len(left)))
                .then_with(|| left.to_lowercase().cmp(&right.to_lowercase()))
        });

        Ok(Self { entries })
    }

    /// Returns the icon theme name for a window, or `None` when the window
    /// should keep its extracted icon (no rule matched or the rule is `false`).
    #[must_use]
    pub fn icon_for(&self, class: &str, instance: &str) -> Option<&str> {
        let class = class.trim();
        let instance = instance.trim();

        self.entries
            .iter()
            .find(|(pattern, _)| glob_matches(pattern, class) || glob_matches(pattern, instance))
            .and_then(|(_, icon)| icon.as_deref())
    }
}

enum Token {
    Star,
    Any,
    Literal(char),
}

fn tokens(pattern: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = pattern.chars();

    while let Some(ch) = chars.next() {
        match ch {
            '\\' => tokens.push(Token::Literal(
                chars
                    .next()
                    .unwrap_or('\\')
                    .to_lowercase()
                    .next()
                    .unwrap_or('\\'),
            )),
            '*' => tokens.push(Token::Star),
            '?' => tokens.push(Token::Any),
            other => {
                for lowered in other.to_lowercase() {
                    tokens.push(Token::Literal(lowered));
                }
            }
        }
    }

    tokens
}

fn is_exact(pattern: &str) -> bool {
    !tokens(pattern)
        .iter()
        .any(|token| matches!(token, Token::Star | Token::Any))
}

fn literal_len(pattern: &str) -> usize {
    tokens(pattern)
        .iter()
        .filter(|token| matches!(token, Token::Literal(_)))
        .count()
}

fn glob_matches(pattern: &str, text: &str) -> bool {
    let pattern = tokens(pattern);
    let text: Vec<char> = text.trim().to_lowercase().chars().collect();

    let mut p = 0;
    let mut t = 0;
    let mut star: Option<usize> = None;
    let mut star_text = 0;

    while t < text.len() {
        if let Some(Token::Star) = pattern.get(p) {
            star = Some(p);
            star_text = t;
            p += 1;
        } else if let Some(Token::Any) = pattern.get(p) {
            p += 1;
            t += 1;
        } else if let Some(Token::Literal(ch)) = pattern.get(p) {
            if *ch == text[t] {
                p += 1;
                t += 1;
            } else if let Some(star_pos) = star {
                star_text += 1;
                t = star_text;
                p = star_pos + 1;
            } else {
                return false;
            }
        } else if let Some(star_pos) = star {
            star_text += 1;
            t = star_text;
            p = star_pos + 1;
        } else {
            return false;
        }
    }

    while let Some(Token::Star) = pattern.get(p) {
        p += 1;
    }

    p == pattern.len()
}

/// Returns the path of `aliases.toml` under the XDG config directory.
///
/// # Errors
///
/// Returns an error when `HOME` is not set and `XDG_CONFIG_HOME` is absent.
pub fn path() -> Result<PathBuf, Error> {
    Ok(xdg::config_home()?.join(NAME).join(FILENAME))
}

fn write_template(path: &PathBuf) -> Result<(), Error> {
    if let Some(parent) = path.parent() {
        create_dir_all(parent).map_err(|source| Error::Write {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    write(path, TEMPLATE).map_err(|source| Error::Write {
        path: path.clone(),
        source,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::fs::read_to_string;
    use std::path::Path;

    use super::{Aliases, TEMPLATE, glob_matches, write_template};
    use crate::errors::Error;
    use crate::test_support::TempDir;

    fn parse(body: &str) -> Aliases {
        Aliases::parse(Path::new("aliases.toml"), body).unwrap()
    }

    #[test]
    fn matches_exact_and_wildcard_classes() {
        let aliases = parse("\"minecraft*\" = \"minecraft\"\n\"example*\" = \"example-icon\"\n");

        assert_eq!(aliases.icon_for("Minecraft 1.21.1", "x"), Some("minecraft"));
        assert_eq!(
            aliases.icon_for("minecraft", "minecraft"),
            Some("minecraft")
        );
        assert_eq!(aliases.icon_for("Example", "example"), Some("example-icon"));
        assert_eq!(aliases.icon_for("EXAMPLE.EXE", "x"), Some("example-icon"));
        assert_eq!(aliases.icon_for("Other", "Other"), None);
    }

    #[test]
    fn wildcard_matches_anywhere_and_question_mark_matches_once() {
        assert!(glob_matches("mine*", "minecraft 1.21.1"));
        assert!(glob_matches("*craft", "minecraft"));
        assert!(glob_matches("*", "anything"));
        assert!(glob_matches("a?c", "abc"));
        assert!(!glob_matches("a?c", "ac"));
        assert!(glob_matches("", ""));
        assert!(!glob_matches("", "x"));
        assert!(glob_matches("a**b", "a-x-b"));
    }

    #[test]
    fn exact_matches_win_and_specific_patterns_beat_broad_ones() {
        let aliases = parse(
            "\"*\" = \"generic\"\n\"mine*\" = \"broad\"\n\"minecraft*\" = \"minecraft\"\n\"minecraft 1.21.1\" = \"exact\"\n",
        );

        assert_eq!(aliases.icon_for("Minecraft 1.21.1", "x"), Some("exact"));
        assert_eq!(aliases.icon_for("Minecraft 1.20", "x"), Some("minecraft"));
        assert_eq!(aliases.icon_for("mineral", "x"), Some("broad"));
        assert_eq!(aliases.icon_for("other", "x"), Some("generic"));
    }

    #[test]
    fn matches_the_instance_where_the_pattern_hits() {
        let aliases = parse("\"minecraft*\" = \"minecraft\"\n");

        assert_eq!(
            aliases.icon_for("Minecraft", "minecraft 1.21.1"),
            Some("minecraft")
        );
    }

    #[test]
    fn rejects_malformed_aliases() {
        assert!(matches!(
            Aliases::parse(Path::new("aliases.toml"), "\"unclosed = 1\n"),
            Err(Error::Parse { .. })
        ));
        assert!(matches!(
            Aliases::parse(Path::new("aliases.toml"), "\"\" = \"minecraft\"\n"),
            Err(Error::InvalidAliasPattern(_))
        ));
        assert!(matches!(
            Aliases::parse(Path::new("aliases.toml"), "\"a\" = \"line\\nbreak\"\n"),
            Err(Error::InvalidIconName(_))
        ));
        assert!(matches!(
            Aliases::parse(Path::new("aliases.toml"), "\"a\" = \"\"\n"),
            Err(Error::InvalidIconName(_))
        ));
        assert!(matches!(
            Aliases::parse(Path::new("aliases.toml"), "\"a\" = true\n"),
            Err(Error::InvalidAliasValue(_))
        ));
        assert!(matches!(
            Aliases::parse(Path::new("aliases.toml"), "\"a\" = 1\n"),
            Err(Error::InvalidAliasValue(_))
        ));
    }

    #[test]
    fn literal_star_in_the_class_does_not_break_the_wildcard() {
        assert!(glob_matches("minecraft*", "Minecraft* 1.21.1"));
        assert!(glob_matches("*", "*"));
        assert!(glob_matches(r"minecraft\* 1.21.1", "Minecraft* 1.21.1"));
        assert!(!glob_matches(r"minecraft\* 1.21.1", "Minecraft 1.21.1"));
    }

    #[test]
    fn false_opts_out_for_every_version() {
        let aliases = parse("\"minecraft*\" = \"minecraft\"\n'Minecraft\\* *' = false\n");

        assert_eq!(
            aliases.icon_for("Minecraft* 1.21.1", "Minecraft* 1.21.1"),
            None
        );
        assert_eq!(
            aliases.icon_for("Minecraft* 1.21.2", "Minecraft* 1.21.2"),
            None
        );
        assert_eq!(
            aliases.icon_for("Minecraft 1.21.1", "Minecraft 1.21.1"),
            Some("minecraft")
        );
    }

    #[test]
    fn the_written_template_is_valid_and_empty_of_rules() {
        let dir = TempDir::new();
        let path = dir.path().join("aliases.toml");

        write_template(&path).unwrap();

        let body = read_to_string(&path).unwrap();
        let aliases = Aliases::parse(&path, &body).unwrap();

        assert_eq!(body, TEMPLATE);
        assert_eq!(aliases.icon_for("Minecraft 1.21.1", "x"), None);
    }
}
