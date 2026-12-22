//! 宿主事件循环。每次处理一个连接事件后先传播目录变化，再读取下一条消息。
use crate::{
    deployment::{Root, invalid},
    discovery::{Catalog, Grants, Ready, View},
    identity::ModuleId,
    lifecycle::{Instance, Retry, State, reject, success},
};
mod routing;
use serde_json::Value;
use std::{collections::BTreeMap, io, path::PathBuf, time::Duration};
use tokio::{task::JoinHandle, time::Instant};

struct Live {
    process: Instance,
    view: View,
    wait_for: std::collections::BTreeSet<ModuleId>,
    drain: Option<(Instant, &'static str)>,
}
#[derive(Default)]
struct Slot {
    live: Option<Live>,
    retiring: Option<JoinHandle<io::Result<()>>>,
    retry: Retry,
    after: Option<Instant>,
    fault: Option<String>,
}

pub struct Host {
    root: Root,
    catalog: Catalog,
    paths: BTreeMap<ModuleId, PathBuf>,
    slots: BTreeMap<ModuleId, Slot>,
    ready: Ready,
    calls: routing::Calls,
    pub grace: Duration,
    pub startup: Duration,
}
impl Host {
    pub fn new(
        root: Root,
        catalog: Catalog,
        paths: BTreeMap<ModuleId, PathBuf>,
    ) -> io::Result<Self> {
        if catalog.iter().any(|(id, e)| {
            id != &e.module.id || !paths.contains_key(id) || e.module.protocol.to_string() != "1.0"
        }) {
            return Err(invalid("invalid deployment"));
        }
        let slots = catalog
            .keys()
            .map(|id| (id.clone(), Slot::default()))
            .collect();
        Ok(Self {
            root,
            catalog,
            paths,
            slots,
            ready: Ready::new(),
            calls: Default::default(),
            grace: Duration::from_secs(10),
            startup: Duration::from_secs(30),
        })
    }
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }
    pub fn state(&self, id: &ModuleId) -> State {
        let s = &self.slots[id];
        if s.retiring.is_some() {
            State::Stopping
        } else if let Some(l) = &s.live {
            l.process.state()
        } else if !self.catalog[id].enabled {
            State::Stopped
        } else if s.fault.is_some() {
            State::Failed
        } else {
            State::Waiting
        }
    }
    pub fn fault(&self, id: &ModuleId) -> Option<&str> {
        self.slots[id].fault.as_deref()
    }
    pub fn instance(&self, id: &ModuleId) -> Option<&str> {
        Some(self.slots.get(id)?.live.as_ref()?.process.peer.instance())
    }
    pub fn authorize(&mut self, id: &ModuleId, grants: Grants) -> io::Result<()> {
        self.catalog
            .get_mut(id)
            .ok_or(invalid("unknown module"))?
            .grants = grants;
        self.reconcile();
        Ok(())
    }
    pub fn set_enabled(&mut self, id: &ModuleId, on: bool, cascade: bool) -> io::Result<()> {
        if !self.catalog.contains_key(id) {
            return Err(invalid("unknown module"));
        }
        if !on && !cascade {
            let mut future = self.ready.clone();
            future.remove(id);
            if self.slots.iter().any(|(k, s)| {
                k != id && s.live.is_some() && !self.catalog[k].satisfied(&self.catalog, &future)
            }) {
                return Err(invalid("required by running module"));
            }
        }
        self.catalog.get_mut(id).unwrap().enabled = on;
        let s = self.slots.get_mut(id).unwrap();
        s.fault = None;
        s.after = None;
        s.retry = Retry::default();
        if !on {
            self.ready.remove(id);
            self.drain(id, "disabled");
            self.reconcile();
        }
        Ok(())
    }
    fn retire(&mut self, id: &ModuleId, reason: &'static str) {
        self.ready.remove(id);
        let s = self.slots.get_mut(id).unwrap();
        if let Some(mut live) = s.live.take() {
            live.process.stop();
            let grace = self.grace;
            s.retiring = Some(tokio::spawn(async move {
                live.process.shutdown(reason, grace).await
            }));
        }
    }
    fn drain(&mut self, id: &ModuleId, reason: &'static str) {
        self.ready.remove(id);
        // 只沿本轮已经摘除的必要提供者建立等待边，按传播顺序避免形成环。
        if reason == "dependency_lost"
            && let Some(l) = &self.slots[id].live
        {
            for p in l.view.required_providers(&self.catalog[id]) {
                if let Some(upstream) = self.slots.get_mut(&p).and_then(|s| s.live.as_mut())
                    && upstream.drain.is_some()
                {
                    upstream.wait_for.insert(id.clone());
                }
            }
        }
        if let Some(live) = self.slots.get_mut(id).unwrap().live.as_mut() {
            live.process.stop();
            live.drain
                .get_or_insert((Instant::now() + self.grace, reason));
        }
    }
    fn fail(&mut self, id: &ModuleId, e: io::Error) {
        self.retire(id, "failed");
        let s = self.slots.get_mut(id).unwrap();
        s.fault = Some(e.to_string());
        s.after = if e.kind() == io::ErrorKind::InvalidData {
            None
        } else {
            s.retry.failure(Instant::now())
        };
    }
    fn reconcile(&mut self) {
        loop {
            let mut lost = vec![];
            let mut failed = vec![];
            for (id, slot) in &mut self.slots {
                let Some(live) = &mut slot.live else { continue };
                let e = &self.catalog[id];
                if !e.enabled || live.drain.is_some() {
                    continue;
                }
                if !e.satisfied(&self.catalog, &self.ready) {
                    lost.push(id.clone());
                    continue;
                }
                let sent = live
                    .view
                    .refresh(e, &self.catalog, &self.ready)
                    .and_then(|changes| {
                        for v in changes {
                            live.process.peer.send(&v)?;
                        }
                        Ok(())
                    });
                if let Err(e) = sent {
                    failed.push((id.clone(), e));
                }
            }
            if lost.is_empty() && failed.is_empty() {
                break;
            }
            for id in lost {
                self.drain(&id, "dependency_lost")
            }
            for (id, e) in failed {
                self.fail(&id, e)
            }
        }
    }
    fn start(&self, id: &ModuleId) -> io::Result<Live> {
        let e = &self.catalog[id];
        let mut l = self
            .root
            .prepare(&e.module, &self.paths[id])
            .map_err(|_| invalid("invalid deployment resources"))?;
        let mut view = View::new(l.params["instance"].as_str().unwrap());
        view.refresh(e, &self.catalog, &self.ready)?;
        l.params["dependencies"] = view.initial(e)?;
        Ok(Live {
            process: Instance::start(l, self.startup)?,
            view,
            drain: None,
            wait_for: Default::default(),
        })
    }
    fn message(&mut self, id: &ModuleId, v: Value) -> io::Result<()> {
        if self.route(id, &v)? {
            return Ok(());
        }
        let Some(req) = v["id"].as_u64() else {
            return Ok(());
        };
        let live = self.slots[id].live.as_ref().unwrap();
        let reply = match v["method"].as_str() {
            Some("tenon.services") if live.drain.is_some() => reject(req, -32008, "invalid_state"),
            Some("tenon.services") => v["params"]["service"]
                .as_str()
                .and_then(|s| live.view.query(s))
                .map(|v| success(req, v))
                .unwrap_or_else(|| reject(req, -32003, "permission_denied")),
            Some(_) => reject(req, -32601, "method_not_found"),
            None => return Ok(()),
        };
        live.process.peer.send(&reply)
    }
    pub async fn tick(&mut self) {
        self.expire();
        let keys: Vec<_> = self.slots.keys().cloned().collect();
        for id in &keys {
            let waiting = self.slots[id]
                .live
                .as_ref()
                .is_some_and(|l| l.wait_for.iter().any(|k| self.state(k) == State::Stopping));
            let slot = self.slots.get_mut(id).unwrap();
            if let Some(task) = &mut slot.retiring {
                if !task.is_finished() {
                    continue;
                }
                if !matches!(task.await, Ok(Ok(()))) {
                    slot.fault = Some("reap failed".into());
                    slot.after = None;
                }
                slot.retiring = None;
            }
            if !self.catalog[id].enabled && slot.live.is_none() {
                continue;
            }
            if slot.live.is_none() {
                if slot.fault.is_some() && slot.after.is_none_or(|t| t > Instant::now()) {
                    continue;
                }
                if !self.catalog[id].satisfied(&self.catalog, &self.ready) {
                    continue;
                }
                match self.start(id) {
                    Ok(live) => {
                        let s = self.slots.get_mut(id).unwrap();
                        s.fault = None;
                        s.live = Some(live);
                    }
                    Err(e) => self.fail(id, e),
                }
                continue;
            }
            let live = slot.live.as_mut().unwrap();
            if let Some((end, why)) = live.drain
                && (end <= Instant::now()
                    || (!waiting
                        && !self
                            .calls
                            .values()
                            .any(|c| &c.source == id || &c.target == id)))
            {
                self.retire(id, why);
                continue;
            }
            let before = live.process.state();
            let result = live.process.poll(true);
            let activated = before != live.process.state();
            if activated {
                self.ready
                    .insert(id.clone(), live.process.peer.instance().to_string());
                self.reconcile();
            }
            if let Err(e) = result.and_then(|v| match v {
                Some(v) => self.message(id, v),
                None => Ok(()),
            }) {
                if self.state(id) == State::Stopping {
                    self.retire(id, "stopping")
                } else {
                    self.fail(id, e);
                }
                self.reconcile();
            }
        }
        tokio::task::yield_now().await;
    }
    pub async fn shutdown(&mut self) {
        let ids: Vec<_> = self.slots.keys().cloned().collect();
        for id in &ids {
            self.drain(id, "host_shutdown");
        }
        while self.slots.values().any(|s| s.live.is_some()) {
            self.expire();
            for id in &ids {
                if let Some(live) = self.slots.get_mut(id).unwrap().live.as_mut() {
                    if live.drain.unwrap().0 <= Instant::now()
                        || !self
                            .calls
                            .values()
                            .any(|c| &c.source == id || &c.target == id)
                    {
                        self.retire(id, "host_shutdown");
                        continue;
                    }
                    if let Ok(Some(v)) = live.process.poll(false) {
                        let _ = self.message(id, v);
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        for s in self.slots.values_mut() {
            if let Some(t) = s.retiring.take() {
                let _ = t.await;
            }
        }
    }
}
