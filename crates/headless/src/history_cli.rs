//! Deliberately separate from the legacy CLI: unsupported inputs are rejected.
use sim_core::sim::simulation::Simulation;
use std::{collections::BTreeMap, path::Path};
use world_history::{conclude, status, Reader, Result, Session, SocialFilter};
fn error(message: &str) -> Box<dyn std::error::Error + Send + Sync> {
    std::io::Error::other(message).into()
}
const HELP:&str = "headless history <command> <directory> [options]\ncreate: --seed N | --load checkpoint.json; --ticks T --checkpoint-every N --save export.json\nresume: --ticks T --checkpoint-every N --save export.json\nstatus: no options\nconclude: --reason TEXT\nindividuals: --after-id ID --limit N\nperson: --id ID\nevents: --individual ID --after-seq N --after-ordinal N --limit N\nchildren: --id ID --after-id ID --limit N\nsocial: --individual ID (optional) --after-seq N --after-ordinal N --limit N\nshared: --first ID --second ID + event cursor\nmemberships: --individual ID + event cursor\ncommunity: --id ID + event cursor\nbetween: --first COMMUNITY --second COMMUNITY + event cursor\nconflicts: --community ID (optional) + event cursor\ncommunities: --after-id ID --limit N\nOnly autonomous ticks are supported; external commands, sweeps and adaptive pressure are excluded.";
fn options(args: &[String], allowed: &[&str]) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    if !args.len().is_multiple_of(2) {
        return Err(error("options require values"));
    }
    for pair in args.as_chunks::<2>().0 {
        if !allowed.contains(&pair[0].as_str())
            || pair[1].starts_with("--")
            || out.insert(pair[0].clone(), pair[1].clone()).is_some()
        {
            return Err(error(&format!("unsupported or duplicate option {}", pair[0])));
        }
    }
    Ok(out)
}
fn number<T: std::str::FromStr>(o: &BTreeMap<String, String>, key: &str, default: T) -> Result<T> {
    o.get(key)
        .map(|s| s.parse().map_err(|_| error(&format!("invalid {key}"))))
        .unwrap_or(Ok(default))
}
fn required<'a>(o: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str> {
    o.get(key)
        .map(String::as_str)
        .ok_or_else(|| error(&format!("missing {key}")))
}
pub(super) fn dispatch() -> Result<bool> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("history") {
        return Ok(false);
    }
    if args.len() == 1 || args.get(1).map(String::as_str) == Some("--help") {
        println!("{HELP}");
        return Ok(true);
    }
    if args.len() < 3 {
        return Err(error(HELP));
    }
    let command = args[1].as_str();
    let dir = Path::new(&args[2]);
    let allowed: &[&str] = match command {
        "create" => &["--seed", "--load", "--ticks", "--checkpoint-every", "--save"],
        "resume" => &["--ticks", "--checkpoint-every", "--save"],
        "status" => &[],
        "conclude" => &["--reason"],
        "individuals" => &["--after-id", "--limit"],
        "person" => &["--id"],
        "events" => &["--individual", "--after-seq", "--after-ordinal", "--limit"],
        "children" => &["--id", "--after-id", "--limit"],
        "social" | "memberships" => &["--individual", "--after-seq", "--after-ordinal", "--limit"],
        "shared" | "between" => &["--first", "--second", "--after-seq", "--after-ordinal", "--limit"],
        "community" => &["--id", "--after-seq", "--after-ordinal", "--limit"],
        "conflicts" => &["--community", "--after-seq", "--after-ordinal", "--limit"],
        "communities" => &["--after-id", "--limit"],
        _ => return Err(error(HELP)),
    };
    let o = options(&args[3..], allowed)?;
    if command == "status" {
        println!("{}", serde_json::to_string(&status(dir)?)?);
    } else if command == "conclude" {
        println!(
            "{}",
            serde_json::to_string(&conclude(dir, required(&o, "--reason")?)?)?
        );
    } else if matches!(command, "create" | "resume") {
        let target: u64 = required(&o, "--ticks")?
            .parse()
            .map_err(|_| error("invalid --ticks"))?;
        let every: u64 = number(&o, "--checkpoint-every", 6000)?;
        if every == 0 {
            return Err(error("--checkpoint-every must be positive"));
        }
        if o.contains_key("--seed") && o.contains_key("--load") {
            return Err(error("choose --seed or --load"));
        }
        let mut session = if command == "create" {
            let sim = if let Some(path) = o.get("--load") {
                Simulation::load_strict(0, path).map_err(|e| error(&e))?
            } else {
                Simulation::new(number(&o, "--seed", 42)?)
            };
            if target < sim.tick_count {
                return Err(error("--ticks precedes initial checkpoint"));
            }
            Session::create(dir, sim)?
        } else {
            Session::resume(dir)?
        };
        if target < session.simulation().tick_count {
            return Err(error(
                "--ticks precedes durable archive head; branching is not supported",
            ));
        }
        let mut since_checkpoint = 0;
        while session.simulation().tick_count < target {
            session.step()?;
            since_checkpoint += 1;
            if since_checkpoint >= every {
                session.checkpoint()?;
                since_checkpoint = 0;
            }
        }
        let c = session.checkpoint()?;
        if let Some(path) = o.get("--save") {
            // An export must never overwrite the archive, its database, or an immutable generation.
            let destination = std::path::absolute(path)?;
            let parent = destination.parent().unwrap().canonicalize()?;
            if parent.starts_with(dir.canonicalize()?) {
                return Err(error("--save must be outside the archive directory"));
            }
            session.simulation().save_result(path)?;
        }
        println!(
            "{}",
            serde_json::to_string(&serde_json::json!({"checkpoint":c,"archive":dir,"durable":true}))?
        );
    } else {
        let reader = Reader::open(dir)?;
        let limit = number(&o, "--limit", 100usize)?;
        let after = o.get("--after-id").map(String::as_str).unwrap_or("");
        let result = match command {
            "communities" => serde_json::to_value(reader.communities(after, limit)?)?,
            "social" | "memberships" | "shared" | "community" | "between" | "conflicts" => {
                let mut filter = SocialFilter::default();
                match command {
                    "social" => filter.individual = o.get("--individual").map(String::as_str),
                    "memberships" => {
                        filter.individual = Some(required(&o, "--individual")?);
                        filter.memberships = true;
                    }
                    "shared" => {
                        filter.individual = Some(required(&o, "--first")?);
                        filter.other_individual = Some(required(&o, "--second")?);
                        if filter.individual == filter.other_individual {
                            return Err(error("choose two distinct individuals"));
                        }
                    }
                    "community" => filter.community = Some(required(&o, "--id")?),
                    "between" => {
                        filter.community = Some(required(&o, "--first")?);
                        filter.other_community = Some(required(&o, "--second")?);
                        if filter.community == filter.other_community {
                            return Err(error("choose two distinct communities"));
                        }
                    }
                    "conflicts" => {
                        filter.community = o.get("--community").map(String::as_str);
                        filter.conflicts = true;
                    }
                    _ => unreachable!(),
                }
                if o.contains_key("--after-seq") != o.contains_key("--after-ordinal") {
                    return Err(error("both event cursor fields are required"));
                }
                let cursor = if o.contains_key("--after-seq") {
                    Some((number(&o, "--after-seq", 0)?, number(&o, "--after-ordinal", 0)?))
                } else {
                    None
                };
                serde_json::to_value(reader.social(filter, cursor, limit)?)?
            }
            "individuals" => serde_json::to_value(reader.individuals(after, limit)?)?,
            "person" => {
                let id = required(&o, "--id")?;
                serde_json::json!({"initial_observation":reader.individual(id)?,"parents":reader.parents(id)?})
            }
            "children" => serde_json::to_value(reader.children(required(&o, "--id")?, after, limit)?)?,
            "events" => {
                if o.contains_key("--after-seq") != o.contains_key("--after-ordinal") {
                    return Err(error("both event cursor fields are required"));
                }
                let cursor = if o.contains_key("--after-seq") {
                    Some((number(&o, "--after-seq", 0)?, number(&o, "--after-ordinal", 0)?))
                } else {
                    None
                };
                serde_json::to_value(reader.events(
                    o.get("--individual").map(String::as_str),
                    cursor,
                    limit,
                )?)?
            }
            _ => unreachable!(),
        };
        let (world_id, timeline_id) = reader.identity()?;
        println!(
            "{}",
            serde_json::to_string(
                &serde_json::json!({"world_id":world_id,"timeline_id":timeline_id,"social_history_available":reader.social_available()?,"rows":result})
            )?
        );
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archived_options_reject_external_inputs_and_duplicates() {
        for args in [
            ["--summon-wolves", "2"],
            ["--sweep-seeds", "2"],
            ["--seed", "--ticks"],
        ] {
            assert!(options(&args.map(str::to_string), &["--seed", "--ticks"]).is_err());
        }
        assert!(options(&["--seed", "0", "--seed", "42"].map(str::to_string), &["--seed"]).is_err());
        let o = options(&["--seed", "0"].map(str::to_string), &["--seed"]).unwrap();
        assert_eq!(number::<u64>(&o, "--seed", 42).unwrap(), 0);
    }
}
