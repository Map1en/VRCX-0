use super::helpers::{access_bucket_sql, normalize_access_bucket};
use vrcx_0_core::location::parse_location;

const WORLD: &str = "wrld_00000000-0000-4000-8000-000000000001";
const USER: &str = "usr_00000000-0000-4000-8000-000000000002";
const GROUP: &str = "grp_00000000-0000-4000-8000-000000000003";

#[test]
fn sql_access_bucket_matches_the_parsed_access_type_on_well_formed_tags() {
    let instances = [
        "12345".to_string(),
        "12345~region(jp)".to_string(),
        format!("12345~hidden({USER})~region(eu)"),
        format!("12345~friends({USER})~region(us)"),
        format!("12345~private({USER})~region(use)~nonce(n)"),
        format!("12345~private({USER})~canRequestInvite~region(use)"),
        format!("12345~group({GROUP})~groupAccessType(public)~region(jp)"),
        format!("12345~group({GROUP})~groupAccessType(plus)~region(jp)"),
        format!("12345~group({GROUP})~groupAccessType(members)~region(jp)~strict~ageGate"),
        format!("12345~group({GROUP})~region(jp)"),
    ];
    let mut tags: Vec<String> = instances
        .iter()
        .map(|instance| format!("{WORLD}:{instance}"))
        .collect();
    tags.extend(
        [
            "offline",
            "offline:offline",
            "private",
            "private:private",
            "traveling",
            "traveling:traveling",
            WORLD,
        ]
        .map(str::to_string),
    );

    let connection = rusqlite::Connection::open_in_memory().expect("open in-memory database");
    let sql = format!(
        "SELECT {} FROM (SELECT ?1 AS location)",
        access_bucket_sql("location")
    );
    for tag in tags {
        let from_sql: String = connection
            .query_row(&sql, [&tag], |row| row.get(0))
            .expect("evaluate access bucket SQL");
        let from_parser = normalize_access_bucket(&parse_location(&tag).access_type);
        assert_eq!(from_sql, from_parser, "{tag}");
    }
}
