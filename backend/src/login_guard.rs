use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use deadpool_redis::redis::AsyncCommands;
use deadpool_redis::Pool;
use sqlx::PgPool;

use crate::error::ApiError;

/// Set with LOGIN_MAX_FAILURES_PER_IP, LOGIN_MAX_FAILURES_PER_ACCOUNT and
/// LOGIN_LOCKOUT_MINUTES. The account limit caps guessing from many addresses.
/// It doesn't apply to IPs the account already signed in from, so strangers
/// can't lock the owner out.
#[derive(Debug, Clone, Copy)]
pub struct LoginLimits {
    pub per_ip: i64,
    pub per_account: i64,
    pub lockout_minutes: i64,
}

/// The part of an address the limits count. An IPv6 connection gets a whole
/// /64 block, so counting single addresses would let someone switch address on
/// every attempt; the block counts as one. IPv4 stays as it is.
pub fn limit_address(ip: &str) -> String {
    match ip.trim().parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.to_string(),
            None => {
                let s = v6.segments();
                format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
            }
        },
        Ok(std::net::IpAddr::V4(v4)) => v4.to_string(),
        Err(_) => ip.trim().to_lowercase(),
    }
}

fn ip_key(ip: &str) -> String {
    format!("login:fail:ip:{}", limit_address(ip))
}

/// Failures count per account, so signing in with the username or the email
/// address adds up. Logins that match no account count per typed name.
pub fn account_key(user_id: Option<i64>, login: &str) -> String {
    match user_id {
        Some(id) => format!("login:fail:account:user:{id}"),
        None => format!("login:fail:account:name:{login}"),
    }
}

/// The counters that apply to this attempt. The account counter is left out for
/// an IP the account already signed in from.
fn limits(config: &LoginLimits, ip: &str, account: Option<&str>) -> Vec<(String, i64)> {
    let mut list = vec![(ip_key(ip), config.per_ip)];
    if let Some(account) = account {
        list.push((account.to_string(), config.per_account));
    }
    list
}

/// The visitor's IP as passed on by the frontend. Without the header every
/// request shares the "unknown" bucket.
pub fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

fn blocked_error(seconds: i64, what: &str) -> ApiError {
    let minutes = ((seconds + 59) / 60).max(1);
    let unit = if minutes == 1 { "minute" } else { "minutes" };
    ApiError::TooManyRequests(format!("Too many {what}. Try again in {minutes} {unit}."))
}

/// Counters kept in memory while Redis can't be reached, so the limits keep
/// working instead of letting every attempt through. They are per backend
/// process and start empty after a restart.
static MEMORY: Mutex<Option<HashMap<String, (i64, Instant)>>> = Mutex::new(None);

fn memory_bump(key: &str, seconds: i64) -> (i64, i64) {
    let now = Instant::now();
    let Ok(mut guard) = MEMORY.lock() else {
        return (0, 0);
    };
    let counters = guard.get_or_insert_with(HashMap::new);
    counters.retain(|_, (_, until)| *until > now);
    let entry = counters
        .entry(key.to_string())
        .or_insert((0, now + Duration::from_secs(seconds.max(1) as u64)));
    entry.0 += 1;
    (
        entry.0,
        entry.1.saturating_duration_since(now).as_secs() as i64,
    )
}

fn memory_get(key: &str) -> (i64, i64) {
    let now = Instant::now();
    let Ok(guard) = MEMORY.lock() else {
        return (0, 0);
    };
    match guard.as_ref().and_then(|counters| counters.get(key)) {
        Some((count, until)) if *until > now => (
            *count,
            until.saturating_duration_since(now).as_secs() as i64,
        ),
        _ => (0, 0),
    }
}

fn memory_give_back(key: &str) {
    if let Ok(mut guard) = MEMORY.lock() {
        if let Some((count, _)) = guard.as_mut().and_then(|counters| counters.get_mut(key)) {
            if *count > 0 {
                *count -= 1;
            }
        }
    }
}

/// Adds one to a counter and gives a new counter its lifetime in the same
/// round trip, so a counter can never be left without an expiry.
async fn bump(
    conn: &mut deadpool_redis::Connection,
    key: &str,
    seconds: i64,
) -> anyhow::Result<i64> {
    let (count,): (i64,) = deadpool_redis::redis::pipe()
        .atomic()
        .cmd("SET")
        .arg(key)
        .arg(0)
        .arg("EX")
        .arg(seconds)
        .arg("NX")
        .ignore()
        .incr(key, 1)
        .query_async(&mut **conn)
        .await?;
    Ok(count)
}

