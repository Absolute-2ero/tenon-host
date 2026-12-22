mod common;
use serde_json::json;
use tenon_host::{
    deployment::Root,
    rpc::{self, Peer},
};
use tokio::io::BufReader;

#[tokio::test]
async fn frames() {
    let msg = json!({"jsonrpc":"2.0","id":1,"result":null});
    let bytes = rpc::encode(&msg).unwrap();
    let pair = bytes.repeat(2);
    for capacity in [1, 4096] {
        let mut reader = BufReader::with_capacity(capacity, pair.as_slice());
        for _ in 0..2 {
            assert_eq!(rpc::read(&mut reader).await.unwrap(), msg);
        }
        assert!(rpc::read(&mut reader).await.is_err());
    }
    for mut bad in [
        &bytes[..bytes.len() - 1],
        b"[]\n",
        b"\xff\n",
        &vec![b'a'; rpc::LIMIT],
    ] {
        assert!(rpc::read(&mut bad).await.is_err());
    }
}

#[tokio::test]
async fn independent_directions() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    let pkg = common::worker(
        p,
        r#"
assert 'HOME' not in os.environ and 'PATH' not in os.environ
send(id=1,method='tenon.services',params={})
assert json.loads(input())['result']==42
send(id=1,result={})
"#,
    );
    let root = Root::open(p).unwrap();
    let start = || root.prepare(&pkg.modules()[0], p).unwrap();
    let mut peer = Peer::spawn(start()).unwrap();
    let msg = peer.incoming.recv().await.unwrap().unwrap();
    assert_eq!(msg["method"], "tenon.services");
    peer.send(&json!({"jsonrpc":"2.0","id":1,"result":42}))
        .unwrap();
    assert_eq!(
        peer.incoming.recv().await.unwrap().unwrap()["result"],
        json!({})
    );
    assert!(peer.child.wait().await.unwrap().success());
    std::fs::write(
        p.join("config/demo.minimal.worker.toml"),
        format!("x='{}'", "a".repeat(rpc::LIMIT - 5)),
    )
    .unwrap();
    assert!(Peer::spawn(start()).is_err());
}
