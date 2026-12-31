use clap::Parser;

use super::args::GROUPS;
use super::{
    Cli, InstallOptions, Mode, parse_services, require_data_plane, require_hosted_security,
    require_install_link, require_shard_listener_token,
};

#[test]
fn service_roots_are_named_and_operator_configured() {
    let parsed = Cli::try_parse_from([
        "agentd",
        "serve",
        "--dev",
        "--service",
        "catalog=https://catalog.example/api",
    ])
    .unwrap();
    let Mode::Serve { services, .. } = parsed.command else {
        panic!("serve command");
    };
    assert_eq!(
        parse_services(&services).unwrap()["catalog"],
        "https://catalog.example/api"
    );
    for spec in [
        "missing",
        "bad name=https://example.com",
        "cp=file:///etc",
        "cp=https://user:pass@example.com",
    ] {
        assert!(parse_services(&[spec.to_owned()]).is_err(), "{spec}");
    }
}

#[test]
fn restore_requires_one_layout() {
    let base = ["agentd", "restore", "--store", "memory://"];
    let one = ["--single-node-data", "/data/agentd"];
    let split = ["--topology", "cluster.json", "--shard", "0"];
    assert!(Cli::try_parse_from(base).is_err());
    assert!(Cli::try_parse_from(base.into_iter().chain(one)).is_ok());
    assert!(Cli::try_parse_from(base.into_iter().chain(split)).is_ok());
    assert!(Cli::try_parse_from(base.into_iter().chain(one).chain(split)).is_err());
    assert!(Cli::try_parse_from(base.into_iter().chain(one).chain(["--node", "1=/tmp"])).is_err());
}

#[test]
fn inspect_accepts_url_without_topology_and_rejects_both() {
    let parsed = Cli::try_parse_from([
        "agentd",
        "inspect",
        "--url",
        "https://agentd.example.com",
        "shards",
    ])
    .unwrap();
    assert!(matches!(
        parsed.command,
        Mode::Inspect { topology: None, .. }
    ));
    assert!(
        Cli::try_parse_from([
            "agentd",
            "inspect",
            "--url",
            "https://agentd.example.com",
            "--topology",
            "cluster.json",
            "shards",
        ])
        .is_err()
    );
    // A local server needs no address, and options may follow the subcommand.
    let parsed = Cli::try_parse_from([
        "agentd",
        "inspect",
        "session",
        "session_1",
        "--json",
        "--url",
        "http://127.0.0.1:27100",
    ])
    .unwrap();
    let Mode::Inspect { connection, .. } = parsed.command else {
        panic!("inspect command");
    };
    assert!(parsed.json);
    assert_eq!(connection.url, "http://127.0.0.1:27100");
    assert!(Cli::try_parse_from(["agentd", "inspect", "shards"]).is_ok());
}

#[test]
fn hosted_modes_refuse_missing_link_and_org_token_configuration() {
    assert!(require_hosted_security(None, Some("https://keys"), Some("dp-a"), false).is_err());
    assert!(require_hosted_security(Some("token"), None, Some("dp-a"), false).is_err());
    assert!(require_hosted_security(Some("token"), Some("https://keys"), None, false).is_err());
    assert!(
        require_hosted_security(Some("token"), Some("https://keys"), Some(", "), false).is_err()
    );
    assert!(
        require_hosted_security(Some("token"), Some("https://keys"), Some("dp-a,old"), false)
            .is_ok()
    );
    // An HA standalone install authenticates at its install gateway; its
    // shard still needs the fleet link and data-plane identity.
    assert!(require_hosted_security(Some("token"), None, Some("agentd"), true).is_ok());
    assert!(require_hosted_security(None, None, Some("agentd"), true).is_err());
    assert!(require_hosted_security(Some("token"), None, None, true).is_err());
    assert!(require_data_plane(None).is_err());
    assert!(require_data_plane(Some("dp-a")).is_ok());
    assert!(require_install_link(None).is_err());
    assert!(require_install_link(Some("token")).is_ok());
    assert!(require_install_link(Some(" ")).is_err());
}

