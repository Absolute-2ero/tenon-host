use super::*;
use crate::lifecycle::State;
use std::{
    io::{BufRead, Read},
    time::Duration,
};
use tokio::{
    signal::unix::{SignalKind, signal},
    sync::mpsc,
    time::{Instant, sleep},
};

fn commands() -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel(8);
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        loop {
            let mut line = String::new();
            match input.by_ref().take(4097).read_line(&mut line) {
                Ok(1..=4096) => {
                    if tx.blocking_send(line).is_err() {
                        break;
                    }
                }
                _ => break,
            }
        }
    });
    rx
}
fn control(host: &mut Host, root: &Path, state: &mut StateFile, line: &str) -> io::Result<bool> {
    let args: Vec<_> = line.split_whitespace().collect();
    match args.as_slice() {
        ["stop"] => return Ok(true),
        ["status"] => {
            for id in host.catalog().keys() {
                println!("{id} {:?} {:?}", host.state(id), host.fault(id));
            }
            return Ok(false);
        }
        _ => (),
    }
    let mut next = StateFile {
        format: 1,
        active: state.active.clone(),
        pending: None,
        garbage: vec![],
    };
    let id = next.change(&args)?;
    let (new, _) = next.deployment(root)?;
    if args[0] == "enable" || args[0] == "disable" {
        if args[0] == "disable" && args.len() == 2 {
            protect(host.catalog(), &new)?;
        }
        host.set_enabled(&id, new[&id].enabled, args.len() == 3)?;
    } else {
        host.authorize(&id, new[&id].grants.clone())?;
    }
    storage::save(root, &next)?;
    *state = next;
    Ok(false)
}

async fn verify(host: &mut Host, root: &Path, state: &mut StateFile) -> io::Result<()> {
    let Some(up) = &state.pending else {
        return Ok(());
    };
    let targets: Vec<_> = state.active[&up.package]
        .modules
        .iter()
        .filter(|(_, p)| p.enabled)
        .map(|(name, _)| {
            name.parse::<ModuleId>()
                .map_err(|_| invalid("invalid module"))
        })
        .collect::<io::Result<_>>()?;
    let end = Instant::now() + host.startup;
    loop {
        host.tick().await;
        if targets.iter().all(|id| host.state(id) == State::Ready) {
            break;
        }
        if Instant::now() >= end || targets.iter().any(|id| host.state(id) == State::Failed) {
            return Err(invalid("upgrade unverified: repair deployment and recover"));
        }
        sleep(Duration::from_millis(5)).await;
    }
    let up = state.pending.take().unwrap();
    state.garbage.push((up.package, up.previous));
    storage::save(root, state)?;
    storage::collect(root, state)
}

pub(super) async fn run(
    root: Root,
    mut state: StateFile,
    catalog: Catalog,
    paths: Paths,
    verify_only: bool,
) -> io::Result<()> {
    let dir = root.path().to_owned();
    let mut term = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    // 离线验证只启动升级目标及其声明可见的候选，避免触发无关自主任务。
    let mut catalog = catalog;
    if verify_only && let Some(up) = &state.pending {
        let mut selected: BTreeSet<_> = catalog
            .keys()
            .filter(|id| {
                state.active[&up.package]
                    .modules
                    .get(id.as_str())
                    .is_some_and(|p| p.enabled)
            })
            .cloned()
            .collect();
        loop {
            let before = selected.len();
            for id in selected.clone() {
                let e = &catalog[&id];
                for (candidate, p) in &catalog {
                    if e.module.requires.iter().any(|r| e.eligible(r, p).is_some()) {
                        selected.insert(candidate.clone());
                    }
                }
            }
            if selected.len() == before {
                break;
            }
        }
        for (id, entry) in &mut catalog {
            entry.enabled &= selected.contains(id);
        }
    }
    let mut host = Host::new(root, catalog, paths)?;
    let result = async {
        verify(&mut host, &dir, &mut state).await?;
        if verify_only {
            return Ok(());
        }
        let mut input = commands();
        loop {
            host.tick().await;
            tokio::select! {
            _=term.recv()=>break,
            _=interrupt.recv()=>break,
            Some(line)=input.recv()=>match control(&mut host,&dir,&mut state,&line){
            Ok(true)=>break,Ok(false)=>println!("ok"),
            Err(e) if e.kind()==io::ErrorKind::InvalidData=>eprintln!("{e}"),
            Err(e)=>return Err(e)
            },
            _=sleep(Duration::from_millis(5))=>{}
            }
        }
        Ok(())
    }
    .await;
    host.shutdown().await;
    result
}