/// Gives back one attempt, never going below zero.
async fn give_back(redis: &Pool, key: &str) {
    let result: anyhow::Result<()> = async {
        let mut conn = redis.get().await?;
        let count: Option<i64> = conn.get(key).await?;
        if count.unwrap_or(0) > 0 {
            conn.decr::<_, _, ()>(key, 1).await?;
        }
        Ok(())
    }
    .await;
    if let Err(e) = result {
        tracing::warn!("Could not give back a sign-in attempt in Redis: {e}");
        memory_give_back(key);
    }
}

/// Counts a sign-in attempt before the password is checked, so many attempts
/// sent at once can't all get past the limit. Returns whether this attempt
/// reached a limit, so the caller can log the block once. If Redis is
/// unreachable, the counters in memory take over.
pub async fn reserve(
    redis: &Pool,
    config: &LoginLimits,
    ip: &str,
    account: Option<&str>,
) -> Result<bool, ApiError> {
    let result: anyhow::Result<(Option<i64>, bool)> = async {
        let mut conn = redis.get().await?;
        let mut over: Option<i64> = None;
        let mut reached = false;
        // The IP comes first. Once it is blocked the attempt stops there, so
        // one address can't push an account over its own limit.
        for (key, max) in limits(config, ip, account) {
            let count = bump(&mut conn, &key, config.lockout_minutes * 60).await?;
            if count > max {
                let ttl: i64 = conn.ttl(&key).await?;
                over = Some(ttl.max(1));
                break;
            } else if count == max {
                reached = true;
            }
        }
        Ok((over, reached))
    }
    .await;
    let (over, reached) = match result {
        Ok(counted) => counted,
        Err(e) => {
            tracing::warn!("Redis unavailable, counting sign-in attempts in memory: {e}");
            let mut over: Option<i64> = None;
            let mut reached = false;
            for (key, max) in limits(config, ip, account) {
                let (count, ttl) = memory_bump(&key, config.lockout_minutes * 60);
                if count > max {
                    over = Some(ttl.max(1));
                    break;
                } else if count == max {
                    reached = true;
                }
            }
            (over, reached)
        }
    };
    match over {
        Some(seconds) => Err(blocked_error(seconds, "failed sign-in attempts")),
        None => Ok(reached),
    }
}

/// After a correct password the reserved IP attempt is given back.
pub async fn release_ip(redis: &Pool, ip: &str) {
    give_back(redis, &ip_key(ip)).await;
}

/// A counter for one account that only someone already past the password
/// (or signed in) can add to: wrong second-factor codes and wrong current
/// passwords. A correct password does not reset it.
pub async fn hit_user_limit(
    redis: &Pool,
    key: &str,
    max: i64,
    seconds: i64,
    what: &str,
) -> Result<(), ApiError> {
    let result: anyhow::Result<Option<i64>> = async {
        let mut conn = redis.get().await?;
        let count = bump(&mut conn, key, seconds).await?;
        if count > max {
            let ttl: i64 = conn.ttl(key).await?;
            return Ok(Some(ttl.max(1)));
        }
        Ok(None)
    }
    .await;
    let blocked = match result {
        Ok(blocked) => blocked,
        Err(e) => {
            tracing::warn!("Redis unavailable, counting attempts in memory: {e}");
            let (count, ttl) = memory_bump(key, seconds);
            if count > max {
                Some(ttl.max(1))
            } else {
                None
            }
        }
    };
    match blocked {
        Some(seconds) => Err(blocked_error(seconds, what)),
        None => Ok(()),
    }
}

/// Undoes one hit_user_limit after the attempt turned out right.
pub async fn release_user_limit(redis: &Pool, key: &str) {
    give_back(redis, key).await;
}

/// Wrong current passwords per account before a short block.
const MAX_PASSWORD_CHECKS: i64 = 10;

/// Checks the current password for a change on the account, counting wrong
/// ones, so a stolen session can't be used to guess the password.
pub async fn verify_current_password(
    redis: &Pool,
    config: &LoginLimits,
    user_id: i64,
    password: String,
    hash: String,
) -> Result<(), ApiError> {
    let key = format!("password:fail:user:{user_id}");
    hit_user_limit(
        redis,
        &key,
        MAX_PASSWORD_CHECKS,
        config.lockout_minutes * 60,
        "wrong passwords",
    )
    .await?;
    if !crate::auth::verify_password(password, hash).await {
        return Err(ApiError::BadRequest(
            "Your current password is not correct".into(),
        ));
    }
    release_user_limit(redis, &key).await;
    Ok(())
}

