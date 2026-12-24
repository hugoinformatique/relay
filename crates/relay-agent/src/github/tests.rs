use std::os::unix::fs::PermissionsExt;

use relay_protocol::pulls::{CheckState, MergeReadiness, PullDecision, PullState};
use serde_json::json;

use super::*;

const HEAD: &str = "a312ffa8fba1016afb2e36322c7ffce06671492d";
const OLD: &str = "0000000000000000000000000000000000000001";

fn slug(url: &str) -> Option<String> {
    Slug::parse(url).map(|slug| slug.to_string())
}

#[test]
fn a_repository_is_recognised_from_every_form_of_address() {
    for url in [
        "https://github.com/exemple/atelier-velo.git",
        "https://github.com/exemple/atelier-velo/",
        "git@github.com:exemple/atelier-velo.git",
        "github.com:exemple/atelier-velo",
        "ssh://git@GitHub.com/exemple/atelier-velo.git",
        "ssh://git@ssh.github.com:443/exemple/atelier-velo.git",
    ] {
        assert_eq!(slug(url).as_deref(), Some("exemple/atelier-velo"), "{url}");
    }
    for url in [
        "https://gitlab.com/exemple/atelier-velo.git",
        "https://github.com.exemple.test/a/b",
        "https://github.com/exemple",
        "https://github.com/a/b/c",
        "https://github.com/a/..",
        "https://github.com/a/b\") { x }",
        "https://github.com/-a/b",
        "/srv/depots/atelier.git",
        "",
    ] {
        assert_eq!(slug(url), None, "{url}");
    }
}

fn node(number: u32) -> Value {
    json!({
        "id": format!("PR_{number}"), "number": number, "title": "Choisir le vélo",
        "url": format!("https://github.com/exemple/atelier/pull/{number}"), "state": "OPEN",
        "isDraft": false, "createdAt": "2026-12-24T03:42:14Z", "updatedAt": "2026-12-24T04:02:40Z",
        "viewerDidAuthor": false, "author": { "login": "camille" },
        "headRefName": "reservation", "baseRefName": "main", "headRefOid": HEAD,
        "additions": 97, "deletions": 80, "changedFiles": 2, "totalCommentsCount": 5,
        "reviewDecision": "REVIEW_REQUIRED", "mergeable": "MERGEABLE", "viewerLatestReview": null,
        "commits": { "totalCount": 3, "nodes": [{ "commit": { "statusCheckRollup": { "state": "FAILURE" } } }] }
    })
}

fn repository(name: &str) -> PullRepository {
    let (name, projects) = (name.to_owned(), vec!["p".to_owned()]);
    PullRepository { name, projects, readable: false, pulls: Vec::new(), open: None }
}

