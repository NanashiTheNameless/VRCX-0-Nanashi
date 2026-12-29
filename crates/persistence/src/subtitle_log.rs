//! Fork: subtitles the user chose to keep, in a database file of their own.
//!
//! The file is separate from the main database so that nothing which syncs
//! tables can ever reach it. Subtitle history must never be synced.
use std::collections::{HashMap, HashSet};
use std::path::Path;

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::Serialize;

use crate::{Error, Result};

pub const SUBTITLE_LOG_DB_FILE: &str = "VRCX-0-Nanashi-Subtitles.db";
const MAX_PAGE: u32 = 200;
/// Stands for "keep forever"; far above any age in seconds.
const FOREVER_SECONDS: i64 = i64::MAX;

/// `presence` holds who was there from one line to another. A row without
/// `last_line` runs to the end of its visit.
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS visits (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_user_id TEXT NOT NULL,
    location TEXT NOT NULL,
    world_id TEXT NOT NULL,
    world_name TEXT NOT NULL,
    group_id TEXT NOT NULL,
    access TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    visit_id INTEGER NOT NULL REFERENCES visits(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    text TEXT NOT NULL,
    translation TEXT NOT NULL DEFAULT '',
    voice INTEGER
);
CREATE INDEX IF NOT EXISTS lines_visit ON lines (visit_id, id);
CREATE TABLE IF NOT EXISTS presence (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    visit_id INTEGER NOT NULL REFERENCES visits(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL,
    display_name TEXT NOT NULL,
    friend INTEGER NOT NULL,
    watched INTEGER NOT NULL DEFAULT 0,
    first_line INTEGER NOT NULL,
    last_line INTEGER
);
CREATE INDEX IF NOT EXISTS presence_visit ON presence (visit_id, user_id);
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubtitleKeep {
    Never,
    Seconds(i64),
    Forever,
}

/// What a line has to have in common with a rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubtitleRuleMatch {
    /// This user was in the instance.
    User(String),
    /// Any friend was in the instance.
    Friends,
    /// Anyone the safety settings warn about was in the instance.
    Watched,
    /// The instance belonged to one of these groups.
    Groups(Vec<String>),
    World(String),
    /// `public`, `friends+`, `friends`, `invite+`, `invite` or `group`.
    Access(String),
}

/// The longest matching rule applies, `default_keep` when none matches, and a
/// matching rule that says never always wins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleRetention {
    pub default_keep: SubtitleKeep,
    pub rules: Vec<(SubtitleRuleMatch, SubtitleKeep)>,
}

/// Where a line was said and who was there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubtitleScene {
    pub owner_user_id: String,
    pub location: String,
    pub world_id: String,
    pub world_name: String,
    pub group_id: String,
    pub access: String,
    pub people: Vec<SubtitleScenePerson>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubtitleScenePerson {
    pub user_id: String,
    pub display_name: String,
    pub friend: bool,
    pub watched: bool,
}

impl SubtitleScenePerson {
    fn key(&self) -> PresenceKey {
        (self.user_id.clone(), self.friend, self.watched)
    }
}