#[test]
fn non_loopback_shard_listener_requires_a_token() {
    assert!(require_shard_listener_token("127.0.0.1:7001".parse().unwrap(), &None).is_ok());
    assert!(require_shard_listener_token("0.0.0.0:7001".parse().unwrap(), &None).is_err());
    assert!(
        require_shard_listener_token(
            "0.0.0.0:7001".parse().unwrap(),
            &Some(std::sync::Arc::from("token")),
        )
        .is_ok()
    );
}

#[test]
fn dev_environment_providers_default_on_but_can_be_disabled() {
    let options = InstallOptions {
        store: None,
        env_secrets: None,
        allow_secret_resolver: false,
        api_keys_file: None,
    };
    assert!(options.env_secrets(true));
    assert!(!options.env_secrets(false));

    let cli = Cli::try_parse_from(["agentd", "serve", "--dev", "--env-secrets=false"]).unwrap();
    let Mode::Serve { dev, options, .. } = cli.command else {
        panic!("expected serve command");
    };
    assert!(!options.env_secrets(dev));

    let cli = Cli::try_parse_from(["agentd", "serve", "--env-secrets"]).unwrap();
    let Mode::Serve { dev, options, .. } = cli.command else {
        panic!("expected serve command");
    };
    assert!(options.env_secrets(dev));
}

#[test]
fn a_statefulset_pod_names_its_ordinal() {
    assert_eq!(super::ordinal("shard0-2"), Some(2));
    assert_eq!(super::ordinal("executors-17"), Some(17));
    assert_eq!(super::ordinal("shard0"), None);
    assert_eq!(super::ordinal("shard0-x"), None);
}

#[test]
fn inline_push_requires_both_fields_and_never_allows_pruning() {
    let parse = |flags: &[&str]| {
        Cli::try_parse_from(
            ["agentd", "push", "helper"]
                .into_iter()
                .chain(flags.iter().copied()),
        )
    };
    assert!(parse(&["--model", "openai/test"]).is_err());
    assert!(parse(&["--instructions", "hello"]).is_err());
    let flags = ["--model", "openai/test", "--instructions", "hello"];
    assert!(parse(&flags).is_ok());
    assert!(parse(&[&flags[..], &["--prune"]].concat()).is_err());
    assert!(parse(&["--prune"]).is_ok());
}

#[test]
fn chat_starts_or_continues_a_session_but_not_both() {
    let parse = |args: &[&str]| {
        Cli::try_parse_from(["agentd", "chat"].into_iter().chain(args.iter().copied())).is_ok()
    };
    assert!(parse(&["helper"]));
    assert!(parse(&["--session", "session_1"]));
    assert!(!parse(&[]));
    assert!(!parse(&["helper", "--session", "session_1"]));
}

/// Each command's name with its help, short and long, subcommands included.
fn all_help() -> Vec<(String, String)> {
    fn walk(command: &mut clap::Command, path: &str, out: &mut Vec<(String, String)>) {
        out.push((path.to_owned(), command.render_help().to_string()));
        out.push((path.to_owned(), command.render_long_help().to_string()));
        for sub in command.get_subcommands_mut() {
            let path = format!("{path} {}", sub.get_name());
            walk(sub, &path, out);
        }
    }
    let mut root = Cli::grouped();
    root.build();
    let mut out = Vec::new();
    walk(&mut root, "agentd", &mut out);
    out
}

#[test]
fn local_workflow_leads_command_help() {
    let help = Cli::grouped().render_help().to_string();
    let commands: Vec<_> = help
        .lines()
        .skip_while(|line| *line != "Getting started:")
        .skip(1)
        .take(5)
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    assert_eq!(commands, ["serve", "init", "push", "run", "chat"]);
}

#[test]
fn every_command_is_in_one_help_group() {
    let mut grouped: Vec<_> = GROUPS
        .iter()
        .flat_map(|(_, names)| *names)
        .copied()
        .collect();
    let command = Cli::grouped();
    let mut commands: Vec<_> = command
        .get_subcommands()
        .filter(|sub| !sub.is_hide_set())
        .map(|sub| sub.get_name())
        .collect();
    grouped.sort_unstable();
    commands.sort_unstable();
    assert_eq!(grouped, commands);
}

