use super::*;
use rimcong_domain::{ModRecord, PackageId, Profile};
use serde_json::Value;
use std::{collections::HashSet, time::Instant};
pub fn id(s: &str) -> Result<PackageId> {
    PackageId::try_from(s.to_owned())
        .map_err(anyhow::Error::msg)
        .context(Usage)
}
fn row(m: &ModRecord, on: bool) -> Value {
    json!({"active":on,"name":m.name,"id":m.id,"author":m.author,"source":m.source})
}
fn locate<'a>(s: &'a Session, key: &PackageId) -> Result<&'a ModRecord> {
    s.mods
        .iter()
        .find(|m| &m.id == key)
        .with_context(|| format!("unknown package {key}"))
}
fn preview(
    s: &mut Session,
    before: &[PackageId],
    apply: &WriteOptions,
    explain: bool,
    strict: bool,
) -> Result<Output> {
    let report = s.report();
    let mut warnings = s.warnings.clone();
    warnings.extend(report.warnings);
    let write = apply.write && !report.blocked && (!strict || warnings.is_empty());
    let mut data =
        json!({"diff":Session::diff_ids(before,&s.current()),"active":s.active,"written":write});
    if explain {
        data["edges"] = json!(report.explanation);
        data["cycles"] = json!(report.cycles)
    }
    if write {
        s.save_checked(strict).context(Conflict)?
    }
    Ok(Output {
        data,
        warnings,
        blocked: report.blocked,
        code: 0,
    })
}
fn mods(s: &mut Session, cmd: Mods, strict: bool) -> Result<Output> {
    let before = s.active.clone();
    let active: HashSet<_> = before.iter().collect();
    let data = match cmd {
        Mods::List { warnings: true, .. } => {
            let r = s.report();
            let mut messages = s.warnings.clone();
            messages.extend(r.warnings);
            return Ok(Output {
                data: json!({"count":messages.len()}),
                warnings: messages,
                blocked: r.blocked,
                code: 0,
            });
        }
        Mods::List { active: true, .. } => {
            let items = before
                .iter()
                .enumerate()
                .map(|(j, key)| {
                    let mut item = locate(s,key).map(|m|row(m,true)).unwrap_or_else(|_| {
                    json!({"id":key,"name":"[missing]","active":true,"author":"-","source":"-"})
                });
                    item["order"] = json!(j + 1);
                    item
                })
                .collect::<Vec<_>>();
            json!(items)
        }
        Mods::List { inactive, .. } => {
            let rows = s
                .mods
                .iter()
                .filter(|m| !inactive || !active.contains(&m.id))
                .map(|m| row(m, active.contains(&m.id)))
                .collect::<Vec<_>>();
            json!(rows)
        }
        Mods::Search { query } => {
            let t = Instant::now();
            let matches: HashSet<_> = s.search(&query)?.into_iter().collect();
            let ms = t.elapsed().as_secs_f64() * 1000.;
            let results = s
                .mods
                .iter()
                .filter(|m| matches.contains(&m.id))
                .map(|m| row(m, active.contains(&m.id)))
                .collect::<Vec<_>>();
            json!({"search_ms":ms,"matches":results})
        }
        Mods::Info { id: key } => json!(locate(s, &id(&key)?)?),
        Mods::Tree { id: key } => json!(s.dependency_tree(&id(&key)?)),
        Mods::Enable { ids, apply } => {
            for key in ids {
                let k = id(&key)?;
                locate(s, &k)?;
                if !s.active.contains(&k) {
                    s.active.push(k)
                }
            }
            return preview(s, &before, &apply, false, strict);
        }
        Mods::Disable { ids, apply } => {
            for key in ids {
                let k = id(&key)?;
                s.active.retain(|v| *v != k)
            }
            return preview(s, &before, &apply, false, strict);
        }
        Mods::Move {
            id: key,
            before: prior,
            after,
            index,
            apply,
        } => {
            let key = id(&key)?;
            let target = if let Some(j) = index {
                j.checked_sub(1).context(Usage)?
            } else {
                let other = id(prior.as_ref().or(after.as_ref()).context(Usage)?)?;
                s.active
                    .iter()
                    .filter(|x| **x != key)
                    .position(|x| *x == other)
                    .context("missing target")?
                    + usize::from(after.is_some())
            };
            s.reorder(&key, target).context(Usage)?;
            return preview(s, &before, &apply, false, strict);
        }
    };
    let r = s.report();
    let mut warnings = s.warnings.clone();
    warnings.extend(r.warnings);
    Ok(Output {
        data,
        warnings,
        blocked: r.blocked,
        code: 0,
    })
}