/// User ID, friend and watched. A change of any of them starts a new row.
type PresenceKey = (String, bool, bool);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleLogLine {
    pub id: i64,
    pub visit_id: i64,
    pub created_at: i64,
    pub text: String,
    pub translation: String,
    /// Numbered within a visit, when voices were told apart.
    pub voice: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleLogPerson {
    pub user_id: String,
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleLogVisit {
    pub id: i64,
    pub location: String,
    pub world_id: String,
    pub world_name: String,
    /// Everyone who was there while a saved line was said.
    pub people: Vec<SubtitleLogPerson>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleLogPage {
    /// Newest first.
    pub lines: Vec<SubtitleLogLine>,
    pub visits: Vec<SubtitleLogVisit>,
    pub has_more: bool,
}

/// The visit new lines are added to.
#[derive(Clone)]
struct OpenVisit {
    id: i64,
    owner_user_id: String,
    location: String,
    last_line: i64,
    /// The `presence` rows that are still open.
    present: HashMap<PresenceKey, i64>,
}

pub struct SubtitleLogStore {
    conn: Connection,
    current: Option<OpenVisit>,
}

/// Adds `value` and returns its placeholder.
fn bind(values: &mut Vec<Value>, value: impl Into<Value>) -> String {
    values.push(value.into());
    format!("?{}", values.len())
}

fn present_condition(condition: &str) -> String {
    format!(
        "EXISTS (SELECT 1 FROM presence p WHERE p.visit_id = l.visit_id AND {condition}
           AND l.id >= p.first_line AND (p.last_line IS NULL OR l.id <= p.last_line))"
    )
}

fn match_condition(rule: &SubtitleRuleMatch, values: &mut Vec<Value>) -> String {
    match rule {
        SubtitleRuleMatch::User(user_id) => {
            let user_id = bind(values, user_id.clone());
            present_condition(&format!("p.user_id = {user_id}"))
        }
        SubtitleRuleMatch::Friends => present_condition("p.friend = 1"),
        SubtitleRuleMatch::Watched => present_condition("p.watched = 1"),
        SubtitleRuleMatch::Groups(group_ids) => {
            let group_ids: Vec<String> = group_ids
                .iter()
                .filter(|group_id| !group_id.is_empty())
                .map(|group_id| bind(values, group_id.clone()))
                .collect();
            format!("v.group_id IN ({})", group_ids.join(", "))
        }
        SubtitleRuleMatch::World(world_id) => {
            format!("v.world_id = {}", bind(values, world_id.clone()))
        }
        SubtitleRuleMatch::Access(access) => {
            format!("v.access = {}", bind(values, access.clone()))
        }
    }
}

/// Condition for lines `l` in visits `v` that must not be kept any longer.
fn expired_condition(retention: &SubtitleRetention, now: i64, values: &mut Vec<Value>) -> String {
    let mut never = vec!["0".to_string()];
    // `MAX` of a single value is an aggregate, so there are always two.
    let mut keep = vec!["-1".to_string(), "-1".to_string()];
    for (rule, rule_keep) in &retention.rules {
        let condition = match_condition(rule, values);
        let seconds = match rule_keep {
            SubtitleKeep::Never => {
                never.push(condition);
                continue;
            }
            SubtitleKeep::Seconds(seconds) => (*seconds).max(0),
            SubtitleKeep::Forever => FOREVER_SECONDS,
        };
        keep.push(format!("CASE WHEN {condition} THEN {seconds} ELSE -1 END"));
    }
    let default_seconds = match retention.default_keep {
        // Any line without a longer rule, even one from this second.
        SubtitleKeep::Never => -1,
        SubtitleKeep::Seconds(seconds) => seconds.max(0),
        SubtitleKeep::Forever => FOREVER_SECONDS,
    };
    let now = bind(values, now);
    let longest = format!("MAX({})", keep.join(", "));
    format!(
        "(({never}) OR MAX({now} - l.created_at, 0) >
           (CASE WHEN {longest} < 0 THEN {default_seconds} ELSE {longest} END))",
        never = never.join(" OR "),
    )
}

fn like_pattern(search: &str) -> String {
    let mut pattern = String::from("%");
    for character in search.chars() {
        if matches!(character, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern.push('%');
    pattern
}

/// For files made before the column existed.
fn add_column(conn: &Connection, table: &str, column: &str, definition: &str) -> Result<()> {
    let exists = conn
        .prepare("SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2")
        .and_then(|mut statement| statement.exists([table, column]))
        .map_err(Error::sqlite)?;
    if !exists {
        conn.execute_batch(&format!(
            "ALTER TABLE {table} ADD COLUMN {column} {definition};"
        ))
        .map_err(Error::sqlite)?;
    }
    Ok(())
}

impl SubtitleLogStore {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path).map_err(Error::sqlite)?)
    }

    fn init(conn: Connection) -> Result<Self> {
        // Deleted speech must not stay readable in the file's free pages.
        conn.execute_batch("PRAGMA secure_delete = ON; PRAGMA foreign_keys = ON;")
            .map_err(Error::sqlite)?;
        conn.execute_batch(SCHEMA).map_err(Error::sqlite)?;
        add_column(&conn, "lines", "voice", "INTEGER")?;
        add_column(&conn, "presence", "watched", "INTEGER NOT NULL DEFAULT 0")?;
        Ok(Self {
            conn,
            current: None,
        })
    }

    /// Saves a line unless `retention` says it must not be kept. Returns its
    /// id when it was saved.
    pub fn add_line(
        &mut self,
        scene: &SubtitleScene,
        text: &str,
        voice: Option<u32>,
        created_at: i64,
        retention: &SubtitleRetention,
    ) -> Result<Option<i64>> {
        let transaction = self.conn.transaction().map_err(Error::sqlite)?;
        let mut visit = match &self.current {
            Some(visit)
                if visit.owner_user_id == scene.owner_user_id
                    && visit.location == scene.location =>
            {
                visit.clone()
            }
            _ => {
                transaction
                    .execute(
                        "INSERT INTO visits
                             (owner_user_id, location, world_id, world_name, group_id, access)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![
                            scene.owner_user_id,
                            scene.location,
                            scene.world_id,
                            scene.world_name,
                            scene.group_id,
                            scene.access
                        ],
                    )
                    .map_err(Error::sqlite)?;
                OpenVisit {
                    id: transaction.last_insert_rowid(),
                    owner_user_id: scene.owner_user_id.clone(),
                    location: scene.location.clone(),
                    last_line: 0,
                    present: HashMap::new(),
                }
            }
        };
        transaction
            .execute(
                "INSERT INTO lines (visit_id, created_at, text, voice) VALUES (?1, ?2, ?3, ?4)",
                params![visit.id, created_at, text, voice],
            )
            .map_err(Error::sqlite)?;
        let line_id = transaction.last_insert_rowid();

        let now_present: HashSet<PresenceKey> =
            scene.people.iter().map(SubtitleScenePerson::key).collect();
        let gone: Vec<PresenceKey> = visit
            .present
            .keys()
            .filter(|key| !now_present.contains(*key))
            .cloned()
            .collect();
        for key in gone {
            if let Some(row) = visit.present.remove(&key) {
                transaction
                    .execute(
                        "UPDATE presence SET last_line = ?1 WHERE id = ?2",
                        params![visit.last_line, row],
                    )
                    .map_err(Error::sqlite)?;
            }
        }
        for person in &scene.people {
            let key = person.key();
            if visit.present.contains_key(&key) {
                continue;
            }
            transaction
                .execute(
                    "INSERT INTO presence
                         (visit_id, user_id, display_name, friend, watched, first_line)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        visit.id,
                        person.user_id,
                        person.display_name,
                        person.friend,
                        person.watched,
                        line_id
                    ],
                )
                .map_err(Error::sqlite)?;
            visit.present.insert(key, transaction.last_insert_rowid());
        }

        let mut values = Vec::new();
        let expired = expired_condition(retention, created_at, &mut values);
        let line = bind(&mut values, line_id);
        let refused: bool = transaction
            .query_row(
                &format!(
                    "SELECT {expired} FROM lines l JOIN visits v ON v.id = l.visit_id
                     WHERE l.id = {line}"
                ),
                params_from_iter(values),
                |row| row.get(0),
            )
            .map_err(Error::sqlite)?;
        if refused {
            // Dropping the transaction undoes everything, so a line that may
            // not be kept leaves nothing behind.
            return Ok(None);
        }
        transaction.commit().map_err(Error::sqlite)?;
        visit.last_line = line_id;
        self.current = Some(visit);
        Ok(Some(line_id))
    }

    pub fn set_translation(&self, line_id: i64, translation: &str) -> Result<()> {
        self.conn
            .execute(
                "UPDATE lines SET translation = ?1 WHERE id = ?2",
                params![translation, line_id],
            )
            .map_err(Error::sqlite)?;
        Ok(())
    }

    /// Deletes every line, of any account, that is past what `retention`
    /// allows. Returns how many there were.
    pub fn prune(&mut self, retention: &SubtitleRetention, now: i64) -> Result<usize> {
        let mut values = Vec::new();
        let expired = expired_condition(retention, now, &mut values);
        self.delete(
            &format!(
                "DELETE FROM lines WHERE id IN (
                     SELECT l.id FROM lines l JOIN visits v ON v.id = l.visit_id WHERE {expired})"
            ),
            values,
        )
    }

    pub fn delete_line(&mut self, owner_user_id: &str, line_id: i64) -> Result<usize> {
        self.delete(
            "DELETE FROM lines WHERE id = ?1
               AND visit_id IN (SELECT id FROM visits WHERE owner_user_id = ?2)",
            vec![line_id.into(), owner_user_id.to_string().into()],
        )
    }

    pub fn clear(&mut self, owner_user_id: &str) -> Result<usize> {
        self.delete(
            "DELETE FROM lines
             WHERE visit_id IN (SELECT id FROM visits WHERE owner_user_id = ?1)",
            vec![owner_user_id.to_string().into()],
        )
    }

    /// Runs a `DELETE` on `lines`, then forgets visits and people that no
    /// remaining line mentions.
    fn delete(&mut self, sql: &str, values: Vec<Value>) -> Result<usize> {
        let transaction = self.conn.transaction().map_err(Error::sqlite)?;
        let deleted = transaction
            .execute(sql, params_from_iter(values))
            .map_err(Error::sqlite)?;
        if deleted == 0 {
            return Ok(0);
        }
        transaction
            .execute_batch(
                "DELETE FROM visits WHERE NOT EXISTS
                     (SELECT 1 FROM lines l WHERE l.visit_id = visits.id);
                 DELETE FROM presence WHERE NOT EXISTS
                     (SELECT 1 FROM lines l WHERE l.visit_id = presence.visit_id
                        AND l.id >= presence.first_line
                        AND (presence.last_line IS NULL OR l.id <= presence.last_line));",
            )
            .map_err(Error::sqlite)?;
        transaction.commit().map_err(Error::sqlite)?;
        // Rows the open visit refers to may be gone; the next line starts a
        // new one.
        self.current = None;
        Ok(deleted)
    }

    pub fn count(&self, owner_user_id: &str) -> Result<u32> {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM lines l JOIN visits v ON v.id = l.visit_id
                 WHERE v.owner_user_id = ?1",
                [owner_user_id],
                |row| row.get(0),
            )
            .map_err(Error::sqlite)
    }

    /// Lines older than `before_id`, newest first. `search` looks at the text,
    /// its translation, the world and the people who were there.
    pub fn page(
        &self,
        owner_user_id: &str,
        search: &str,
        before_id: Option<i64>,
        limit: u32,
    ) -> Result<SubtitleLogPage> {
        let limit = limit.clamp(1, MAX_PAGE) as usize;
        let mut statement = self
            .conn
            .prepare(
                "SELECT l.id, l.visit_id, l.created_at, l.text, l.translation, l.voice
                 FROM lines l JOIN visits v ON v.id = l.visit_id
                 WHERE v.owner_user_id = ?1 AND (?2 IS NULL OR l.id < ?2)
                   AND (?3 = '%%'
                     OR l.text LIKE ?3 ESCAPE '\\' OR l.translation LIKE ?3 ESCAPE '\\'
                     OR v.world_name LIKE ?3 ESCAPE '\\'
                     OR EXISTS (SELECT 1 FROM presence p WHERE p.visit_id = l.visit_id
                          AND p.display_name LIKE ?3 ESCAPE '\\' AND l.id >= p.first_line
                          AND (p.last_line IS NULL OR l.id <= p.last_line)))
                 ORDER BY l.id DESC LIMIT ?4",
            )
            .map_err(Error::sqlite)?;
        let mut lines = statement
            .query_map(
                params![
                    owner_user_id,
                    before_id,
                    like_pattern(search.trim()),
                    limit as i64 + 1
                ],
                |row| {
                    Ok(SubtitleLogLine {
                        id: row.get(0)?,
                        visit_id: row.get(1)?,
                        created_at: row.get(2)?,
                        text: row.get(3)?,
                        translation: row.get(4)?,
                        voice: row.get(5)?,
                    })
                },
            )
            .map_err(Error::sqlite)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(Error::sqlite)?;
        let has_more = lines.len() > limit;
        lines.truncate(limit);

        let mut visits: Vec<SubtitleLogVisit> = Vec::new();
        for line in &lines {
            if visits.iter().any(|visit| visit.id == line.visit_id) {
                continue;
            }
            if let Some(visit) = self.visit(line.visit_id)? {
                visits.push(visit);
            }
        }
        Ok(SubtitleLogPage {
            lines,
            visits,
            has_more,
        })
    }

    fn visit(&self, visit_id: i64) -> Result<Option<SubtitleLogVisit>> {
        let visit = self
            .conn
            .query_row(
                "SELECT id, location, world_id, world_name FROM visits WHERE id = ?1",
                [visit_id],
                |row| {
                    Ok(SubtitleLogVisit {
                        id: row.get(0)?,
                        location: row.get(1)?,
                        world_id: row.get(2)?,
                        world_name: row.get(3)?,
                        people: Vec::new(),
                    })
                },
            )
            .optional()
            .map_err(Error::sqlite)?;
        let Some(mut visit) = visit else {
            return Ok(None);
        };
        let mut statement = self
            .conn
            .prepare(
                "SELECT user_id, MAX(display_name) FROM presence WHERE visit_id = ?1
                 GROUP BY user_id ORDER BY MAX(display_name) COLLATE NOCASE",
            )
            .map_err(Error::sqlite)?;
        visit.people = statement
            .query_map([visit_id], |row| {
                Ok(SubtitleLogPerson {
                    user_id: row.get(0)?,
                    display_name: row.get(1)?,
                })
            })
            .map_err(Error::sqlite)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(Error::sqlite)?;
        Ok(Some(visit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3600;

    fn store() -> SubtitleLogStore {
        SubtitleLogStore::init(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn scene(world: &str, people: &[(&str, bool)]) -> SubtitleScene {
        SubtitleScene {
            owner_user_id: "usr_me".into(),
            location: format!("{world}:1"),
            world_id: world.into(),
            world_name: format!("Name of {world}"),
            group_id: String::new(),
            access: "public".into(),
            people: people
                .iter()
                .map(|(user_id, friend)| SubtitleScenePerson {
                    user_id: (*user_id).into(),
                    display_name: format!("Name of {user_id}"),
                    friend: *friend,
                    watched: false,
                })
                .collect(),
        }
    }

    fn retention(
        default_keep: SubtitleKeep,
        rules: &[(SubtitleRuleMatch, SubtitleKeep)],
    ) -> SubtitleRetention {
        SubtitleRetention {
            default_keep,
            rules: rules.to_vec(),
        }
    }

    fn texts(store: &SubtitleLogStore) -> Vec<String> {
        let page = store.page("usr_me", "", None, 100).unwrap();
        page.lines.into_iter().map(|line| line.text).collect()
    }

    fn rows(store: &SubtitleLogStore, table: &str) -> i64 {
        store
            .conn
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    }

    #[test]
    fn lines_expire_after_the_default_without_a_rule() {
        let mut store = store();
        let keep = retention(SubtitleKeep::Seconds(HOUR), &[]);
        store
            .add_line(&scene("wrld_a", &[]), "old", None, 0, &keep)
            .unwrap();
        store
            .add_line(&scene("wrld_a", &[]), "new", None, HOUR, &keep)
            .unwrap();
        assert_eq!(store.prune(&keep, HOUR).unwrap(), 0);
        assert_eq!(store.prune(&keep, HOUR + 1).unwrap(), 1);
        assert_eq!(texts(&store), ["new"]);
        let forever = retention(SubtitleKeep::Forever, &[]);
        assert_eq!(store.prune(&forever, i64::from(u32::MAX)).unwrap(), 0);
    }

    #[test]
    fn a_matching_rule_replaces_the_default_and_the_longest_wins() {
        let mut store = store();
        let keep = retention(
            SubtitleKeep::Seconds(10 * HOUR),
            &[
                (
                    SubtitleRuleMatch::World("wrld_short".into()),
                    SubtitleKeep::Seconds(HOUR),
                ),
                (
                    SubtitleRuleMatch::User("usr_watched".into()),
                    SubtitleKeep::Seconds(100 * HOUR),
                ),
            ],
        );
        for (world, people, text) in [
            ("wrld_a", &[][..], "default"),
            ("wrld_short", &[][..], "short"),
            ("wrld_short", &[("usr_watched", false)][..], "watched"),
        ] {
            store
                .add_line(&scene(world, people), text, None, 0, &keep)
                .unwrap();
        }
        store.prune(&keep, 2 * HOUR).unwrap();
        assert_eq!(texts(&store), ["watched", "default"]);
        store.prune(&keep, 11 * HOUR).unwrap();
        assert_eq!(texts(&store), ["watched"]);
        store.prune(&keep, 101 * HOUR).unwrap();
        assert!(texts(&store).is_empty());
        assert_eq!(rows(&store, "visits") + rows(&store, "presence"), 0);
    }

    #[test]
    fn a_never_rule_beats_every_other_rule_and_leaves_nothing() {
        let mut store = store();
        let keep = retention(
            SubtitleKeep::Forever,
            &[
                (SubtitleRuleMatch::Friends, SubtitleKeep::Forever),
                (
                    SubtitleRuleMatch::User("usr_private".into()),
                    SubtitleKeep::Never,
                ),
            ],
        );
        let people = [("usr_friend", true), ("usr_private", false)];
        let saved = store
            .add_line(&scene("wrld_a", &people), "secret", None, 0, &keep)
            .unwrap();
        assert_eq!(saved, None);
        assert_eq!(
            rows(&store, "visits") + rows(&store, "lines") + rows(&store, "presence"),
            0
        );
        // The same visit is saved again once they leave.
        assert!(store
            .add_line(&scene("wrld_a", &people[..1]), "fine", None, 1, &keep)
            .unwrap()
            .is_some());
        assert_eq!(texts(&store), ["fine"]);
    }

    #[test]
    fn a_default_of_never_saves_only_what_a_rule_matches() {
        let mut store = store();
        let keep = retention(
            SubtitleKeep::Never,
            &[(SubtitleRuleMatch::Friends, SubtitleKeep::Seconds(HOUR))],
        );
        let strangers = scene("wrld_a", &[("usr_a", false)]);
        assert_eq!(
            store.add_line(&strangers, "no", None, 0, &keep).unwrap(),
            None
        );
        let friends = scene("wrld_a", &[("usr_a", true)]);
        assert!(store
            .add_line(&friends, "yes", None, 0, &keep)
            .unwrap()
            .is_some());
    }

    #[test]
    fn user_rules_cover_only_the_lines_said_while_they_were_there() {
        let mut store = store();
        let all = retention(SubtitleKeep::Forever, &[]);
        let alone = scene("wrld_a", &[]);
        let together = scene("wrld_a", &[("usr_a", false)]);
        store.add_line(&alone, "before", None, 0, &all).unwrap();
        store.add_line(&together, "with", None, 1, &all).unwrap();
        store.add_line(&together, "still", None, 2, &all).unwrap();
        store.add_line(&alone, "after", None, 3, &all).unwrap();
        assert_eq!(rows(&store, "visits"), 1);
        // A rule added later applies to lines that are already saved.
        let private = retention(
            SubtitleKeep::Forever,
            &[(SubtitleRuleMatch::User("usr_a".into()), SubtitleKeep::Never)],
        );
        assert_eq!(store.prune(&private, 4).unwrap(), 2);
        assert_eq!(texts(&store), ["after", "before"]);
        assert_eq!(rows(&store, "presence"), 0);
        assert!(store
            .add_line(&together, "again", None, 5, &all)
            .unwrap()
            .is_some());
    }

    #[test]
    fn group_and_access_rules_match_the_instance() {
        let mut store = store();
        let mut group = scene("wrld_a", &[]);
        group.group_id = "grp_a".into();
        group.access = "group".into();
        let keep = |rule| retention(SubtitleKeep::Never, &[(rule, SubtitleKeep::Forever)]);
        for (rule, saved) in [
            (SubtitleRuleMatch::Groups(vec!["grp_a".into()]), true),
            (SubtitleRuleMatch::Groups(vec!["grp_b".into()]), false),
            (SubtitleRuleMatch::Groups(Vec::new()), false),
            (SubtitleRuleMatch::Access("group".into()), true),
            (SubtitleRuleMatch::Access("public".into()), false),
        ] {
            let line = store
                .add_line(&group, "text", None, 0, &keep(rule))
                .unwrap();
            assert_eq!(line.is_some(), saved);
        }
        // An instance without a group matches no group rule.
        let rule = SubtitleRuleMatch::Groups(vec![String::new()]);
        let line = store
            .add_line(&scene("wrld_a", &[]), "text", None, 0, &keep(rule))
            .unwrap();
        assert_eq!(line, None);
    }

    #[test]
    fn pages_search_and_accounts_stay_apart() {
        let mut store = store();
        let all = retention(SubtitleKeep::Forever, &[]);
        let place = scene("wrld_a", &[("usr_a", false)]);
        for index in 0..3 {
            store
                .add_line(&place, &format!("line {index}"), None, index, &all)
                .unwrap();
        }
        let id = store
            .add_line(&scene("wrld_b", &[]), "100% hallo", None, 9, &all)
            .unwrap()
            .unwrap();
        store.set_translation(id, "hello").unwrap();

        let first = store.page("usr_me", "", None, 3).unwrap();
        assert!(first.has_more);
        assert_eq!(first.visits.len(), 2);
        let next = store
            .page("usr_me", "", Some(first.lines[2].id), 3)
            .unwrap();
        assert!(!next.has_more);
        assert_eq!(next.lines[0].text, "line 0");
        let found = |search| store.page("usr_me", search, None, 9).unwrap().lines.len();
        assert_eq!(found("HELLO"), 1);
        assert_eq!(found("0%"), 1);
        assert_eq!(found("of usr_a"), 3);
        assert_eq!(found("of wrld_b"), 1);

        assert!(store
            .page("usr_other", "", None, 9)
            .unwrap()
            .lines
            .is_empty());
        assert_eq!(store.clear("usr_other").unwrap(), 0);
        assert_eq!(store.delete_line("usr_other", id).unwrap(), 0);
        assert_eq!(store.delete_line("usr_me", id).unwrap(), 1);
        assert_eq!(store.count("usr_me").unwrap(), 3);
        assert_eq!(store.clear("usr_me").unwrap(), 3);
        assert_eq!(store.count("usr_me").unwrap(), 0);
    }

    #[test]
    fn watched_people_and_voices_are_kept_with_the_line() {
        let mut store = store();
        let keep = retention(
            SubtitleKeep::Never,
            &[(SubtitleRuleMatch::Watched, SubtitleKeep::Forever)],
        );
        let mut place = scene("wrld_a", &[("usr_a", false)]);
        let line = store.add_line(&place, "no", None, 0, &keep).unwrap();
        assert_eq!(line, None);
        place.people[0].watched = true;
        store.add_line(&place, "yes", Some(2), 1, &keep).unwrap();
        let page = store.page("usr_me", "", None, 9).unwrap();
        assert_eq!(page.lines.len(), 1);
        assert_eq!(page.lines[0].voice, Some(2));
    }

    #[test]
    fn files_from_before_voices_still_open() {
        let conn = Connection::open_in_memory().unwrap();
        let old = SCHEMA
            .replace(",\n    voice INTEGER", "")
            .replace("    watched INTEGER NOT NULL DEFAULT 0,\n", "");
        assert_ne!(old, SCHEMA);
        conn.execute_batch(&old).unwrap();
        let mut store = SubtitleLogStore::init(conn).unwrap();
        let all = retention(SubtitleKeep::Forever, &[]);
        let place = scene("wrld_a", &[("usr_a", false)]);
        store.add_line(&place, "text", Some(1), 0, &all).unwrap();
        assert_eq!(texts(&store), ["text"]);
    }
}