#[test]
fn help_speaks_to_users_not_contributors() {
    for (path, help) in all_help() {
        for word in help.split_whitespace() {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            assert!(
                !word.ends_with(".rs") && !word.contains("::"),
                "`{path} --help` names source code: {word}"
            );
        }
        for note in ["Decision:", "THREAT[", "TM-"] {
            assert!(!help.contains(note), "`{path} --help` has a note: {note}");
        }
    }
}

#[test]
fn every_flag_and_argument_is_explained() {
    fn walk(command: &clap::Command, path: &str) {
        assert!(command.get_about().is_some(), "{path} has no help");
        for arg in command.get_arguments() {
            assert!(
                arg.get_help().is_some(),
                "{path} does not explain {}",
                arg.get_id()
            );
        }
        for sub in command.get_subcommands() {
            walk(sub, &format!("{path} {}", sub.get_name()));
        }
    }
    let mut root = Cli::grouped();
    root.build();
    walk(&root, "agentd");
}

#[test]
fn help_links_to_a_skill_that_exists() {
    let link = "https://github.com/everruns/agentd/blob/main/";
    for help in [
        Cli::grouped().render_help(),
        Cli::grouped().render_long_help(),
    ] {
        let help = help.to_string();
        let path = help
            .split_whitespace()
            .find_map(|word| word.strip_prefix(link))
            .expect("help links to the skill");
        assert!(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(path)
                .is_file(),
            "{path} is missing"
        );
    }
}

#[test]
fn everyday_commands_are_flat_and_operations_are_discoverable() {
    let cli = Cli::grouped();
    for name in ["client", "server", "internal"] {
        assert!(cli.find_subcommand(name).is_none());
    }
    for (name, expected) in [
        ("service", &["gateway", "shard", "executor", "fsd"][..]),
        (
            "admin",
            &[
                "backup",
                "restore-local",
                "restore",
                "restore-org",
                "controller",
                "store-check",
                "repack",
                "resources",
                "keys",
            ][..],
        ),
    ] {
        let group = cli.find_subcommand(name).unwrap();
        let visible: Vec<_> = group
            .get_subcommands()
            .filter(|s| !s.is_hide_set())
            .map(|s| s.get_name())
            .collect();
        assert_eq!(visible, expected);
        assert!(
            cli.clone()
                .try_get_matches_from(["agentd", name, "run"])
                .is_err()
        );
    }
    let parsed = Cli::read(["agentd", "doctor", "--json", "--namespace", "acme"]);
    assert_eq!(parsed.output, super::output::Output::Json);
    assert!(
        matches!(parsed.command,Mode::Doctor{connection} if connection.namespace.as_deref()==Some("acme"))
    );
    assert!(matches!(
        Cli::read(["agentd", "usage"]).command,
        Mode::UsageRecords { .. }
    ));
    assert!(matches!(
        Cli::read(["agentd", "admin", "resources"]).command,
        Mode::Resources
    ));
    let rotation = Cli::read([
        "agentd", "--json", "admin", "keys", "rotate", "--file", "keys", "app",
    ]);
    assert_eq!(rotation.output, super::output::Output::Json);
    assert!(matches!(rotation.command, Mode::RotateKey { .. }));
}

#[test]
fn service_commands_and_old_chart_arguments_select_the_same_roles() {
    for prefix in [vec!["service", "shard"], vec!["node"]] {
        let args = ["agentd"].into_iter().chain(prefix).chain([
            "--topology",
            "cluster.json",
            "--store",
            "memory://",
            "--shard",
            "0",
            "--data",
            "/data",
        ]);
        assert!(matches!(Cli::read(args).command, Mode::Node { .. }));
    }
    for role in ["gateway", "executor", "fsd"] {
        for path in [vec![role], vec!["service", role]] {
            let help = Cli::grouped()
                .try_get_matches_from(["agentd"].into_iter().chain(path).chain(["--help"]))
                .unwrap_err();
            assert_eq!(help.kind(), clap::error::ErrorKind::DisplayHelp);
        }
    }
}
