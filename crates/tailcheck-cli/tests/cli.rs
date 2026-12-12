use std::{fs, process::Command};
#[test]
fn init_then_validate_json() {
    let dir = std::env::temp_dir().join(format!("tailcheck-cli-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tailcheck.toml");
    let bin = env!("CARGO_BIN_EXE_tailcheck");
    let init = Command::new(bin)
        .args(["--format", "json", "init", "--path"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(init.status.success());
    let validation = Command::new(bin)
        .args(["--format", "json", "validate", "--config"])
        .arg(&path)
        .output()
        .unwrap();
    assert_eq!(validation.status.code(), Some(0));
    let body = String::from_utf8(validation.stdout).unwrap();
    assert!(body.contains("\"analysis_performed\":false"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn init_does_not_overwrite_existing_configuration() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("tailcheck-cli-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tailcheck.toml");
    fs::write(&path, "preserve me").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_tailcheck"))
        .args(["init", "--path"])
        .arg(&path)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(fs::read_to_string(&path).unwrap(), "preserve me");
    fs::remove_dir_all(dir).unwrap();
}
