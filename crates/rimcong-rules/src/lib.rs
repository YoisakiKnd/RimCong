//! Deterministic Kahn ordering. Tiers prioritize ready nodes, never discard edges.
use anyhow::{Context, Result};
use petgraph::{algo::tarjan_scc, graph::DiGraph};
use rimcong_domain::{ModRecord, PackageId, Source};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Default, Clone, Debug)]
pub struct Rules {
    edges: Vec<(PackageId, PackageId)>,
    conflicts: Vec<(PackageId, PackageId)>,
    tier: HashMap<PackageId, u8>,
    warnings: Vec<String>,
}
impl Rules {
    pub fn edges(&self) -> &[(PackageId, PackageId)] {
        &self.edges
    }
    pub fn parse(text: &str) -> Result<Self> {
        let root: Value = serde_json::from_str(text)?;
        let mut out = Self::default();
        let parse = |s: &str| PackageId::try_from(s.to_owned()).map_err(anyhow::Error::msg);
        for (key, fields) in root
            .get("rules")
            .unwrap_or(&root)
            .as_object()
            .context("expected rules object")?
        {
            let id = parse(key)?;
            for (name, tier) in [("loadTop", 2), ("loadBottom", 4)] {
                let v = &fields[name];
                if v.as_bool().or_else(|| v["value"].as_bool()) == Some(true) {
                    out.tier.insert(id.clone(), tier);
                }
            }
            for name in ["loadAfter", "loadBefore", "incompatibleWith"] {
                if let Some(map) = fields.get(name) {
                    for target in map.as_object().context("expected rule map")?.keys() {
                        let Ok(other) = parse(target) else {
                            out.warnings
                                .push(format!("已跳过无效规则 · {key} {name} {target}"));
                            continue;
                        };
                        match name {
                            "loadAfter" => out.edges.push((other, id.clone())),
                            "loadBefore" => out.edges.push((id.clone(), other)),
                            _ => out.conflicts.push((id.clone(), other)),
                        }
                    }
                }
            }
        }
        Ok(out)
    }
}
#[derive(Default, Debug, Clone)]
pub struct Report {
    pub ordered: Vec<PackageId>,
    pub warnings: Vec<String>,
    pub cycles: Vec<Vec<String>>,
    pub explanation: Vec<String>,
    pub blocked: bool,
}
#[derive(PartialOrd, Ord, PartialEq, Eq, Clone, Copy, Debug)]
enum Origin {
    About,
    Community,
    Force,
    User,
}
fn tier(m: &ModRecord) -> u8 {
    match m.id.as_str() {
        "brrainz.harmony" | "zetrith.prepatcher" => 0,
        _ if m.source == Source::Official => 1,
        "unlimitedhugs.hugslib" | "oskarpotocki.vanillafactionsexpanded.core" => 2,
        "krkr.rocketman" | "bs.performance" => 4,
        _ => 3,
    }
}

