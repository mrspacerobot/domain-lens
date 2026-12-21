use std::process::Command;

fn run(arguments: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_domain-lens"))
        .args(arguments)
        .output()
        .expect("the CLI should start")
}

#[test]
fn help_is_shown_by_default_and_on_request() {
    for arguments in [&[][..], &["--help"][..], &["-h"][..]] {
        let output = run(arguments);
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("Usage: domain-lens"));
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn version_is_shown_on_request() {
    for argument in ["--version", "-V"] {
        let output = run(&[argument]);
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            concat!("domain-lens ", env!("CARGO_PKG_VERSION"))
        );
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn invalid_arguments_fail_with_a_usage_hint() {
    for arguments in [&["bananas"][..], &["--help", "extra"][..]] {
        let output = run(arguments);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--help"));
    }
}
