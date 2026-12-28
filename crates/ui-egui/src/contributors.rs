//! Contributor profiles from this application's bundled suite snapshot.
use craft::ui::patterns::form_dialogs::{Contributor, Credits, ModelCredit};
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Snapshot {
    contributors: Vec<Account>,
    #[serde(default)]
    models: Vec<Model>,
    commits: u64,
}

#[derive(Deserialize)]
struct Model {
    company: String,
    model: String,
    version: String,
    commits: u64,
    lines_added: u64,
    lines_deleted: u64,
}

#[derive(Deserialize)]
struct Account {
    login: String,
    prs: u64,
    commits: u64,
    lines_added: u64,
    lines_deleted: u64,
    binary_added: u64,
    binary_deleted: u64,
    first_commit: String,
    last_commit: String,
}

static CREDITS: LazyLock<Credits> = LazyLock::new(|| {
    let Ok(snapshot) = serde_json::from_str::<Snapshot>(include_str!("../../../contributors/contributors.json")) else {
        return Credits::default();
    };
    let people: Vec<_> = snapshot
        .contributors
        .into_iter()
        .map(|account| {
            let profile = format!("https://github.com/{}", account.login);
            Contributor::new(account.login)
                .profile(profile)
                .counts(account.prs, account.commits)
                .lines(account.lines_added, account.lines_deleted)
                .binary(account.binary_added, account.binary_deleted)
                .active(account.first_commit, account.last_commit)
        })
        .collect();
    let models: Vec<_> = snapshot
        .models
        .into_iter()
        .map(|m| ModelCredit::new(m.company, m.model, m.version).work(m.commits, m.lines_added, m.lines_deleted))
        .collect();
    Credits::new(people, models, snapshot.commits)
});

pub(crate) fn credits() -> Credits {
    CREDITS.clone()
}
