use std::time::Duration;

use kaeso_store::valkey::Valkey;

use crate::state::AppState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outage {
    Allow,
    Refuse,
}

#[derive(Clone, Copy, Debug)]
pub struct Throttle {
    pub name: &'static str,
    pub limit: u32,
    pub window: Duration,
    pub on_outage: Outage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Limited { retry_after: u64 },
    Unavailable,
}

pub const SIGN_IN_PER_IP: Throttle = Throttle {
    name: "signin_ip",
    limit: 50,
    window: Duration::from_secs(15 * 60),
    on_outage: Outage::Refuse,
};
pub const FAILURES_PER_ACCOUNT_AND_IP: Throttle = Throttle {
    name: "signin_account_ip",
    limit: 10,
    window: Duration::from_secs(15 * 60),
    on_outage: Outage::Refuse,
};
pub const FAILURES_PER_ACCOUNT: Throttle = Throttle {
    name: "signin_account",
    limit: 100,
    window: Duration::from_secs(15 * 60),
    on_outage: Outage::Refuse,
};
pub const EMAILS_PER_ADDRESS: Throttle = Throttle {
    name: "email",
    limit: 5,
    window: Duration::from_secs(60 * 60),
    on_outage: Outage::Allow,
};
// Invitations count apart from the sign-in emails above, so a burst of invitations never keeps
// the invited person from getting a sign-in link.
pub const INVITES_PER_ADDRESS: Throttle = Throttle {
    name: "invite",
    limit: 5,
    window: Duration::from_secs(60 * 60),
    on_outage: Outage::Allow,
};
pub const EMAILS_PER_IP: Throttle = Throttle {
    name: "email_ip",
    limit: 30,
    window: Duration::from_secs(60 * 60),
    on_outage: Outage::Allow,
};
pub const TOKENS_PER_IP: Throttle = Throttle {
    name: "token_ip",
    limit: 20,
    window: Duration::from_secs(15 * 60),
    on_outage: Outage::Allow,
};

// Feedback goes out to the release server under this install's key: these keep one person, or
// the whole install, from spending the install's share there.
pub const FEEDBACK_PER_USER: Throttle = Throttle {
    name: "feedback_user",
    limit: 5,
    window: Duration::from_secs(60 * 60),
    on_outage: Outage::Allow,
};
pub const FEEDBACK_PER_INSTANCE: Throttle = Throttle {
    name: "feedback_instance",
    limit: 30,
    window: Duration::from_secs(24 * 60 * 60),
    on_outage: Outage::Allow,
};

pub const APP_HANDOFFS_PER_USER: Throttle = Throttle {
    name: "app_handoff_user",
    limit: 10,
    window: Duration::from_secs(15 * 60),
    on_outage: Outage::Refuse,
};

// A user code has eight letters of twenty; this keeps guessing someone else's out of reach.
pub const DEVICE_CODES_PER_USER: Throttle = Throttle {
    name: "device_code_user",
    limit: 10,
    window: Duration::from_secs(15 * 60),
    on_outage: Outage::Refuse,
};

pub const METHODS_PER_IP: Throttle = Throttle {
    name: "methods_ip",
    limit: 150,
    window: Duration::from_secs(15 * 60),
    on_outage: Outage::Allow,
};

pub const AGENT_REGISTRATIONS_PER_IP: Throttle = Throttle {
    name: "agent_register_ip",
    limit: 20,
    window: Duration::from_secs(60 * 60),
    on_outage: Outage::Allow,
};
pub const AGENT_SIGN_INS_PER_IP: Throttle = Throttle {
    name: "agent_authorize_ip",
    limit: 30,
    window: Duration::from_secs(15 * 60),
    on_outage: Outage::Allow,
};
// Every agent refreshes its access token each hour, and agents behind one address share this.
pub const AGENT_TOKENS_PER_IP: Throttle = Throttle {
    name: "agent_token_ip",
    limit: 120,
    window: Duration::from_secs(15 * 60),
    on_outage: Outage::Allow,
};
// A device asks every five seconds for the 15 minutes its sign-in lasts (RFC 8628 section 3.5),
// 180 times; this leaves room for a few devices behind one address.
pub const DEVICE_POLLS_PER_IP: Throttle = Throttle {
    name: "device_poll_ip",
    limit: 900,
    window: Duration::from_secs(15 * 60),
    on_outage: Outage::Allow,
};
pub const AGENT_REVOCATIONS_PER_IP: Throttle = Throttle {
    name: "agent_revoke_ip",
    limit: 30,
    window: Duration::from_secs(15 * 60),
    on_outage: Outage::Allow,
};

