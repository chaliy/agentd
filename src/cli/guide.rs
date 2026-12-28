//! `agentd guide`: everything a coding agent needs, as one document.
//!
//! Decision: the guide is the public skill plus the command reference this
//! binary generates, not a third text to keep in step. A guide printed by
//! the binary also matches its version, which a web page may not.

use anyhow::Result;
use clap::Command;

use super::output::Failure;

const SKILL: &str = include_str!("../../skills/agentd/SKILL.md");

/// The skill's guides, in reading order.
const TOPICS: [(&str, &str); 8] = [
    (
        "setup",
        include_str!("../../skills/agentd/references/setup.md"),
    ),
    (
        "verify",
        include_str!("../../skills/agentd/references/verify.md"),
    ),
    (
        "agents",
        include_str!("../../skills/agentd/references/agents.md"),
    ),
    (
        "app-integration",
        include_str!("../../skills/agentd/references/app-integration.md"),
    ),
    (
        "tools",
        include_str!("../../skills/agentd/references/tools.md"),
    ),
    (
        "multi-tenant",
        include_str!("../../skills/agentd/references/multi-tenant.md"),
    ),
    (
        "production",
        include_str!("../../skills/agentd/references/production.md"),
    ),
    (
        "troubleshooting",
        include_str!("../../skills/agentd/references/troubleshooting.md"),
    ),
];

pub fn print(topic: Option<&str>) -> Result<()> {
    let text = render(topic).ok_or_else(|| {
        let names: Vec<_> = TOPICS.iter().map(|(name, _)| *name).collect();
        Failure::new(
            "no_such_topic",
            format!("no guide {:?}", topic.unwrap_or_default()),
        )
        .hint(format!("Topics: {}, commands", names.join(", ")))
    })?;
    println!("{}", text.trim_end());
    Ok(())
}

pub fn render(topic: Option<&str>) -> Option<String> {
    if let Some(topic) = topic {
        return match topic {
            "commands" => Some(commands()),
            _ => TOPICS
                .iter()
                .find(|(name, _)| *name == topic)
                .map(|(_, text)| (*text).to_owned()),
        };
    }
    // The front matter is for skill loaders.
    let skill = SKILL.splitn(3, "---\n").nth(2).unwrap_or(SKILL).trim();
    let mut parts = vec![skill.to_owned()];
    for (name, text) in TOPICS {
        parts.push(format!("<!-- references/{name}.md -->\n\n{}", text.trim()));
    }
    parts.push(commands());
    Some(parts.join("\n\n"))
}

/// Every command with its flags, from the parser itself.
fn commands() -> String {
    let mut root = super::args::Cli::grouped().color(clap::ColorChoice::Never);
    root.build();
    let mut out = String::from("# Command reference\n");
    for (_, names) in super::args::GROUPS {
        for name in names {
            if let Some(command) = root.find_subcommand_mut(name) {
                describe(command, &format!("agentd {name}"), &mut out);
            }
        }
    }
    out
}

fn describe(command: &mut Command, path: &str, out: &mut String) {
    let help = command.render_long_help().to_string();
    out.push_str(&format!(
        "\n## {path}\n\n```text\n{}\n```\n",
        help.trim_end()
    ));
    for sub in command.get_subcommands_mut() {
        let name = sub.get_name().to_owned();
        if name != "help" {
            describe(sub, &format!("{path} {name}"), out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_has_every_topic_and_every_command() {
        let guide = render(None).unwrap();
        assert!(guide.starts_with("# agentd"));
        for part in [
            "references/agents.md",
            "## agentd push",
            "## agentd sessions send",
            "## agentd service shard",
            "## agentd admin keys rotate",
            "## agentd logs",
            "--until-idle",
        ] {
            assert!(guide.contains(part), "{part} is missing");
        }
        // Each guide the skill names is one this binary prints.
        for line in SKILL.lines().filter(|line| line.contains("](references/")) {
            let name = line.split("](references/").nth(1).unwrap();
            let name = name.split(".md").next().unwrap();
            assert!(render(Some(name)).is_some(), "{name} is missing");
        }
        assert!(render(Some("nope")).is_none());
    }
}
