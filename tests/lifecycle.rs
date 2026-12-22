mod common;
use std::{fs, time::Duration};
use tenon_host::{
    deployment::Root,
    lifecycle::{Instance, Retry, State},
};
use tokio::time::{Instant, sleep, timeout};

const SHORT: Duration = Duration::from_millis(100);
#[tokio::test]
async fn graceful_and_descendants() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    let pkg = common::worker(
        p,
        r#"
if not os.fork(): time.sleep(60);sys.exit()
send(id=1,result={})
send(id=1,method='tenon.ready',params={})
assert 'result' in json.loads(input())
assert json.loads(input())['method']=='tenon.shutdown'
open('stopped','w').close()
"#,
    );
    let root = Root::open(p).unwrap();
    let mut i = Instance::start(
        root.prepare(&pkg.modules()[0], p).unwrap(),
        Duration::from_secs(3),
    )
    .unwrap();
    let group = i.peer.child.id().unwrap();
    while i.state() != State::Ready {
        i.poll(true).unwrap();
        sleep(Duration::from_millis(5)).await;
    }
    i.shutdown("disabled", Duration::from_secs(1))
        .await
        .unwrap();
    assert!(p.join("stopped").exists());
    assert_eq!(unsafe { libc::kill(-(group as i32), 0) }, -1);
}
#[tokio::test]
async fn timeout_and_exit() {
    for script in [
        "time.sleep(30)",
        "sys.exit(1)",
        "send(id=1,result={});time.sleep(30)",
    ] {
        let t = tempfile::tempdir().unwrap();
        let p = t.path();
        let pkg = common::worker(p, script);
        let root = Root::open(p).unwrap();
        let mut i = Instance::start(root.prepare(&pkg.modules()[0], p).unwrap(), SHORT).unwrap();
        let pid = i.peer.child.id().unwrap();
        timeout(Duration::from_secs(2), async {
            while i.poll(true).is_ok() {
                assert_eq!(i.state(), State::Starting);
                sleep(Duration::from_millis(5)).await;
            }
            i.shutdown("failed", SHORT).await.unwrap();
        })
        .await
        .unwrap();
        assert!(fs::metadata(format!("/proc/{pid}")).is_err());
    }
}
#[test]
fn bounded_retry() {
    let t = Instant::now();
    let mut r = Retry::default();
    for s in [1, 2, 4, 8, 16] {
        assert_eq!(r.failure(t), Some(t + Duration::from_secs(s)));
    }
    assert!(r.failure(t).is_none());
    assert!(r.failure(t + Duration::from_secs(60)).is_some());
}