#[test]
fn one_request_covers_several_repositories() {
    let slugs = ["exemple/a", "exemple/b"].map(|name| Slug::parse(&format!("github.com:{name}")));
    let slugs: Vec<&Slug> = slugs.iter().flatten().collect();
    let query = read::list_query(LIST, &slugs);
    assert!(query.contains("review-requested:@me repo:exemple/a repo:exemple/b"));
    assert!(query.contains(r#"r1: repository(owner: "exemple", name: "b")"#));
    assert_eq!(query.matches('{').count(), query.matches('}').count());
}

#[test]
fn a_list_says_what_waits_for_me_and_what_is_unknown() {
    let mut unknown = node(12);
    unknown["mergeable"] = json!("UNKNOWN");
    unknown["reviewDecision"] = Value::Null;
    unknown["commits"]["nodes"][0]["commit"]["statusCheckRollup"] = Value::Null;
    unknown["author"] = Value::Null;
    unknown["viewerLatestReview"] = json!({ "state": "APPROVED", "commit": { "oid": HEAD } });
    let data = json!({
        "viewer": { "login": "lou" },
        "asked": { "nodes": [{ "id": "PR_7" }, {}] },
        "r0": { "pullRequests": { "totalCount": 34, "nodes": [node(7), unknown, { "id": "incomplet" }] } },
        "r1": null
    });
    let mut found = [repository("exemple/a"), repository("exemple/prive")];
    assert_eq!(read::list(&data, &mut found).as_deref(), Some("lou"));
    let [open, hidden] = &found;
    assert!(open.readable && !hidden.readable);
    assert_eq!((open.open, open.pulls.len(), hidden.open), (Some(34), 2, None));
    let first = &open.pulls[0];
    assert!(first.asked && !first.mine && !first.reviewed);
    assert_eq!(first.checks, Some(CheckState::Failed));
    assert_eq!(first.decision, Some(PullDecision::Required));
    assert_eq!((first.conflict, first.created_at_ms), (Some(false), Some(1_798_083_734_000)));
    let second = &open.pulls[1];
    assert!(!second.asked && second.reviewed);
    assert_eq!(
        (second.checks, second.decision, second.conflict, &second.author),
        (None, None, None, &None)
    );
}

fn answer() -> Value {
    let mut pull = node(7);
    let who = |login: &str| json!({ "login": login });
    let review = |login: &str, state: &str, body: &str, commit: &str| {
        json!({ "author": who(login), "state": state, "body": body,
            "submittedAt": "2026-12-24T05:00:00Z", "commit": { "oid": commit } })
    };
    pull["body"] = json!("Permet de choisir le vélo.");
    pull["mergeStateStatus"] = json!("BLOCKED");
    pull["isInMergeQueue"] = json!(false);
    pull["autoMergeRequest"] = Value::Null;
    pull["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"] = json!({
        "totalCount": 120,
        "nodes": [
            { "name": "tests", "status": "COMPLETED", "conclusion": "TIMED_OUT", "isRequired": true,
              "detailsUrl": "javascript:alert(1)" },
            { "name": "lint", "status": "COMPLETED", "conclusion": "SUCCESS", "isRequired": false,
              "detailsUrl": "https://github.com/exemple/atelier/actions/runs/1" },
            { "name": "aperçu", "status": "IN_PROGRESS", "conclusion": null, "isRequired": false },
            { "name": "doc", "status": "COMPLETED", "conclusion": "SKIPPED", "isRequired": false },
            { "context": "deploiement", "state": "PENDING", "isRequired": false }
        ]
    });
    pull["reviewRequests"] = json!({ "nodes": [
        { "requestedReviewer": who("lou") }, { "requestedReviewer": { "name": "Atelier" } },
        { "requestedReviewer": null }
    ] });
    pull["latestOpinionatedReviews"] = json!({ "nodes": [
        review("sacha", "APPROVED", "", OLD), review("noa", "CHANGES_REQUESTED", "À revoir", HEAD),
        review("alix", "DISMISSED", "", HEAD)
    ] });
    pull["reviews"] = json!({ "totalCount": 41, "nodes": [
        review("sacha", "APPROVED", "", OLD), review("noa", "CHANGES_REQUESTED", "À revoir", HEAD)
    ] });
    pull["comments"] = json!({ "totalCount": 1, "nodes": [
        { "author": null, "body": "Merci", "createdAt": "2026-12-24T05:00:00Z" }
    ] });
    pull["reviewThreads"] = json!({ "totalCount": 1, "nodes": [
        { "isResolved": false, "isOutdated": false, "path": "src/Velo.astro", "line": 4,
          "comments": { "nodes": [{ "author": who("noa"), "body": "Et le tandem ?", "createdAt": "x" }] } }
    ] });
    json!({
        "viewer": who("lou"), "asked": { "nodes": [{ "id": "PR_7" }] },
        "repository": {
            "viewerPermission": "WRITE", "mergeCommitAllowed": true, "squashMergeAllowed": true,
            "rebaseMergeAllowed": false, "viewerDefaultMergeMethod": "SQUASH", "pullRequest": pull
        }
    })
}

fn changes() -> Value {
    json!([
        { "filename": "src/Velo.astro", "status": "modified", "additions": 2, "deletions": 1,
          "patch": "@@ -1 +1,2 @@\n-a\n+b\n+c" },
        { "filename": "photo.webp", "status": "added", "additions": 0, "deletions": 0 }
    ])
}

#[test]
fn a_detail_tells_what_blocks_and_who_is_expected() {
    let slug = Slug::parse("github.com:exemple/atelier").unwrap();
    let detail = read::detail(&answer(), &changes(), &slug).unwrap();
    assert_eq!((detail.repository.as_str(), detail.commits), ("exemple/atelier", Some(3)));
    let states: Vec<CheckState> = detail.checks_list.iter().map(|check| check.state).collect();
    use CheckState::{Failed, Passed, Running, Skipped};
    assert_eq!(states, [Failed, Passed, Running, Skipped, Running]);
    // Une adresse qui n'est pas une page web ne va jamais jusqu'à l'app.
    assert_eq!(detail.checks_list[0].url, None);
    assert!(detail.checks_list[0].required && detail.checks_list[1].url.is_some());
    assert_eq!(detail.checks_total, 120);
    assert_eq!(detail.waiting_for, ["lou", "Atelier"]);
    let opinions: Vec<_> =
        detail.opinions.iter().map(|one| (one.author.as_deref(), one.outdated)).collect();
    assert_eq!(opinions, [(Some("noa"), false), (Some("sacha"), true)]);
    assert_eq!(detail.reviews.len(), 1);
    assert_eq!((detail.comments_list.len(), detail.threads[0].line), (1, Some(4)));
    assert_eq!(detail.threads[0].comments[0].at_ms, None);
    assert!(detail.discussion_truncated && !detail.files_truncated);
    assert_eq!((detail.files.len(), detail.files[1].patch.as_str()), (2, ""));
    assert_eq!(detail.merge, MergeReadiness::Blocked);
    assert_eq!(detail.methods, [MergeMethod::Squash, MergeMethod::Merge]);
    assert!(detail.can_merge && !detail.merge_pending);
}

#[test]
fn a_huge_change_is_cut_and_says_so() {
    let slug = Slug::parse("github.com:exemple/atelier").unwrap();
    let file =
        json!({ "filename": "a", "additions": 1, "deletions": 0, "patch": "+é".repeat(50_000) });
    let many = Value::Array(vec![file; 130]);
    let mut answer = answer();
    answer["repository"]["pullRequest"]["changedFiles"] = json!(130);
    let detail = read::detail(&answer, &many, &slug).unwrap();
    assert!(detail.files_truncated && detail.files.iter().all(|file| file.truncated));
    assert_eq!(detail.files.len(), 100);
    let total: usize = detail.files.iter().map(|file| file.patch.len()).sum();
    assert!(total <= 1024 * 1024, "{total}");
}

fn refused(stdout: &str, stderr: &str) -> (&'static str, String) {
    let output = Output {
        success: false,
        code: Some(1),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.to_owned(),
    };
    let error = refusal(&output);
    (error.code, error.message)
}

#[test]
fn a_refusal_keeps_the_words_of_github() {
    assert_eq!(
        refused(
            r#"{"message":"Unprocessable Entity","errors":["Can not approve your own pull request"]}"#,
            "gh: Unprocessable Entity (HTTP 422)"
        ),
        ("github_refused", "Can not approve your own pull request".to_owned())
    );
    let merge = "X Pull request exemple/atelier#7 is not mergeable: the base branch policy prohibits the merge.\n";
    let (code, message) = refused("", merge);
    assert_eq!(code, "github_refused");
    assert!(message.starts_with("Pull request exemple/atelier#7 is not mergeable"));
    assert_eq!(refused("", "error connecting to api.github.com").0, "github_unreachable");
    assert_eq!(refused("", "gh: Bad credentials (HTTP 401)").0, "github_signed_out");
    assert_eq!(refused("", "gh: API rate limit exceeded (HTTP 403)").0, "github_rate_limited");
    assert_eq!(
        refused("", "GraphQL: Head branch was modified. Review and try the merge again.").0,
        "pull_changed"
    );
}

/// Un home avec un projet, son dépôt distant et un faux `gh` qui note ce qu'on lui demande.
struct Desk {
    home: tempfile::TempDir,
    store: Store,
}

impl Desk {
    fn new(script: &str) -> Self {
        let home = tempfile::tempdir().unwrap();
        let project = home.path().join("atelier");
        for args in [
            vec!["init", "-q", project.to_str().unwrap()],
            vec!["-C", project.to_str().unwrap(), "remote", "add", "origin"]
                .into_iter()
                .chain(["https://jeton@github.com/exemple/atelier.git"])
                .collect(),
        ] {
            assert!(std::process::Command::new("git").args(args).status().unwrap().success());
        }
        let desk = Self { home, store: Store::default() };
        let gh = desk.path().join(".local/bin/gh");
        std::fs::create_dir_all(gh.parent().unwrap()).unwrap();
        let log = desk.path().join("appels");
        let text = format!(
            "#!/bin/sh\nfor arg in \"$@\"; do printf '%s\\n' \"$arg\"; done >> '{}'\ncd '{}'\n{script}\n",
            log.display(),
            desk.path().display()
        );
        std::fs::write(&gh, text).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(desk.path().join("detail"), json!({ "data": answer() }).to_string())
            .unwrap();
        std::fs::write(desk.path().join("fichiers"), changes().to_string()).unwrap();
        let list = json!({ "errors": [{ "message": "partiel" }], "data": {
            "viewer": { "login": "lou" }, "asked": { "nodes": [] },
            "r0": { "pullRequests": { "totalCount": 1, "nodes": [node(7)] } }
        } });
        std::fs::write(desk.path().join("liste"), list.to_string()).unwrap();
        desk
    }

    fn path(&self) -> &Path {
        self.home.path()
    }

    fn project(&self) -> PathBuf {
        self.path().join("atelier")
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(self.path().join("appels")).unwrap_or_default()
    }

    async fn list(&self, fresh: bool) -> ApiResult<Pulls> {
        let projects = vec![("p".to_owned(), self.project()), ("copie".to_owned(), self.project())];
        self.store.list(self.path(), projects, fresh).await
    }
}

/// Répond comme `gh` à la liste, au détail et aux fichiers.
const ANSWERS: &str = r#"case "$*" in
  *files?per_page=*) cat fichiers ;;
  *r0:*) cat liste; exit 1 ;;
  *graphql*) cat detail ;;
