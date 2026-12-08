//! `tanny skill`: the agent skill of the Temporal Typing release this
//! Tanny conforms to, so an agent reads the one that matches what it runs.

use std::process::ExitCode;

use tanny_cli::SkillArgs;

/// Each file of the skill, by its path in the skill's directory: copies of
/// `tests/temporal-typing/skills/temporal-typing`, which a test holds equal.
pub const FILES: &[(&str, &str)] =
    &[("SKILL.md", include_str!("../skill/SKILL.md")), ("references/patterns.md", include_str!("../skill/references/patterns.md"))];

pub fn print(args: &SkillArgs) -> ExitCode {
    let name = args.file.as_deref().unwrap_or("SKILL.md");
    match FILES.iter().find(|(n, _)| *n == name) {
        Some((_, text)) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        None => {
            let names: Vec<&str> = FILES.iter().map(|(n, _)| *n).collect();
            eprintln!("the skill has no {name}; it has {}", names.join(", "));
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn the_skill_is_the_pinned_temporal_typing_s() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/temporal-typing/skills/temporal-typing");
        for (name, text) in super::FILES {
            let pinned = std::fs::read_to_string(source.join(name)).expect("the temporal-typing submodule");
            assert!(pinned == *text, "crates/tanny/skill/{name} differs from the pinned temporal-typing's: copy it over");
        }
        let mut pinned = Vec::new();
        for dir in [source.clone(), source.join("references")] {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_file() {
                    pinned.push(path.strip_prefix(&source).unwrap().to_string_lossy().into_owned());
                }
            }
        }
        pinned.sort();
        let mut ours: Vec<String> = super::FILES.iter().map(|(n, _)| n.to_string()).collect();
        ours.sort();
        assert_eq!(ours, pinned, "the skill's files are the pinned temporal-typing's");
    }
}