/// Refuses the attempt while this IP or account has too many recent failures.
/// If Redis is unreachable, the counters in memory are used.
pub async fn check(
    redis: &Pool,
    config: &LoginLimits,
    ip: &str,
    account: Option<&str>,
) -> Result<(), ApiError> {
    let blocked = match blocked_seconds(redis, config, ip, account).await {
        Ok(seconds) => seconds,
        Err(e) => {
            tracing::warn!("Redis unavailable, checking sign-in limits in memory: {e}");
            let mut longest: Option<i64> = None;
            for (key, max) in limits(config, ip, account) {
                let (count, ttl) = memory_get(&key);
                if count >= max {
                    longest = Some(longest.unwrap_or(0).max(ttl.max(1)));
                }
            }
            longest
        }
    };
    if let Some(seconds) = blocked {
        return Err(blocked_error(seconds, "failed sign-in attempts"));
    }
    Ok(())
}

async fn blocked_seconds(
    redis: &Pool,
    config: &LoginLimits,
    ip: &str,
    account: Option<&str>,
) -> anyhow::Result<Option<i64>> {
    let mut conn = redis.get().await?;
    let mut longest: Option<i64> = None;
    for (key, max) in limits(config, ip, account) {
        let count: Option<i64> = conn.get(&key).await?;
        if count.unwrap_or(0) >= max {
            let ttl: i64 = conn.ttl(&key).await?;
            longest = Some(longest.unwrap_or(0).max(ttl.max(1)));
        }
    }
    Ok(longest)
}

/// Counts a failed attempt. Returns true when this failure hit a limit, so the
/// caller can log the lockout once.
pub async fn record_failure(
    redis: &Pool,
    config: &LoginLimits,
    ip: &str,
    account: Option<&str>,
) -> bool {
    match count_failure(redis, config, ip, account).await {
        Ok(reached) => reached,
        Err(e) => {
            tracing::warn!("Could not count a failed sign-in: {e}");
            false
        }
    }
}

async fn count_failure(
    redis: &Pool,
    config: &LoginLimits,
    ip: &str,
    account: Option<&str>,
) -> anyhow::Result<bool> {
    let mut conn = redis.get().await?;
    let mut reached = false;
    for (key, max) in limits(config, ip, account) {
        let count = bump(&mut conn, &key, config.lockout_minutes * 60).await?;
        if count == max {
            reached = true;
        }
    }
    Ok(reached)
}

/// A successful sign-in resets the account counter. The IP counter stays, so
/// signing in to your own account can't be used to keep guessing another.
pub async fn clear_account(redis: &Pool, account: &str) {
    let result: anyhow::Result<()> = async {
        let mut conn = redis.get().await?;
        conn.del::<_, ()>(account).await?;
        Ok(())
    }
    .await;
    if let Err(e) = result {
        tracing::warn!("Could not reset failed sign-ins: {e}");
    }
}

/// Lifts every block for a username, email address or IP. Returns how many
/// counters were removed.
pub async fn unblock(db: &PgPool, redis: &Pool, input: &str) -> anyhow::Result<usize> {
    let input = input.trim().to_lowercase();
    let user: Option<(i64,)> =
        sqlx::query_as("SELECT id FROM users WHERE username = $1 OR lower(email) = $1")
            .bind(&input)
            .fetch_optional(db)
            .await?;

    let mut keys = vec![ip_key(&input), account_key(None, &input)];
    if let Some((id,)) = user {
        keys.push(account_key(Some(id), &input));
    }

    let mut conn = redis.get().await?;
    let removed: usize = conn.del(&keys).await?;
    Ok(removed)
}

/// Removes every failed sign-in counter, for accounts and addresses alike.
pub async fn unblock_all(redis: &Pool) -> anyhow::Result<usize> {
    let mut removed = 0;
    for pattern in ["login:fail:*", "password:fail:*", "twofactor:fail:*"] {
        removed += crate::db::delete_matching(redis, pattern).await?;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::{limit_address, memory_bump, memory_get, memory_give_back};

    #[test]
    fn counts_in_memory_without_redis() {
        let key = "test:memory:counter";
        assert_eq!(memory_bump(key, 60).0, 1);
        assert_eq!(memory_bump(key, 60).0, 2);
        memory_give_back(key);
        assert_eq!(memory_get(key).0, 1);
        assert!(memory_get(key).1 > 0);
    }

    #[test]
    fn ipv6_counts_per_64_block() {
        assert_eq!(
            limit_address("2a02:a442:262e:0:59c:d8d:4683:f1ba"),
            "2a02:a442:262e:0::/64"
        );
        assert_eq!(
            limit_address("2a02:a442:262e:0:ffff:1:2:3"),
            "2a02:a442:262e:0::/64"
        );
        assert_ne!(
            limit_address("2a02:a442:262e:1::1"),
            limit_address("2a02:a442:262e:0::1")
        );
    }

    #[test]
    fn ipv4_and_mapped_stay_whole() {
        assert_eq!(limit_address("178.230.109.111"), "178.230.109.111");
        assert_eq!(limit_address("::ffff:178.230.109.111"), "178.230.109.111");
        assert_eq!(limit_address("unknown"), "unknown");
    }
}
