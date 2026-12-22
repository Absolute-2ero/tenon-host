mod common;
use common::worker;
#[path = "common/cluster.rs"]
mod cluster;
use cluster::*;
use tenon_host::{discovery::Grants, lifecycle::State};
const PROVIDER: &str = r#"
send(id=1,result={})
send(id=1,method="tenon.ready",params={})
for line in sys.stdin:
 v=json.loads(line)
 if v.get("method")=="tenon.shutdown":break
 if v.get("method")!="tenon.invoke":continue
 p=v["params"]
 assert p["caller"]["module"]=="demo.minimal.c" and p["version"]=="1.2"
 if p["method"]=="slow":time.sleep(.12)
 if p["method"]=="hold":
  open("admitted","w").close()
  while not os.path.exists("release"):time.sleep(.005)
 send(id=v["id"],result=[init["params"]["module"]["id"],p["method"]])
"#;
const CONSUMER: &str = r#"
send(id=1,result={})
send(id=1,method="tenon.ready",params={})
def receive(i):
 while True:
  v=json.loads(input())
  if v.get("id")==i:return v
receive(1)
send(id=2,method="tenon.services",params={"service":"demo.x"})
bindings=receive(2)["result"]["bindings"]
assert len(bindings)==2
b=next(x for x in bindings if x["provider"]=="demo.minimal.q")["id"]
def call(i,method,binding=b,ms=2000):
 send(id=i,method="tenon.call",params=dict(binding=binding,method=method,arguments={},timeout_ms=ms))
 return receive(i)
assert call(3,"bad","untrusted")["error"]["code"]==-32002
assert call(4,"slow",ms=40)["error"]["data"]["execution"]=="unknown"
assert call(5,"fast")["result"]==["demo.minimal.q","fast"]
assert call(6,"hold")["result"]==["demo.minimal.q","hold"]
assert call(7,"again")["error"]["code"]==-32002
open("passed","w").close()
for line in sys.stdin:
 if json.loads(line).get("method")=="tenon.shutdown":break
"#;
#[tokio::test]
async fn selection_timeout_and_revocation() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    let mut c = entry("c", "", "x");
    c.enabled = false;
    let mut h = host(
        p,
        vec![
            (entry("p", "x", ""), PROVIDER),
            (entry("q", "x", ""), PROVIDER),
            (c, CONSUMER),
        ],
    );
    until(&mut h, |h| {
        ["p", "q"].iter().all(|k| h.state(&id(k)) == State::Ready)
    })
    .await;
    h.set_enabled(&id("c"), true, false).unwrap();
    until(&mut h, |_| p.join("demo.minimal.q/admitted").exists()).await;
    h.authorize(&id("q"), Grants::default()).unwrap();
    std::fs::write(p.join("demo.minimal.q/release"), "").unwrap();
    until(&mut h, |_| p.join("demo.minimal.c/passed").exists()).await;
    h.shutdown().await;
}
