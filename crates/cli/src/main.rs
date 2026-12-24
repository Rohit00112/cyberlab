//! `cyberlab`: the tasks that an operator runs by hand or at deployment.
use cyberlab_common::{Settings, check};
use cyberlab_domain::challenges::ChallengeCreate;
use cyberlab_domain::{Validate, Violations};
use cyberlab_store::{migrate, seed};
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Usage: cyberlab COMMAND

  migrate                    Bring the database to the latest version
  seed [--dir DIR]           Load skills, badges and the challenges in DIR
                             (default: CYBERLAB_CHALLENGES_DIR, or ./challenges)
  verify-config              Check that no required or placeholder secret is left
  openapi                    Print the description of the API as JSON
  proxmox check              Report whether Proxmox is ready for labs; changes nothing
  proxmox smoke [--vnet V]   Create one machine on Proxmox, test it and remove it";

type Outcome = Result<(), String>;

fn text(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}

async fn migrate() -> Outcome {
    let db = cyberlab_store::connect(&Settings::from_env()?).map_err(text)?;
    let applied = migrate::run(&db).await.map_err(text)?;
    if applied.is_empty() {
        println!("migrate: the database is up to date (version {})", migrate::LATEST);
    }
    applied.iter().for_each(|name| println!("migrate: applied {name}"));
    Ok(())
}

fn yaml<T: DeserializeOwned>(name: &str, content: &str) -> Result<Vec<T>, String> {
    serde_yaml_ng::from_str(content).map_err(|error| format!("{name}: {error}"))
}

fn challenges(directory: &Path) -> Result<Vec<ChallengeCreate>, String> {
    let entries = std::fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    let mut files: Vec<PathBuf> = entries.filter_map(|entry| Some(entry.ok()?.path())).collect();
    files.retain(|path| path.extension().is_some_and(|extension| extension == "yaml" || extension == "yml"));
    files.sort();
    let mut all = Vec::new();
    for file in files {
        let name = file.display().to_string();
        let content = std::fs::read_to_string(&file).map_err(|error| format!("{name}: {error}"))?;
        for challenge in yaml::<ChallengeCreate>(&name, &content)? {
            let mut problems = Violations::default();
            challenge.validate(&mut problems);
            if let Some(problem) = problems.0.first() {
                return Err(format!("{name}: {:?}: {} {}", challenge.title, problem.loc.join("."), problem.msg));
            }
            all.push(challenge);
        }
    }
    Ok(all)
}

async fn seed(directory: PathBuf) -> Outcome {
    let skills = yaml("skills.yaml", include_str!("../catalogue/skills.yaml"))?;
    let badges = yaml("badges.yaml", include_str!("../catalogue/badges.yaml"))?;
    let challenges = challenges(&directory)?;
    let db = cyberlab_store::connect(&Settings::from_env()?).map_err(text)?;
    let done = seed::run(&db, &skills, &badges, &challenges).await.map_err(text)?;
    println!(
        "seed: {} new skills, {} new badges, {} new challenges, {} updated challenges",
        done.skills, done.badges, done.new_challenges, done.updated_challenges
    );
    Ok(())
}

fn verify_config() -> Outcome {
    let problems = check::verify(|name| std::env::var(name).ok());
    if problems.is_empty() {
        println!("verify-config: OK");
        Ok(())
    } else {
        Err(format!("verify-config:\n  {}", problems.join("\n  ")))
    }
}

async fn run(arguments: &[&str]) -> Outcome {
    match arguments {
        ["migrate"] => migrate().await,
        ["seed"] => {
            let directory = std::env::var_os("CYBERLAB_CHALLENGES_DIR").filter(|value| !value.is_empty());
            seed(directory.map_or_else(|| "challenges".into(), PathBuf::from)).await
        }
        ["seed", "--dir", directory] => seed(directory.into()).await,
        ["verify-config"] => verify_config(),
        ["openapi"] => {
            println!("{}", serde_json::to_string_pretty(&cyberlab_api::openapi()).map_err(text)?);
            Ok(())
        }
        ["proxmox", "check"] => cyberlab_labs::proxmox::readiness::check(&Settings::from_env()?).await,
        ["proxmox", "smoke"] => cyberlab_labs::proxmox::readiness::smoke(&Settings::from_env()?, None).await,
        ["proxmox", "smoke", "--vnet", vnet] => {
            cyberlab_labs::proxmox::readiness::smoke(&Settings::from_env()?, Some(vnet)).await
        }
        ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&arguments).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_is_valid() {
        let skills: Vec<seed::Skill> = yaml("skills", include_str!("../catalogue/skills.yaml")).unwrap();
        let badges: Vec<seed::Badge> = yaml("badges", include_str!("../catalogue/badges.yaml")).unwrap();
        let known = |slug: &String| skills.iter().any(|skill| skill.slug == *slug);
        assert!(badges.iter().filter_map(|badge| badge.skill_slug.as_ref()).all(known));
        let challenges = challenges(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../challenges")).unwrap();
        assert!(challenges.len() >= 21 && challenges.iter().all(|challenge| challenge.flag.is_some()));
    }
}