pub fn sort(
    mods: &[ModRecord],
    active: &[PackageId],
    version: &str,
    community: &Rules,
    user: &Rules,
) -> Report {
    sort_linked(mods, active, version, community, user, &[])
}
/// Collapse each enabled chain into a single scheduling unit, retaining all cross-chain constraints.
pub fn sort_linked(
    mods: &[ModRecord],
    active: &[PackageId],
    version: &str,
    community: &Rules,
    user: &Rules,
    links: &[Vec<PackageId>],
) -> Report {
    let mut report = Report::default();
    let mut catalog = HashMap::new();
    let mut duplicates = BTreeSet::new();
    report
        .warnings
        .extend(community.warnings.iter().chain(&user.warnings).cloned());
    for m in mods {
        if catalog.insert(&m.id, m).is_some() {
            duplicates.insert(&m.id);
            report.warnings.push(format!("重复 packageId · {}", m.id));
        }
    }
    let mut indexes = HashMap::new();
    let mut priority = vec![];
    let mut edges = BTreeMap::new();
    let mut conflicts = Vec::new();
    for (i, id) in active.iter().enumerate() {
        if indexes.insert(id, i).is_some() || duplicates.contains(id) {
            report.blocked = true;
            report.warnings.push(format!("启用项重复 · {id}"));
        }
        let Some(m) = catalog.get(id) else {
            report.warnings.push(format!("未安装 · {id}"));
            report.blocked = true;
            continue;
        };
        if !version.is_empty()
            && !m.supported.is_empty()
            && !m.supported.iter().any(|v| v == version)
        {
            report.warnings.push(format!("{id} 未声明支持 {version}"));
        }
        let rank = user
            .tier
            .get(id)
            .or_else(|| community.tier.get(id))
            .copied()
            .unwrap_or_else(|| tier(m));
        priority.push((
            rank,
            id.as_str() != "ludeon.rimworld",
            m.name.to_lowercase(),
            id,
            i,
        ));
    }
    if report.blocked {
        report.ordered = active.to_vec();
        return report;
    }
    let mut edge = |a: &PackageId, b: &PackageId, origin: Origin| {
        if let (Some(&a), Some(&b)) = (indexes.get(a), indexes.get(b)) {
            edges
                .entry((a, b))
                .and_modify(|x: &mut Origin| *x = (*x).max(origin))
                .or_insert(origin);
        }
    };
    for id in active {
        let m = catalog[id];
        for d in &m.requires {
            if !indexes.contains_key(d) {
                report.warnings.push(format!("{id} 缺少依赖 {d}"))
            }
            edge(d, id, Origin::About)
        }
        for (items, origin) in [(&m.before, Origin::About), (&m.force_before, Origin::Force)] {
            for other in items {
                edge(id, other, origin)
            }
        }
        for (items, origin) in [(&m.after, Origin::About), (&m.force_after, Origin::Force)] {
            for other in items {
                edge(other, id, origin)
            }
        }
        conflicts.extend(m.incompatible.iter().map(|other| (id, other)));
    }
    for (rules, origin) in [(community, Origin::Community), (user, Origin::User)] {
        for (a, b) in &rules.edges {
            edge(a, b, origin)
        }
        conflicts.extend(rules.conflicts.iter().map(|(a, b)| (a, b)));
    }
    for (a, b) in conflicts {
        if indexes.contains_key(a) && indexes.contains_key(b) {
            report.warnings.push(format!("不兼容 · {a} / {b}"));
        }
    }
    let mut graph = DiGraph::<(), Origin>::new();
    let nodes: Vec<_> = active.iter().map(|_| graph.add_node(())).collect();
    let mut degree = vec![0; active.len()];
    for (&(a, b), &origin) in &edges {
        if edges.get(&(b, a)).is_some_and(|rev| *rev > origin) {
            if catalog[&active[b]].requires.contains(&active[a]) {
                report.warnings.push(format!(
                    "规则覆盖显式依赖 · {} 需要先加载 {}",
                    active[b], active[a]
                ));
            }
            report
                .explanation
                .push(format!("忽略 {} → {} ({origin:?})", active[a], active[b]));
            continue;
        }
        report
            .explanation
            .push(format!("{} → {} ({origin:?})", active[a], active[b]));
        graph.add_edge(nodes[a], nodes[b], origin);
        degree[b] += 1;
    }
    // An ordinary mod required before Core must not strand Core behind unrelated mods.
    // Propagate Core's priority only along retained constraints, without adding edges.
    if let Some(core) = active
        .iter()
        .position(|id| id.as_str() == "ludeon.rimworld")
    {
        let mut walk = petgraph::visit::Dfs::new(petgraph::visit::Reversed(&graph), nodes[core]);
        while let Some(node) = walk.next(petgraph::visit::Reversed(&graph)) {
            priority[node.index()].0 = priority[node.index()].0.min(priority[core].0);
        }
    }
    if !links.is_empty() {
        let mut groups = Vec::new();
        let mut membership = vec![None; active.len()];
        for link in links {
            let members: Vec<_> = link
                .iter()
                .filter_map(|id| indexes.get(id).copied())
                .collect();
            if members.len() < 2 {
                continue;
            }
            for (pos, &i) in members.iter().enumerate() {
                if membership[i].replace((groups.len(), pos)).is_some() {
                    report.blocked = true;
                    report.warnings.push(format!("联锁重复 · {}", active[i]));
                }
            }
            report.explanation.push(format!(
                "联锁 · {}",
                members
                    .iter()
                    .map(|&i| active[i].as_str())
                    .collect::<Vec<_>>()
                    .join(" → ")
            ));
            groups.push(members);
        }
        for (i, slot) in membership.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some((groups.len(), 0));
                groups.push(vec![i]);
            }
        }
        let mut deps = vec![BTreeSet::new(); groups.len()];
        let mut incoming = vec![0; groups.len()];
        for (i, node) in nodes.iter().enumerate() {
            let (a, x) = membership[i].unwrap();
            for next in graph.neighbors(*node) {
                let j = next.index();
                let (b, y) = membership[j].unwrap();
                if a == b {
                    if x >= y {
                        report.blocked = true;
                        report.warnings.push(format!(
                            "联锁顺序与规则冲突 · {} → {}",
                            active[i], active[j]
                        ));
                    }
                } else if deps[a].insert(b) {
                    incoming[b] += 1;
                }
            }
        }
        let key = |g: usize| (groups[g].iter().map(|&i| &priority[i]).min().unwrap(), g);
        let mut available: BTreeSet<_> = (0..groups.len())
            .filter(|&g| incoming[g] == 0)
            .map(key)
            .collect();
        while let Some((_, g)) = available.pop_first() {
            report
                .ordered
                .extend(groups[g].iter().map(|&i| active[i].clone()));
            for &dest in &deps[g] {
                incoming[dest] -= 1;
                if incoming[dest] == 0 {
                    available.insert(key(dest));
                }
            }
        }
        if report.ordered.len() != active.len() {
            report.blocked = true;
            report.warnings.push(format!(
                "联锁或依赖形成循环，无法排入 · {}",
                groups
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| incoming[*i] > 0)
                    .map(|(_, g)| active[g[0]].as_str())
                    .take(8)
                    .collect::<Vec<_>>()
                    .join(" / ")
            ));
        }
        if report.blocked {
            report.ordered = active.to_vec();
        }
        return report;
    }
    let mut ready: BTreeSet<_> = priority.iter().filter(|p| degree[p.4] == 0).collect();
    while let Some(p) = ready.pop_first() {
        report.ordered.push(p.3.clone());
        for next in graph.neighbors(nodes[p.4]) {
            let j = next.index();
            degree[j] -= 1;
            if degree[j] == 0 {
                ready.insert(&priority[j]);
            }
        }
    }
    if report.ordered.len() != active.len() {
        report.blocked = true;
        report.ordered = active.to_vec();
        for group in tarjan_scc(&graph) {
            if group.len() == 1 && !graph.contains_edge(group[0], group[0]) {
                continue;
            }
            let set: BTreeSet<_> = group.into_iter().collect();
            let mut cycle = vec![];
            for &a in &set {
                for b in graph.neighbors(a).filter(|b| set.contains(b)) {
                    cycle.push(format!(
                        "{} → {} ({:?})",
                        active[a.index()],
                        active[b.index()],
                        edges[&(a.index(), b.index())]
                    ));
                }
            }
            report
                .warnings
                .push(format!("循环依赖 · {}", cycle.join(" / ")));
            report.cycles.push(cycle);
        }
    }
    report
}