esac"#;

#[tokio::test]
async fn a_list_is_read_once_a_minute_and_once_per_repository() {
    let desk = Desk::new(ANSWERS);
    let pulls = desk.list(false).await.unwrap();
    assert_eq!((pulls.access, pulls.me.as_deref()), (PullAccess::Ready, Some("lou")));
    assert_eq!(pulls.repositories.len(), 1);
    assert_eq!(pulls.repositories[0].projects, ["p", "copie"]);
    // Un refus partiel n'efface pas ce qui a été lu.
    assert_eq!(pulls.repositories[0].pulls[0].number, 7);
    desk.list(false).await.unwrap();
    let count = || desk.calls().matches("graphql").count();
    assert_eq!(count(), 1);
    desk.list(true).await.unwrap();
    assert_eq!(count(), 2);
    assert!(!desk.calls().contains("jeton"));
}

#[tokio::test]
async fn being_signed_out_is_a_state_not_a_failure() {
    let desk = Desk::new("exit 4");
    let pulls = desk.list(false).await.unwrap();
    assert_eq!((pulls.access, pulls.repositories.len()), (PullAccess::SignedOut, 1));
    let error = detail(desk.path(), &desk.project(), 7).await.unwrap_err();
    assert_eq!(error.code, "github_signed_out");
    let elsewhere = desk.store.list(desk.path(), Vec::new(), false).await.unwrap();
    assert_eq!(elsewhere.access, PullAccess::NoRepository);
}