fn key(valkey: &Valkey, t: Throttle, subject: &str) -> String {
    valkey.key(&format!("thr:{}:{}", t.name, subject.to_lowercase()))
}

fn outage(t: Throttle, e: &redis::RedisError) -> Result<(), Refusal> {
    metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "throttle").increment(1);
    match t.on_outage {
        Outage::Allow => {
            tracing::warn!(error = %e, throttle = t.name, "Valkey is unreachable; throttle not applied");
            Ok(())
        }
        Outage::Refuse => {
            tracing::warn!(error = %e, throttle = t.name, "Valkey is unreachable; attempts refused until it is back");
            Err(Refusal::Unavailable)
        }
    }
}

pub async fn hit(state: &AppState, t: Throttle, subject: &str) -> Result<(), Refusal> {
    hit_on(&state.valkey, t, subject).await
}

pub(super) async fn hit_on(valkey: &Valkey, t: Throttle, subject: &str) -> Result<(), Refusal> {
    let key = key(valkey, t, subject);
    let window = t.window.as_secs().max(1);
    let mut conn = valkey.conn();
    let result: Result<(i64, i64), _> = redis::pipe()
        .atomic()
        .cmd("SET")
        .arg(&key)
        .arg(0)
        .arg("EX")
        .arg(window)
        .arg("NX")
        .ignore()
        .cmd("INCR")
        .arg(&key)
        .cmd("TTL")
        .arg(&key)
        .query_async(&mut conn)
        .await;
    match result {
        Ok((count, ttl)) if count > i64::from(t.limit) => Err(Refusal::Limited {
            retry_after: u64::try_from(ttl.max(1)).unwrap_or(window),
        }),
        Ok(_) => Ok(()),
        Err(e) => outage(t, &e),
    }
}

pub async fn release(state: &AppState, t: Throttle, subject: &str) {
    let key = key(&state.valkey, t, subject);
    let mut conn = state.valkey.conn();
    let result: Result<i64, _> = redis::Script::new(
        "if redis.call('EXISTS', KEYS[1]) == 1 and tonumber(redis.call('GET', KEYS[1])) > 0 then return redis.call('DECR', KEYS[1]) end return 0",
    )
    .key(&key)
    .invoke_async(&mut conn)
    .await;
    if let Err(e) = result {
        tracing::warn!(error = %e, throttle = t.name, "a counted attempt was not released");
    }
}

pub async fn clear(state: &AppState, t: Throttle, subject: &str) {
    let key = key(&state.valkey, t, subject);
    let mut conn = state.valkey.conn();
    let _: Result<i64, _> = redis::cmd("DEL").arg(key).query_async(&mut conn).await;
}

/// How long to wait, for a message: the largest unit that fits, rounded up so the wait never
/// reads shorter than `Retry-After`: "1 second", "45 seconds", "2 minutes", "3 hours".
pub fn wait(secs: u64) -> String {
    let (n, unit) = match secs {
        0..60 => (secs.max(1), "second"),
        60..3600 => (secs.div_ceil(60), "minute"),
        _ => (secs.div_ceil(3600), "hour"),
    };
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod wait_tests {
    use super::wait;

    #[test]
    fn says_the_wait_in_the_largest_unit_that_fits_rounded_up() {
        assert_eq!(wait(0), "1 second");
        assert_eq!(wait(1), "1 second");
        assert_eq!(wait(3), "3 seconds");
        assert_eq!(wait(59), "59 seconds");
        assert_eq!(wait(60), "1 minute");
        assert_eq!(wait(61), "2 minutes");
        assert_eq!(wait(900), "15 minutes");
        assert_eq!(wait(3599), "60 minutes");
        assert_eq!(wait(3600), "1 hour");
        assert_eq!(wait(50_000), "14 hours");
    }
}