pub fn execute(i: InstanceConfig, cmd: Action, strict: bool) -> Result<Output> {
    let t = Instant::now();
    let mut s = Session::open(i)?;
    let ms = t.elapsed().as_secs_f64() * 1000.;
    let before = s.active.clone();
    let out = match cmd {
        Action::Mods(cmd) => return mods(&mut s, cmd, strict),
        Action::Sort { apply, explain } => {
            s.active = s.report().ordered;
            return preview(&mut s, &before, &apply, explain, strict);
        }
        Action::Scan {
            sort,
            write,
            search,
            profile,
        } => {
            if sort {
                s.active = s.report().ordered
            }
            let matches = search.map(|q| s.search(&q)).transpose()?;
            if let Some(name) = &profile {
                ensure!(!name.trim().is_empty(), "empty profile name");
            }
            let mut out = preview(
                &mut s,
                &before,
                &WriteOptions {
                    write: false,
                    dry_run: true,
                },
                false,
                strict,
            )?;
            if !out.blocked && (!strict || out.warnings.is_empty()) {
                if write {
                    s.save_with_profile(strict, profile.as_deref())
                        .context(Conflict)?;
                    out.data["written"] = json!(true);
                } else if let Some(name) = profile {
                    s.save_profile(&name)?;
                }
            }
            out.data["scan_ms"] = json!(ms);
            out.data["cache_hits"] = json!(s.hits);
            out.data["mods"] = json!(s.mods.len());
            if let Some(ids) = matches {
                out.data["matches"] = json!(ids)
            }
            return Ok(out);
        }
        Action::Profile(cmd) => match cmd {
            ProfileCmd::List => json!(s.profiles()?),
            ProfileCmd::Save { name } => {
                s.save_profile(&name)?;
                json!({"saved":name})
            }
            ProfileCmd::Delete { name } => {
                s.delete_profile(&name)?;
                json!({"deleted":name})
            }
            ProfileCmd::Import { name, path } => {
                s.import_profile(&name, &path)?;
                json!({"imported":name})
            }
            ProfileCmd::Export { name, path } => {
                s.export_profile(&name, &path)?;
                json!({"exported":path})
            }
            ProfileCmd::Apply { name, apply } => {
                s.active = s.profile(&name)?.active;
                return preview(&mut s, &before, &apply, false, strict);
            }
            ProfileCmd::Diff { a, b } => {
                let first = s.profile(&a)?;
                json!(if let Some(name) = b {
                    Session::diff_ids(&first.active, &s.profile(&name)?)
                } else {
                    s.diff(&first)
                })
            }
        },
        Action::Save(Save::Apply { file, apply }) => {
            s.active = svc::extract(&file)?.active;
            return preview(&mut s, &before, &apply, false, strict);
        }
        Action::Save(Save::Compare { file }) => {
            let p: Profile = svc::extract(&file)?;
            let changes = s.diff(&p);
            s.active = p.active;
            let r = s.report();
            return Ok(Output {
                data: json!({"diff":changes,"version":p.version}),
                warnings: r.warnings,
                blocked: r.blocked,
                code: 0,
            });
        }
        _ => unreachable!(),
    };
    Ok(Output::new(out))
}
