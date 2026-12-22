mod common;
use std::{
    fs,
    io::Write,
    os::unix::fs::symlink,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const MODULE: &str = r#"
data=init["params"]["resources"]["data"]
def path(f):return os.path.join(data,f)
send(id=1,result={})
if os.path.exists(path("hold")):
 open(path("started"),"w").close()
 sys.stdin.read()
 sys.exit()
send(id=1,method="tenon.ready",params={})
assert "result" in json.loads(input())
if not os.path.exists(path("started")):
 send(id=2,method="tenon.install",params={})
 assert json.loads(input())["error"]["code"]==-32601
open(path("alive"),"w").close()
for line in sys.stdin:
 if json.loads(line).get("method")=="tenon.shutdown":
  open(path("stopped"),"w").close()
  break
"#;
const ID: &str = "demo.minimal.worker";
fn cli(p: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_tenon"));
    c.arg("--root").arg(p);
    c
}
fn ok(p: &Path, args: &[&str]) -> String {
    let r = cli(p).args(args).output().unwrap();
    assert!(
        r.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&r.stderr)
    );
    String::from_utf8(r.stdout).unwrap()
}
fn wait(path: &Path) {
    let end = Instant::now() + Duration::from_secs(5);
    while !path.exists() {
        assert!(Instant::now() < end, "missing {path:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn package(p: &Path, v: &str) {
    common::worker(p, MODULE);
    fs::write(
        p.join("package.toml"),
        include_str!("fixtures/minimal/package.toml").replace("1.0.0", v),
    )
    .unwrap();
}

#[test]
fn interrupted_switch_resumes_and_preserves_data() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("root");
    let p = &root;
    let src = tempfile::tempdir().unwrap();
    let source = src.path().to_str().unwrap();
    package(src.path(), "1.0.0");
    ok(p, &["install", source, "--approve"]);
    assert!(ok(p, &["status"]).contains("enabled=false"));
    let data = p.join("data").join(ID);
    assert!(!data.join("alive").exists());
    ok(p, &["enable", ID]);
    fs::write(data.join("kept"), "synthetic").unwrap();
    let config = p.join("config/demo.minimal.worker.toml");
    fs::write(&config, "n=1").unwrap();
    package(src.path(), "2.0.0");
    fs::write(data.join("hold"), "").unwrap();
    let mut update = cli(p)
        .args(["upgrade", source, "--approve", "--compatible"])
        .spawn()
        .unwrap();
    wait(&data.join("started"));
    assert!(!cli(p).arg("run").output().unwrap().status.success());
    update.kill().unwrap();
    update.wait().unwrap();
    let state = ok(p, &["status"]);
    assert!(state.contains("verifying demo.minimal from 1.0.0") && state.contains("enabled=true"));
    fs::remove_file(data.join("hold")).unwrap();
    ok(p, &["recover"]);
    let state = ok(p, &["status"]);
    assert!(state.contains("2.0.0") && !state.contains("verifying"));
    assert_eq!(
        fs::read_dir(p.join("packages/demo.minimal"))
            .unwrap()
            .count(),
        1
    );
    wait(&data.join("alive"));
    wait(&data.join("stopped"));
    ok(p, &["uninstall", "demo.minimal"]);
    assert_eq!(fs::read_to_string(data.join("kept")).unwrap(), "synthetic");
    assert_eq!(fs::read_to_string(config).unwrap(), "n=1");
    assert_eq!(
        fs::read_dir(p.join("packages/demo.minimal"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn isolated_console_and_package_validation() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let src = tempfile::tempdir().unwrap();
    let source = src.path().to_str().unwrap();
    package(src.path(), "1.0.0");
    symlink("/bin/true", src.path().join("link")).unwrap();
    let install = ["install", source, "--approve"];
    assert!(!cli(p).args(install).output().unwrap().status.success());
    fs::remove_file(src.path().join("link")).unwrap();
    ok(p, &install);
    assert!(
        !cli(p)
            .args(["grant", ID, "provide", "demo.admin"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let mut host = cli(p).arg("run").stdin(Stdio::piped()).spawn().unwrap();
    let mut input = host.stdin.take().unwrap();
    writeln!(input, "enable {ID}").unwrap();
    let data = p.join("data").join(ID);
    wait(&data.join("alive"));
    writeln!(input, "disable {ID}").unwrap();
    wait(&data.join("stopped"));
    writeln!(input, "stop").unwrap();
    assert!(host.wait().unwrap().success());
    assert!(ok(p, &["status"]).contains("enabled=false"));
}
