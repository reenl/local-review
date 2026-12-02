use std::process::Command;

#[test]
fn review_accepts_arguments_and_exits_cleanly() -> Result<(), Box<dyn std::error::Error>> {
    let spawned = Command::new(env!("CARGO_BIN_EXE_review"))
        .args(["main", "HEAD"])
        .output()?;
    let stdout = String::from_utf8_lossy(&spawned.stdout).into_owned();
    assert!(spawned.status.success(), "exit {:?}", spawned.status.code());
    assert_eq!(stdout, "hello world\n");
    Ok(())
}
