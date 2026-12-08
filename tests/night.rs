use std::path::{Path, PathBuf};
use std::process::Command;

const PICKS: &str = r#"[{"title":"Night demo one","kind":"build","why":"came up twice","brief":"make hello.txt","candidates":[1]},{"title":"Night demo two","kind":"research","why":"came up once","brief":"write a report","candidates":[2]}]"#;

fn script(dir: &Path, name: &str, build: &str) -> PathBuf {
    let path = dir.join(format!("{name}.sh"));
    let body = format!(
        r#"#!/bin/sh
p="$1"
case "$p" in
  *"choosing work"*) echo "Sure, here is tonight's plan:"; echo '{PICKS}' ;;
  *"grill this idea"*) sleep 1; printf '# Grill\n\n1. What? Answer.\n' > GRILL.md; printf '# Spec\n\nhello.txt\n' > SPEC.md; echo grilled ;;
  *) {build} ;;
esac
"#
    );
    std::fs::write(&path, body).unwrap();
    path
}

fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().to_path_buf();
    let notes = root.join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(
        notes.join("ideas.md"),
        "# Ideas\n- [ ] Make a tiny hello file generator for the demo\n- [ ] Research how agents report usage limits\nIdea: a menu bar moon that shows tokens left\n",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("norepos")).unwrap();
    let sleepy = script(
        &root,
        "sleepy",
        r#"echo "started by sleepy" > NOTES.md; echo "You've hit your limit · try again in 2 seconds"; exit 1"#,
    );
    let steady = script(
        &root,
        "steady",
        r#"sleep 1; echo hello > hello.txt; printf '# Done\n\nmade hello.txt\n' > DONE.md; echo finished"#,
    );
    let config = root.join("config.toml");
    std::fs::write(
        &config,
        format!(
            r#"first_pick = 2
max_tasks = 2
[sources]
only = ["markdown"]
markdown = ["{notes}"]
repos = ["{norepos}"]
[agents.sleepy]
command = ["sh", "{sleepy}", "{{prompt}}"]
[agents.steady]
command = ["sh", "{steady}", "{{prompt}}"]
"#,
            notes = notes.display(),
            norepos = root.join("norepos").display(),
            sleepy = sleepy.display(),
            steady = steady.display(),
        ),
    )
    .unwrap();
    (tmp, root, config)
}

fn sleepytoken(root: &Path, config: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sleepytoken"));
    cmd.env("SLEEPYTOKEN_HOME", root.join("state"))
        .env("NO_COLOR", "1")
        .arg("--config")
        .arg(config);
    cmd
}

#[test]
fn ideas_come_from_notes() {
    let (_tmp, root, config) = setup();
    let out = sleepytoken(&root, &config)
        .args(["ideas", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let ideas: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let texts: Vec<String> = ideas
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["text"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(texts.len(), 3, "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("menu bar moon")));
}
