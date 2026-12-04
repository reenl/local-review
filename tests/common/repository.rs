use git2::BranchType;
use git2::Commit;
use git2::Oid;
use git2::Repository;
use git2::RepositoryInitOptions;
use git2::Signature;
use git2::Time;
use std::error::Error;
use std::path::Path;

pub const MAIN: &str = "main";
pub const FEATURE: &str = "feature";
pub const PLAN_PATH: &str = "notes/plan.md";
pub const PLAN_BASE_TEXT: &str =
    "l01\nl02\nl03\nl04\nl05\nl06\nl07\nl08\nl09\nl10\nl11\nl12\nl13\nl14\nl15\nl16\nl17\nl18\n";
pub const PLAN_HEAD_TEXT: &str = "l01\nl02\nl03\nl04\nl05\nl06\nl07\nl08\nl09\nl10\nl11\nl12\nl13\nl14\nl15\nl16\nl17 changed\nl18\n";

const REVIEWER_NAME: &str = "Reviewer";
const REVIEWER_EMAIL: &str = "review@example.com";
const ALL_FILES: [&str; 1] = ["*"];

fn reviewer() -> Result<Signature<'static>, Box<dyn Error>> {
    let when = Time::new(1_700_000_000, 0);
    Ok(Signature::new(REVIEWER_NAME, REVIEWER_EMAIL, &when)?)
}

fn branch_ref(name: &str) -> String {
    format!("refs/heads/{name}")
}

fn open(dir: &Path) -> Result<Repository, Box<dyn Error>> {
    let mut options = RepositoryInitOptions::new();
    options.initial_head(MAIN);
    Ok(Repository::init_opts(dir, &options)?)
}

pub fn write_file(dir: &Path, path: &str, text: &str) -> Result<(), Box<dyn Error>> {
    let file = dir.join(path);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(file, text)?;
    Ok(())
}

pub fn commit(repository: &Repository, branch: &str, message: &str) -> Result<Oid, Box<dyn Error>> {
    let signature = reviewer()?;
    let mut index = repository.index()?;
    index.remove_all(ALL_FILES, None)?;
    index.add_all(ALL_FILES, git2::IndexAddOption::DEFAULT, None)?;
    index.write()?;
    let tree = repository.find_tree(index.write_tree()?)?;
    let existing = repository.find_branch(branch, BranchType::Local);
    let parents: Vec<Commit<'_>> = match &existing {
        Ok(existing) => vec![existing.get().peel_to_commit()?],
        Err(error) if error.code() == git2::ErrorCode::NotFound => vec![],
        Err(error) => return Err(format!("{error}").into()),
    };
    let parent_references: Vec<&Commit<'_>> = parents.iter().collect();
    Ok(repository.commit(
        Some(branch_ref(branch).as_str()),
        &signature,
        &signature,
        message,
        &tree,
        parent_references.as_slice(),
    )?)
}

pub fn tip(repository: &Repository, name: &str) -> Result<Oid, Box<dyn Error>> {
    let found = repository.find_branch(name, BranchType::Local)?;
    let target = found.get().target();
    target.ok_or_else(|| format!("{name} carries no commit").into())
}

pub fn branch_at(repository: &Repository, name: &str, from: Oid) -> Result<Oid, Box<dyn Error>> {
    let commit = repository.find_commit(from)?;
    repository.branch(name, &commit, false)?;
    Ok(from)
}

pub fn switch(repository: &Repository, name: &str) -> Result<(), Box<dyn Error>> {
    let reference = repository.find_reference(branch_ref(name).as_str())?;
    let target = reference.peel(git2::ObjectType::Commit)?;
    repository.checkout_tree(&target, None)?;
    repository.set_head(branch_ref(name).as_str())?;
    Ok(())
}

pub fn review_repository(dir: &Path) -> Result<Repository, Box<dyn Error>> {
    let repository = open(dir)?;
    write_file(dir, PLAN_PATH, PLAN_BASE_TEXT)?;
    commit(&repository, MAIN, "the plan as it stands")?;
    branch_at(&repository, FEATURE, tip(&repository, MAIN)?)?;
    switch(&repository, FEATURE)?;
    write_file(dir, PLAN_PATH, PLAN_HEAD_TEXT)?;
    commit(&repository, FEATURE, "the plan sharpened")?;
    Ok(repository)
}
