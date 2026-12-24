//! Rules that depend on the database: migrations, locks and parallel requests. Runs when
//! `TEST_DATABASE_URL` names a PostgreSQL server where databases may be created. Every test has its own.
#![allow(clippy::unwrap_used)]
use chrono::{TimeDelta, Utc};
use cyberlab_common::{Settings, settings::Secret};
use cyberlab_domain::challenges::{ChallengeCreate, FlagSubmit};
use cyberlab_domain::competitions::{Action, CompetitionChallengeAdd, CompetitionCreate};
use cyberlab_domain::content::AnnouncementCreate;
use cyberlab_domain::vpn::generate_keypair;
use cyberlab_domain::{Kind, Result, text};
use cyberlab_labs::Labs;
use cyberlab_store::users::{self, Identity};
use cyberlab_store::vpn::{self, PeerServer};
use cyberlab_store::{Actor, Db, challenges, competitions, labs, migrate, notifications, seed, submissions};
use futures_util::future::join_all;
use serde_json::{Value, json};
use std::sync::Mutex;
use uuid::Uuid;

struct Test {
    db: Db,
    settings: Settings,
    admin: Db,
    name: String,
}

fn settings(url: &str) -> Settings {
    let mut settings = Settings::from_lookup(|name| match name {
        "DATABASE_URL" => Some(url.to_owned()),
        "LAB_PROVIDER" => Some("fake".into()),
        _ => None,
    })
    .unwrap();
    settings.database_pool_size = 12;
    settings
}

impl Test {
    /// An empty database, or `None` when no server is configured.
    async fn empty() -> Option<Self> {
        let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
            eprintln!("skipped: TEST_DATABASE_URL is not set");
            return None;
        };
        let admin = cyberlab_store::connect(&settings(&url)).unwrap();
        let name = format!("cyberlab_test_{}", text::random_hex(6));
        admin.get().await.unwrap().batch_execute(&format!("CREATE DATABASE {name}")).await.unwrap();
        let mut settings = settings(&url);
        settings.database_url = Secret::new(format!("{}/{name}", url.rsplit_once('/').unwrap().0));
        Some(Self { db: cyberlab_store::connect(&settings).unwrap(), settings, admin, name })
    }

    async fn new() -> Option<Self> {
        let test = Self::empty().await?;
        migrate::run(&test.db).await.unwrap();
        Some(test)
    }

    async fn end(self) {
        self.db.close();
        let sql = format!("DROP DATABASE {} WITH (FORCE)", self.name);
        self.admin.get().await.unwrap().batch_execute(&sql).await.unwrap();
    }

    async fn sql(&self, sql: &str) {
        self.db.get().await.unwrap().batch_execute(sql).await.unwrap();
    }
    async fn count(&self, sql: &str) -> i64 {
        self.db.get().await.unwrap().query_one(sql, &[]).await.unwrap().get(0)
    }

    async fn person(&self, name: &str, role: &str) -> Actor {
        let identity =
            Identity { subject: name.into(), name: Some(name.into()), roles: vec![role.into()], email: None };
        let id = users::sync(&self.db, &identity).await.unwrap().id;
        Actor { id, roles: identity.roles, ip: None }
    }

    async fn challenge(&self, author: &Actor, title: &str, extra: Value) -> Uuid {
        let mut data = json!({"title": title, "description": "d", "category": "Linux", "difficulty": "beginner",
                              "points": 100, "flag": "RW{right}"});
        data.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let data: ChallengeCreate = serde_json::from_value(data).unwrap();
        let id = challenges::create(&self.db, author, data).await.unwrap().id;
        challenges::publish(&self.db, author, id).await.unwrap();
        id
    }
    async fn lab_challenge(&self, author: &Actor, title: &str) -> Uuid {
        self.challenge(author, title, json!({"environment_type": "docker", "lab_config": {"image": "alpine:3.20"}}))
            .await
    }
    fn labs(&self) -> Labs {
        Labs::new(self.db.clone(), &self.settings).unwrap()
    }
}

