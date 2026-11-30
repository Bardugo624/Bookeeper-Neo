use bookeeper_admin_core::host::{Cmd, FakeHost, HostKind};
use bookeeper_admin_core::model::{OpKind, TechKind};
use bookeeper_admin_core::progress::{run_logged, VecSink};

#[tokio::test]
async fn run_logged_shows_the_command_the_output_and_the_result() {
    let host = FakeHost::new(HostKind::Ssh);
    host.ok(
        "sudo -n docker compose",
        "line one\nsetup ABCD-EFGH-JKMN here\nurl?key=AIzaSECRET&x=1\n",
    );
    host.fail("false", 3, "oops");
    let sink = VecSink::new();
    let id = "s1".to_string();

    let out = run_logged(
        &host,
        &sink,
        &id,
        OpKind::Install,
        &Cmd::new("docker").args(&["compose", "up"]).sudo(true),
    )
    .await
    .unwrap();
    assert!(
        out.stdout.contains("ABCD-EFGH-JKMN"),
        "the caller gets the real output"
    );
    run_logged(&host, &sink, &id, OpKind::Install, &Cmd::new("false"))
        .await
        .unwrap();

    let lines = sink.tech_lines();
    assert_eq!(lines[0].kind, TechKind::Cmd);
    assert_eq!(lines[0].text, "sudo -n docker compose up");
    let shown: Vec<&str> = lines
        .iter()
        .filter(|l| l.kind == TechKind::Out)
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(shown[1], "setup ‹codice› here");
    assert_eq!(shown[2], "url?key=‹segreto›&x=1");
    assert!(lines.iter().any(|l| l.kind == TechKind::Ok));
    let err = lines.last().unwrap();
    assert_eq!((err.kind, err.text.as_str()), (TechKind::Err, "exit 3"));
}

#[tokio::test]
async fn run_logged_shows_at_most_40_lines_of_output() {
    let host = FakeHost::new(HostKind::Ssh);
    let text: String = (0..100).map(|i| format!("l{i}\n")).collect();
    host.ok("noisy", &text);
    let sink = VecSink::new();
    run_logged(
        &host,
        &sink,
        &"s1".to_string(),
        OpKind::Update,
        &Cmd::new("noisy"),
    )
    .await
    .unwrap();
    let n = sink
        .tech_lines()
        .iter()
        .filter(|l| l.kind == TechKind::Out)
        .count();
    assert_eq!(n, 40);
}
