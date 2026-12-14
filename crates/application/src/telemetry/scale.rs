const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TelemetryDatabaseScale {
    pub db_bytes: u64,
    pub friend_count: Option<i64>,
}

pub(super) fn db_size_bucket(db_bytes: u64) -> String {
    let bucket = if db_bytes < 64 * MIB {
        "lt64m"
    } else if db_bytes < 256 * MIB {
        "64m_256m"
    } else if db_bytes < 512 * MIB {
        "256m_512m"
    } else if db_bytes < GIB {
        "512m_1g"
    } else if db_bytes < 2 * GIB {
        "1g_2g"
    } else if db_bytes < 4 * GIB {
        "2g_4g"
    } else if db_bytes < 8 * GIB {
        "4g_8g"
    } else {
        "gte8g"
    };
    bucket.to_string()
}

pub(super) fn friend_count_bucket(count: Option<i64>) -> String {
    let Some(count) = count.filter(|count| *count >= 0) else {
        return "unknown".to_string();
    };
    let bucket = if count < 100 {
        "lt100"
    } else if count < 500 {
        "100_500"
    } else if count < 1_000 {
        "500_1k"
    } else if count < 2_000 {
        "1k_2k"
    } else if count < 5_000 {
        "2k_5k"
    } else if count < 10_000 {
        "5k_10k"
    } else {
        "gte10k"
    };
    bucket.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn db_size_buckets_cover_the_documented_user_tiers() {
        assert_eq!(db_size_bucket(0), "lt64m");
        assert_eq!(db_size_bucket(64 * MIB - 1), "lt64m");
        assert_eq!(db_size_bucket(64 * MIB), "64m_256m");
        assert_eq!(db_size_bucket(256 * MIB), "256m_512m");
        assert_eq!(db_size_bucket(287 * MIB), "256m_512m");
        assert_eq!(db_size_bucket(512 * MIB), "512m_1g");
        assert_eq!(db_size_bucket(GIB), "1g_2g");
        assert_eq!(db_size_bucket(3 * GIB), "2g_4g");
        assert_eq!(db_size_bucket(4 * GIB), "4g_8g");
        assert_eq!(db_size_bucket(8 * GIB), "gte8g");
    }

    #[test]
    fn every_bucket_is_a_worker_safe_enum_slug() {
        let buckets = [
            db_size_bucket(0),
            db_size_bucket(u64::MAX),
            db_size_bucket(100 * MIB),
            db_size_bucket(300 * MIB),
            db_size_bucket(700 * MIB),
            friend_count_bucket(None),
            friend_count_bucket(Some(0)),
            friend_count_bucket(Some(750)),
            friend_count_bucket(Some(i64::MAX)),
        ];
        for bucket in buckets {
            assert!(
                !bucket.is_empty()
                    && bucket.len() <= 32
                    && bucket.chars().all(|ch| ch.is_ascii_lowercase()
                        || ch.is_ascii_digit()
                        || ch == '_'
                        || ch == '-'),
                "bucket {bucket} is rejected by the worker enum slug shape"
            );
        }
    }

    #[test]
    fn friend_count_buckets_separate_missing_accounts_from_empty_friend_lists() {
        assert_eq!(friend_count_bucket(None), "unknown");
        assert_eq!(friend_count_bucket(Some(-1)), "unknown");
        assert_eq!(friend_count_bucket(Some(0)), "lt100");
        assert_eq!(friend_count_bucket(Some(186)), "100_500");
        assert_eq!(friend_count_bucket(Some(500)), "500_1k");
        assert_eq!(friend_count_bucket(Some(1_999)), "1k_2k");
        assert_eq!(friend_count_bucket(Some(2_000)), "2k_5k");
        assert_eq!(friend_count_bucket(Some(5_000)), "5k_10k");
        assert_eq!(friend_count_bucket(Some(20_000)), "gte10k");
    }
}