#[tokio::test]
async fn an_opinion_is_given_on_the_commit_that_was_read() {
    let desk = Desk::new(ANSWERS);
    let send = async |verdict, body: &str, head: &str| {
        let review = ReviewPull { verdict, body: body.to_owned(), head: head.to_owned() };
        desk.store
            .review(desk.path(), &desk.project(), 7, &review)
            .await
            .map_err(|error| error.code)
    };
    assert_eq!(send(PullVerdict::RequestChanges, " ", HEAD).await, Err("review_empty"));
    assert_eq!(send(PullVerdict::Approve, "", "main").await, Err("invalid_request"));
    assert_eq!(desk.calls(), "");
    send(PullVerdict::Comment, "@fichier\n--method=DELETE", HEAD).await.unwrap();
    assert_eq!(
        desk.calls(),
        format!(
            "api\n--hostname=github.com\n--method=POST\nrepos/exemple/atelier/pulls/7/reviews\n\
             --raw-field=event=COMMENT\n--raw-field=body=@fichier\n--method=DELETE\n\
             --raw-field=commit_id={HEAD}\n"
        )
    );
}

#[tokio::test]
async fn a_merge_follows_the_rules_and_is_checked_afterwards() {
    let desk = Desk::new(ANSWERS);
    let merge = MergePull { method: MergeMethod::Squash, head: HEAD.to_owned() };
    let merged = desk.store.merge(desk.path(), &desk.project(), 7, &merge).await.unwrap();
    // `gh` n'a rien dit de faux, mais GitHub la montre encore ouverte : rien n'est annoncé fusionné.
    assert_eq!((merged.state, merged.pending), (PullState::Open, false));
    let calls = desk.calls();
    let expected = format!(
        "pr\nmerge\n7\n--repo=github.com/exemple/atelier\n--squash\n--match-head-commit={HEAD}\n"
    );
    assert!(calls.starts_with(&expected), "{calls}");
    assert!(!calls.contains("--admin") && !calls.contains("--delete-branch"));
}
