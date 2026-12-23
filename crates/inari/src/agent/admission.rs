//! Keys that can open one administrative connection.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use contract::Principal;
use iroh::EndpointId;
use key_registration::{Applicant, Refusal};

const MAX_WAITING: usize = 16;
const LIFETIME: Duration = Duration::from_secs(10);

/// The registered keys that have not connected yet.
///
/// Admission removes the key. An administrator therefore holds no standing
/// access that somebody must remember to revoke.
#[derive(Debug, Default)]
pub(super) struct Admissions(Mutex<HashMap<EndpointId, Waiting>>);

#[derive(Debug)]
struct Waiting {
    principal: Principal,
    expires: Instant,
}

impl Admissions {
    pub(super) fn register(&self, applicant: Applicant, now: Instant) -> Result<(), Refusal> {
        let mut waiting = self.lock();
        waiting.retain(|_, entry| entry.expires > now);
        if waiting.len() >= MAX_WAITING && !waiting.contains_key(&applicant.key) {
            return Err(Refusal::Busy);
        }
        let entry = Waiting { principal: applicant.principal, expires: now + LIFETIME };
        waiting.insert(applicant.key, entry);
        Ok(())
    }

    /// Uses up the registration of `key` and names the account that made it.
    pub(super) fn admit(&self, key: EndpointId, now: Instant) -> Option<Principal> {
        let entry = self.lock().remove(&key)?;
        (entry.expires > now).then_some(entry.principal)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<EndpointId, Waiting>> {
        // Every change is one call on the map, so a panic cannot leave it half done.
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use iroh::SecretKey;

    use super::*;

    fn applicant() -> Applicant {
        Applicant {
            key: SecretKey::generate().public(),
            principal: "uid:0".to_owned().try_into().unwrap(),
        }
    }

    #[test]
    fn a_registration_admits_one_connection() {
        let admissions = Admissions::default();
        let now = Instant::now();
        let applicant = applicant();
        let key = applicant.key;
        admissions
            .register(applicant, now)
            .unwrap();
        assert_eq!(
            admissions
                .admit(key, now)
                .unwrap()
                .as_str(),
            "uid:0"
        );
        assert!(admissions.admit(key, now).is_none());
    }

    #[test]
    fn a_registration_expires() {
        let admissions = Admissions::default();
        let now = Instant::now();
        let applicant = applicant();
        let key = applicant.key;
        admissions
            .register(applicant, now)
            .unwrap();
        assert!(
            admissions
                .admit(key, now + LIFETIME)
                .is_none()
        );
    }

    #[test]
    fn a_full_table_refuses_new_keys_until_one_expires() {
        let admissions = Admissions::default();
        let now = Instant::now();
        for _ in 0..MAX_WAITING {
            admissions
                .register(applicant(), now)
                .unwrap();
        }
        assert_eq!(admissions.register(applicant(), now), Err(Refusal::Busy));
        assert_eq!(admissions.register(applicant(), now + LIFETIME), Ok(()));
    }
}