macro_rules! test {
    ($(#[$doc:meta])* $name:ident, $test:ident, $body:block) => {
        $(#[$doc])*
        #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
        async fn $name() {
            let Some($test) = Test::new().await else { return };
            $body
            $test.end().await;
        }
    };
}

#[tokio::test]
async fn migrations_run_once_and_never_on_an_unknown_schema() {
    let Some(test) = Test::empty().await else { return };
    assert_eq!(migrate::check(&test.db).await.unwrap_err().kind, Kind::Unavailable);
    let (one, two) = tokio::join!(migrate::run(&test.db), migrate::run(&test.db));
    let applied = one.unwrap().len() + two.unwrap().len();
    assert_eq!(applied, usize::try_from(migrate::LATEST).unwrap(), "parallel runs must share the work");
    migrate::check(&test.db).await.unwrap();

    test.sql("UPDATE schema_migrations SET version = version + 100").await;
    assert!(migrate::run(&test.db).await.is_err(), "an older program must not touch a newer schema");
    test.sql("DROP TABLE schema_migrations").await;
    assert!(migrate::run(&test.db).await.is_err(), "tables without a history");
    test.sql("CREATE TABLE alembic_version (version_num varchar(32)); INSERT INTO alembic_version VALUES ('old')")
        .await;
    assert!(migrate::run(&test.db).await.is_err(), "a revision that is not the last one");
    assert_eq!(test.count("SELECT count(*) FROM users").await, 0, "a refused run changes nothing");
    test.end().await;
}

/// The upgrade of an installation of the Python version: its rows stay, and its schema becomes that of a new one.
#[tokio::test]
async fn a_database_of_the_python_version_is_adopted() {
    const SHAPE: &str = "SELECT hashtextextended(string_agg(part, ';' ORDER BY part), 0) FROM (
        SELECT concat_ws(' ', table_name, column_name, data_type, is_nullable, column_default) AS part
        FROM information_schema.columns WHERE table_schema = 'public' AND table_name <> 'alembic_version'
        UNION ALL SELECT indexdef FROM pg_indexes WHERE schemaname = 'public' AND tablename <> 'alembic_version'
        UNION ALL SELECT conrelid::regclass || pg_get_constraintdef(oid) FROM pg_constraint
        WHERE connamespace = 'public'::regnamespace AND conrelid <> 0
          AND conrelid::regclass::text <> 'alembic_version') AS parts";
    let Some(old) = Test::empty().await else { return };
    let Some(new) = Test::new().await else { return };
    old.sql(include_str!("../../../migrations/0001_baseline.sql")).await;
    old.sql(
        "CREATE TABLE alembic_version (version_num varchar(32) PRIMARY KEY);
         INSERT INTO alembic_version VALUES ('b7a91c2e5f60');
         INSERT INTO users (id, keycloak_sub, email, display_name, roles)
         VALUES (gen_random_uuid(), 'sub', 'a@example.org', 'A', '[\"student\"]');
         INSERT INTO notifications (id, title, body, source, is_read)
         VALUES (gen_random_uuid(), 't', 'b', 'announcement', true)",
    )
    .await;
    let applied = migrate::run(&old.db).await.unwrap();
    assert!(!applied.contains(&"baseline"), "the existing tables are kept: {applied:?}");
    migrate::check(&old.db).await.unwrap();
    assert_eq!(old.count("SELECT count(*) FROM users WHERE keycloak_sub = 'sub'").await, 1);
    assert_eq!(old.count("SELECT count(*) FROM notification_reads").await, 1, "a read broadcast stays read");
    assert_eq!(old.count(SHAPE).await, new.count(SHAPE).await, "the same schema as a new database");
    old.end().await;
    new.end().await;
}

test!(parallel_correct_flags_are_paid_once, test, {
    let (author, student) = (test.person("author", "faculty").await, test.person("student", "student").await);
    let id = test.challenge(&author, "Race", json!({})).await;
    let badge: seed::Badge = serde_json::from_value(json!({
        "code": "first_solve", "name": "First", "description": "d", "icon": "x",
        "criteria": {"code": "first_solve", "value": 1},
    }))
    .unwrap();
    seed::run(&test.db, &[], &[badge], &[]).await.unwrap();
    let flag = FlagSubmit { flag: " RW{right} ".into(), lab_id: None };
    let results = join_all((0..10).map(|_| submissions::submit(&test.db, &student, id, &flag))).await;
    let successes: Vec<_> = results.iter().filter_map(|r| r.as_ref().ok()).collect();
    let conflicts: Vec<_> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    assert_eq!(successes.len(), 1, "exactly one parallel submission succeeds");
    assert_eq!(successes[0].points, 100);
    assert!(!successes[0].already_solved);
    assert_eq!(conflicts.len(), 9);
    assert!(conflicts.iter().all(|error| error.kind == Kind::Conflict));
    assert_eq!(submissions::stats(&test.db, student.id).await.unwrap().points, 100);
    assert_eq!(test.count("SELECT count(*) FROM user_badges").await, 1, "the badge for the first solve, once");
});

test!(parallel_launches_stay_within_the_limit, test, {
    let (author, student) = (test.person("author", "faculty").await, test.person("student", "student").await);
    let mut ids = Vec::new();
    for i in 0..5 {
        ids.push(test.lab_challenge(&author, &format!("Box {i}")).await);
    }
    let labs = test.labs();
    let limit = usize::try_from(test.settings.labs.max_instances_per_user).unwrap();
    // Every challenge twice: the second launch of the same one must return the first.
    let requests = ids.iter().chain(&ids).map(|id| labs.launch(&student, *id, false, None));
    let results: Vec<Result<_>> = join_all(requests).await;
    let refused = results.iter().filter_map(|result| result.as_ref().err());
    assert!(refused.clone().count() > 0 && refused.into_iter().all(|error| error.kind == Kind::Conflict));
    let active = labs::mine(&test.db, student.id).await.unwrap();
    assert_eq!(active.len(), limit);

    // A stopped lab makes room. Its reset needs the room again.
    let first = active[0].id;
    labs.stop(&student, first).await.unwrap();
    let missing = ids.iter().find(|id| !active.iter().any(|lab| lab.challenge_id == **id)).unwrap();
    labs.launch(&student, *missing, false, None).await.unwrap();
    assert_eq!(labs.reset(&student, first).await.unwrap_err().kind, Kind::Conflict);
});

test!(a_queued_lab_is_created_by_exactly_one_worker, test, {
    let (author, student) = (test.person("author", "faculty").await, test.person("student", "student").await);
    let box_id = test.lab_challenge(&author, "Queued").await;
    let bad =
        test.challenge(&author, "Broken", json!({"environment_type": "docker", "lab_config": {"image": "fail"}})).await;
    let labs = test.labs();
    let lab = labs.launch(&student, box_id, true, Some("key")).await.unwrap();
    let again = labs.launch(&student, box_id, true, Some("key")).await.unwrap();
    assert_eq!((lab.id, lab.status.as_str()), (again.id, "queued"));
    let worked = join_all((0..4).map(|_| labs.work())).await;
    assert_eq!(worked.into_iter().filter(|done| *done.as_ref().unwrap()).count(), 1);
    assert_eq!(labs::get(&test.db, lab.id).await.unwrap().status, "running");

    let broken = labs.launch(&student, bad, true, None).await.unwrap();
    assert!(labs.work().await.unwrap());
    let broken = labs::get(&test.db, broken.id).await.unwrap();
    assert_eq!(broken.status, "failed");
    assert!(broken.error_message.is_some());
    assert!(!labs.work().await.unwrap(), "a failed job is not repeated");

    // An ended lab takes its waiting job along.
    let waiting = labs.launch(&student, bad, true, None).await.unwrap();
    let admin = test.person("boss", "lab_admin").await;
    labs.terminate(&admin, waiting.id).await.unwrap();
    assert!(!labs.work().await.unwrap());
});

test!(the_sweep_ends_overdue_and_stuck_labs, test, {
    let (author, student) = (test.person("author", "faculty").await, test.person("student", "student").await);
    let one = test.lab_challenge(&author, "Overdue").await;
    let two = test.lab_challenge(&author, "Stuck").await;
    let labs = test.labs();
    let overdue = labs.launch(&student, one, false, None).await.unwrap().id;
    let stuck = labs.launch(&student, two, false, None).await.unwrap().id;
    assert_eq!(labs.sweep().await.unwrap(), 0);
    test.sql(&format!("UPDATE lab_instances SET expires_at = now() - interval '1 second' WHERE id = '{overdue}'"))
        .await;
    test.sql(&format!(
        "UPDATE lab_instances SET status = 'resetting', updated_at = now() - interval '1 day' WHERE id = '{stuck}'"
    ))
    .await;
    assert_eq!(labs.sweep().await.unwrap(), 2);
    assert_eq!(labs::get(&test.db, overdue).await.unwrap().status, "expired");
    assert_eq!(labs::get(&test.db, stuck).await.unwrap().status, "failed");
    assert_eq!(labs.sweep().await.unwrap(), 0);
});

#[derive(Default)]
struct Peers(Mutex<Vec<(String, String)>>);
impl PeerServer for Peers {
    async fn install(&self, key: &str, ip: &str) -> Result<()> {
        let mut peers = self.0.lock().unwrap();
        peers.retain(|(known, _)| known != key);
        peers.push((key.into(), ip.into()));
        Ok(())
    }
    async fn remove(&self, key: &str, _: &str) -> Result<()> {
        self.0.lock().unwrap().retain(|(known, _)| known != key);
        Ok(())
    }
}

test!(vpn_addresses_are_unique_and_free_again_after_use, test, {
    let server = Peers::default();
    let mut people = Vec::new();
    for i in 0..6 {
        people.push(test.person(&format!("p{i}"), "student").await);
    }
    let keys: Vec<String> = people.iter().map(|_| generate_keypair().1).collect();
    let registered =
        join_all(people.iter().zip(&keys).map(|(who, key)| vpn::register(&test.db, who, Some(&server), Some(key))))
            .await;
    let mut addresses: Vec<String> = registered.into_iter().map(|peer| peer.unwrap().0.allocated_ip).collect();
    addresses.sort();
    addresses.dedup();
    assert_eq!((addresses.len(), server.0.lock().unwrap().len()), (6, 6));

    // Every address was used once. Only a revoked one can be given out again.
    let owner = people[0].id;
    let old = addresses.iter().map(|ip| format!("'{ip}'")).collect::<Vec<_>>().join(", ");
    test.sql(&format!(
        "INSERT INTO vpn_peers (id, user_id, public_key, allocated_ip, is_active)
         SELECT gen_random_uuid(), '{owner}', 'old-' || n, '10.200.0.' || n, false FROM generate_series(2, 254) AS n
         WHERE '10.200.0.' || n NOT IN ({old})"
    ))
    .await;
    vpn::revoke(&test.db, &people[0], Some(&server)).await.unwrap();
    assert_eq!(server.0.lock().unwrap().len(), 5);
    let (again, new) = vpn::register(&test.db, &people[0], Some(&server), Some(&keys[0])).await.unwrap();
    let active = test.count("SELECT count(DISTINCT allocated_ip) FROM vpn_peers WHERE is_active").await;
    assert!(new && active == 6, "{} is used twice", again.allocated_ip);

    // After a restart the interface is empty, and one peer is over its time.
    server.0.lock().unwrap().clear();
    let late = people[1].id;
    test.sql(&format!("UPDATE vpn_peers SET expires_at = now() - interval '1 day' WHERE user_id = '{late}'")).await;
    vpn::reconcile(&test.db, &server).await.unwrap();
    assert_eq!(server.0.lock().unwrap().len(), 5);
    assert!(vpn::active(&test.db, late).await.unwrap().is_none());
});

test!(a_broadcast_is_read_by_each_person_alone, test, {
    let organizer = test.person("organizer", "competition_organizer").await;
    let (one, two) = (test.person("one", "student").await, test.person("two", "student").await);
    let start = notifications::now(&test.db).await.unwrap();
    let data: AnnouncementCreate = serde_json::from_value(json!({"title": "Hello", "body": "All"})).unwrap();
    notifications::announce(&test.db, &organizer, data).await.unwrap();
    assert_eq!(notifications::since(&test.db, start).await.unwrap().len(), 1);
    let list = notifications::list(&test.db, one.id, 10).await.unwrap();
    assert_eq!((list.unread_count, list.items.len()), (1, 1));
    assert!(notifications::mark_read(&test.db, one.id, list.items[0].id).await.unwrap().is_read);
    assert_eq!(notifications::list(&test.db, one.id, 10).await.unwrap().unread_count, 0);
    assert_eq!(notifications::list(&test.db, two.id, 10).await.unwrap().unread_count, 1);
});

test!(competitions_move_on_time_and_count_only_their_own_time, test, {
    let organizer = test.person("organizer", "competition_organizer").await;
    let author = test.person("author", "faculty").await;
    let (early, late) = (test.person("early", "student").await, test.person("late", "student").await);
    let challenge = test.challenge(&author, "Counted", json!({})).await;
    let now = Utc::now();
    let data: CompetitionCreate = serde_json::from_value(json!({
        "title": "Cup", "start_at": now + TimeDelta::hours(1), "end_at": now + TimeDelta::hours(2),
    }))
    .unwrap();
    let id = competitions::create(&test.db, &organizer, data).await.unwrap().summary.id;
    let add: CompetitionChallengeAdd = serde_json::from_value(json!({"challenge_id": challenge})).unwrap();
    competitions::add_challenge(&test.db, &organizer, id, &add).await.unwrap();
    competitions::transition(&test.db, &organizer, id, Action::StartRegistration).await.unwrap();
    for who in [&early, &late] {
        competitions::register(&test.db, who, id).await.unwrap();
    }
    competitions::transition(&test.db, &organizer, id, Action::Schedule).await.unwrap();
    assert_eq!(competitions::advance_due(&test.db).await.unwrap(), 0);
    test.sql("UPDATE competitions SET start_at = now() - interval '2 hours'").await;
    let moved = join_all((0..3).map(|_| competitions::advance_due(&test.db))).await;
    assert_eq!(moved.into_iter().map(|count| count.unwrap()).sum::<usize>(), 1, "one process starts it");

    let flag = FlagSubmit { flag: "RW{right}".into(), lab_id: None };
    submissions::submit(&test.db, &early, challenge, &flag).await.unwrap();
    test.sql("UPDATE submissions SET created_at = now() - interval '90 minutes'").await;
    submissions::submit(&test.db, &late, challenge, &flag).await.unwrap();
    test.sql("UPDATE competitions SET end_at = now() - interval '1 hour'").await;
    assert_eq!(competitions::advance_due(&test.db).await.unwrap(), 1);
    let board = competitions::leaderboard(&test.db, id, 10, false).await.unwrap();
    let points: Vec<_> =
        board.items.iter().filter(|entry| entry.points > 0).map(|entry| entry.display_name.clone()).collect();
    assert_eq!(points, ["early"]);
});

test!(competition_registration_deadline_override_points_and_hidden_drafts, test, {
    let organizer = test.person("organizer", "competition_organizer").await;
    let author = test.person("author", "faculty").await;
    let student = test.person("student", "student").await;
    let challenge = test.challenge(&author, "Scored", json!({"points": 100})).await;
    let now = Utc::now();

    // O8: drafts are hidden from non-managers in list, get and leaderboard.
    let draft_data: CompetitionCreate = serde_json::from_value(json!({
        "title": "Secret Cup",
        "start_at": now - TimeDelta::hours(1),
        "end_at": now + TimeDelta::hours(2),
        "registration_ends_at": now - TimeDelta::minutes(5),
        "scoring_mode": "override",
    }))
    .unwrap();
    let id = competitions::create(&test.db, &organizer, draft_data).await.unwrap().summary.id;
    assert!(competitions::list(&test.db, None, false).await.unwrap().is_empty());
    assert_eq!(competitions::list(&test.db, None, true).await.unwrap().len(), 1);
    assert_eq!(competitions::get(&test.db, id, Some(student.id), false).await.unwrap_err().kind, Kind::NotFound);
    assert_eq!(competitions::leaderboard(&test.db, id, 10, false).await.unwrap_err().kind, Kind::NotFound);
    assert!(competitions::get(&test.db, id, Some(organizer.id), true).await.is_ok());

    let add: CompetitionChallengeAdd =
        serde_json::from_value(json!({"challenge_id": challenge, "points": 250})).unwrap();
    competitions::add_challenge(&test.db, &organizer, id, &add).await.unwrap();
    competitions::transition(&test.db, &organizer, id, Action::StartRegistration).await.unwrap();

    // O6: registration is rejected after registration_ends_at.
    assert_eq!(competitions::register(&test.db, &student, id).await.unwrap_err().kind, Kind::Conflict);
    test.sql(&format!("UPDATE competitions SET registration_ends_at = now() + interval '1 hour' WHERE id = '{id}'"))
        .await;
    competitions::register(&test.db, &student, id).await.unwrap();

    // O7: override scoring uses competition_challenges.points when set.
    let flag = FlagSubmit { flag: "RW{right}".into(), lab_id: None };
    submissions::submit(&test.db, &student, challenge, &flag).await.unwrap();
    let board = competitions::leaderboard(&test.db, id, 10, false).await.unwrap();
    assert_eq!(board.items[0].points, 250);
    let results = competitions::results(&test.db, id).await.unwrap();
    assert_eq!(results.entries[0].points, 250);
});

test!(static_challenges_have_no_lab_and_template_version_overrides_image, test, {
    use cyberlab_domain::templates::MachineTemplateCreate;
    use cyberlab_store::templates;

    let author = test.person("author", "faculty").await;
    let student = test.person("student", "student").await;
    let static_id = test.challenge(&author, "Static PCAP", json!({"environment_type": "static"})).await;
    let labs = test.labs();
    assert_eq!(labs.launch(&student, static_id, false, None).await.unwrap_err().kind, Kind::BadRequest);

    let tpl: MachineTemplateCreate = serde_json::from_value(json!({
        "slug": "ctf-box",
        "title": "CTF Box",
        "base_image": "custom/ctf-box:1.0",
    }))
    .unwrap();
    templates::create(&test.db, &author, tpl).await.unwrap();
    let ver = templates::create_version(
        &test.db,
        &author,
        "ctf-box",
        serde_json::from_value(json!({"image_ref": "registry.local/ctf-box:2.0"})).unwrap(),
        templates::Limits { cpu: 4.0, memory_mb: 4096 },
    )
    .await
    .unwrap();
    let ch = test
        .challenge(
            &author,
            "Templated Box",
            json!({
                "environment_type": "docker",
                "template_version_id": ver.id,
                "lab_config": {"image": "fallback:1.0"},
            }),
        )
        .await;
    let resolved = labs::config(
        &test.db.get().await.unwrap(),
        ch,
        &cyberlab_domain::labs::Limits {
            image: "alpine:3.20",
            default_minutes: 60,
            max_minutes: 240,
            max_instances: 2,
        },
    )
    .await
    .unwrap();
    assert_eq!(resolved.image, "registry.local/ctf-box:2.0");
    assert_eq!(challenges::get(&test.db, &author, ch).await.unwrap().template_version_id, Some(ver.id));

    let missing = json!({"environment_type": "docker", "template_version_id": Uuid::new_v4()});
    let mut bad =
        json!({"title": "Bad", "description": "d", "category": "Linux", "difficulty": "beginner", "points": 10});
    bad.as_object_mut().unwrap().extend(missing.as_object().unwrap().clone());
    assert_eq!(
        challenges::create(&test.db, &author, serde_json::from_value(bad).unwrap()).await.unwrap_err().kind,
        Kind::NotFound
    );
});

test!(old_stopped_labs_are_reaped_by_the_sweep, test, {
    let author = test.person("author", "faculty").await;
    let student = test.person("student", "student").await;
    let box_id = test.lab_challenge(&author, "Old Box").await;
    let labs = test.labs();
    let lab_id = labs.launch(&student, box_id, false, None).await.unwrap().id;
    labs.stop(&student, lab_id).await.unwrap();
    assert_eq!(labs.sweep().await.unwrap(), 0);
    test.sql(&format!("UPDATE lab_instances SET updated_at = now() - interval '25 hours' WHERE id = '{lab_id}'")).await;
    assert_eq!(labs.sweep().await.unwrap(), 1);
    let lab = labs::get(&test.db, lab_id).await.unwrap();
    assert_eq!(lab.status, "terminated");
    assert!(lab.provider_ref.is_none());
    assert_eq!(test.count("SELECT count(*) FROM audit_logs WHERE event = 'lab.reap_auto'").await, 1);
});

test!(lab_challenges_require_lab_id_and_audit_shared_flags, test, {
    let author = test.person("author", "faculty").await;
    let alice = test.person("alice", "student").await;
    let bob = test.person("bob", "student").await;
    let box_id = test.lab_challenge(&author, "Shared Flag Box").await;

    // Submitting without lab_id is rejected on lab challenges.
    let static_guess = FlagSubmit { flag: "RW{right}".into(), lab_id: None };
    assert_eq!(submissions::submit(&test.db, &alice, box_id, &static_guess).await.unwrap_err().kind, Kind::Conflict);

    let labs = test.labs();
    let alice_lab = labs.launch(&alice, box_id, false, None).await.unwrap().id;
    let bob_lab = labs.launch(&bob, box_id, false, None).await.unwrap().id;
    let shared_flag = "RW{lab-alice123}";
    let shared_hash = cyberlab_domain::flags::hash(shared_flag);
    test.sql(&format!("UPDATE lab_instances SET flag_hash = '{shared_hash}' WHERE id = '{alice_lab}'")).await;

    let attempt = FlagSubmit { flag: shared_flag.into(), lab_id: Some(bob_lab) };
    let res = submissions::submit(&test.db, &bob, box_id, &attempt).await.unwrap();
    assert!(!res.correct);
    assert_eq!(test.count("SELECT count(*) FROM audit_logs WHERE event = 'flag.shared'").await, 1);
});

test!(correct_flag_closes_lab_and_blocks_relaunch_and_resubmission, test, {
    let author = test.person("author", "faculty").await;
    let student1 = test.person("student1", "student").await;
    let student2 = test.person("student2", "student").await;
    let box_id = test.lab_challenge(&author, "Auto Close Box").await;
    let labs = test.labs();

    let lab1_id = labs.launch(&student1, box_id, false, None).await.unwrap().id;
    let flag1 = "RW{lab-student1-solve}";
    let hash1 = cyberlab_domain::flags::hash(flag1);
    test.sql(&format!("UPDATE lab_instances SET flag_hash = '{hash1}' WHERE id = '{lab1_id}'")).await;

    let solve1 =
        submissions::submit(&test.db, &student1, box_id, &FlagSubmit { flag: flag1.into(), lab_id: Some(lab1_id) })
            .await
            .unwrap();
    assert!(solve1.correct);
    assert!(!solve1.already_solved);
    assert_eq!(labs.close_for_challenge(&student1, box_id).await, 1);

    assert_eq!(labs::get(&test.db, lab1_id).await.unwrap().status, "expired");
    assert_eq!(
        submissions::submit(&test.db, &student1, box_id, &FlagSubmit { flag: flag1.into(), lab_id: Some(lab1_id) })
            .await
            .unwrap_err()
            .kind,
        Kind::Conflict
    );
    assert_eq!(
        submissions::submit(&test.db, &student1, box_id, &FlagSubmit { flag: flag1.into(), lab_id: None })
            .await
            .unwrap_err()
            .kind,
        Kind::Conflict
    );
    assert_eq!(labs.launch(&student1, box_id, false, None).await.unwrap_err().kind, Kind::Conflict);
    assert_eq!(labs.reset(&student1, lab1_id).await.unwrap_err().kind, Kind::Conflict);

    // Another student can still launch a lab and solve the same challenge.
    let lab2_id = labs.launch(&student2, box_id, false, None).await.unwrap().id;
    let flag2 = "RW{lab-student2-solve}";
    let hash2 = cyberlab_domain::flags::hash(flag2);
    test.sql(&format!("UPDATE lab_instances SET flag_hash = '{hash2}' WHERE id = '{lab2_id}'")).await;
    let solve2 =
        submissions::submit(&test.db, &student2, box_id, &FlagSubmit { flag: flag2.into(), lab_id: Some(lab2_id) })
            .await
            .unwrap();
    assert!(solve2.correct);
});

test!(challenge_reset_respects_admin_toggle_and_allows_admin_override, test, {
    use cyberlab_domain::challenges::ChallengeUpdate;

    let admin = test.person("admin", "sysadmin").await;
    let student = test.person("student", "student").await;
    let other = test.person("other", "student").await;
    let box_id = test.lab_challenge(&admin, "Resettable Box").await;
    let labs = test.labs();

    // Default allow_reset is false.
    let challenge = challenges::get(&test.db, &student, box_id).await.unwrap();
    assert!(!challenge.allow_reset);

    // Unsolved challenge cannot be self-reset even after allow_reset is enabled.
    let enable = ChallengeUpdate { allow_reset: Some(true), ..Default::default() };
    challenges::update(&test.db, &admin, box_id, enable).await.unwrap();
    assert_eq!(submissions::reset_self(&test.db, &student, box_id).await.unwrap_err().kind, Kind::Conflict);

    // Disable allow_reset, solve, and verify self-reset is forbidden.
    let disable = ChallengeUpdate { allow_reset: Some(false), ..Default::default() };
    challenges::update(&test.db, &admin, box_id, disable).await.unwrap();
    let lab1_id = labs.launch(&student, box_id, false, None).await.unwrap().id;
    let flag1 = "RW{lab-reset-one}";
    let hash1 = cyberlab_domain::flags::hash(flag1);
    test.sql(&format!("UPDATE lab_instances SET flag_hash = '{hash1}' WHERE id = '{lab1_id}'")).await;
    submissions::submit(&test.db, &student, box_id, &FlagSubmit { flag: flag1.into(), lab_id: Some(lab1_id) })
        .await
        .unwrap();
    labs.close_for_challenge(&student, box_id).await;
    assert_eq!(submissions::stats(&test.db, student.id).await.unwrap().points, 100);
    assert_eq!(submissions::reset_self(&test.db, &student, box_id).await.unwrap_err().kind, Kind::Forbidden);

    // Enable allow_reset and verify full progress reset (points drop to 0, lab can launch again).
    let enable = ChallengeUpdate { allow_reset: Some(true), ..Default::default() };
    challenges::update(&test.db, &admin, box_id, enable).await.unwrap();
    let reset = submissions::reset_self(&test.db, &student, box_id).await.unwrap();
    assert_eq!(reset.submissions_removed, 1);
    assert_eq!(submissions::stats(&test.db, student.id).await.unwrap().points, 0);
    assert_eq!(test.count(&format!("SELECT count(*) FROM score_events WHERE challenge_id = '{box_id}'")).await, 0);

    // Student can launch a fresh lab and re-solve for points again.
    let lab2_id = labs.launch(&student, box_id, false, None).await.unwrap().id;
    let flag2 = "RW{lab-reset-two}";
    let hash2 = cyberlab_domain::flags::hash(flag2);
    test.sql(&format!("UPDATE lab_instances SET flag_hash = '{hash2}' WHERE id = '{lab2_id}'")).await;
    submissions::submit(&test.db, &student, box_id, &FlagSubmit { flag: flag2.into(), lab_id: Some(lab2_id) })
        .await
        .unwrap();
    assert_eq!(submissions::stats(&test.db, student.id).await.unwrap().points, 100);

    // Admin disables allow_reset again, yet can still reset a single user or all users directly.
    let disable = ChallengeUpdate { allow_reset: Some(false), ..Default::default() };
    challenges::update(&test.db, &admin, box_id, disable).await.unwrap();
    let other_lab = labs.launch(&other, box_id, false, None).await.unwrap().id;
    let other_flag = "RW{lab-reset-other}";
    let other_hash = cyberlab_domain::flags::hash(other_flag);
    test.sql(&format!("UPDATE lab_instances SET flag_hash = '{other_hash}' WHERE id = '{other_lab}'")).await;
    submissions::submit(&test.db, &other, box_id, &FlagSubmit { flag: other_flag.into(), lab_id: Some(other_lab) })
        .await
        .unwrap();

    submissions::reset_admin(&test.db, &admin, box_id, Some(student.id)).await.unwrap();
    assert_eq!(submissions::stats(&test.db, student.id).await.unwrap().points, 0);
    assert_eq!(submissions::stats(&test.db, other.id).await.unwrap().points, 100);

    submissions::reset_admin(&test.db, &admin, box_id, None).await.unwrap();
    assert_eq!(submissions::stats(&test.db, other.id).await.unwrap().points, 0);
    assert_eq!(test.count("SELECT count(*) FROM audit_logs WHERE event = 'challenge.reset'").await, 1);
    assert_eq!(test.count("SELECT count(*) FROM audit_logs WHERE event = 'challenge.reset_admin'").await, 2);
});
