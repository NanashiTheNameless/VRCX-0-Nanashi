use std::collections::HashMap;
use std::future::Future;
use std::sync::Mutex;
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::Instant;
use vrcx_0_application_core::{Error, Result};

#[derive(Default)]
pub(super) struct AvatarSearchRequests {
    entries: Mutex<HashMap<String, (Instant, watch::Sender<bool>)>>,
}

impl AvatarSearchRequests {
    fn subscribe(&self, id: &str, canceled: bool) -> Result<watch::Receiver<bool>> {
        if id.is_empty() || id.len() > 128 {
            return Err(Error::Custom(
                "Invalid avatar search cancellation ID.".into(),
            ));
        }
        let mut entries = self.entries.lock().map_err(|_| {
            Error::Custom("Avatar search cancellation state is unavailable.".into())
        })?;
        entries.retain(|_, (expires, _)| *expires > Instant::now());
        if !entries.contains_key(id) && entries.len() >= 128 {
            return Err(Error::Custom("Too many pending avatar searches.".into()));
        }
        let (_, sender) = entries.entry(id.to_string()).or_insert_with(|| {
            (
                Instant::now() + Duration::from_secs(60),
                watch::channel(false).0,
            )
        });
        if canceled {
            sender.send_replace(true);
        }
        Ok(sender.subscribe())
    }

    pub(super) fn cancel(&self, id: &str) -> Result<()> {
        self.subscribe(id, true).map(|_| ())
    }

    pub(super) async fn run<T>(
        &self,
        id: Option<String>,
        operation: impl Future<Output = Result<T>>,
    ) -> Result<T> {
        let mut canceled = id
            .as_deref()
            .map(|id| self.subscribe(id, false))
            .transpose()?;
        let result = tokio::time::timeout(Duration::from_secs(45), async {
            if canceled.as_ref().is_some_and(|receiver| *receiver.borrow()) {
                return Err(Error::Custom("Avatar search canceled.".into()));
            }
            tokio::select! {
                biased;
                _ = async {
                    if let Some(receiver) = &mut canceled {
                        let _ = receiver.changed().await;
                    } else {
                        std::future::pending::<()>().await;
                    }
                } => Err(Error::Custom("Avatar search canceled.".into())),
                result = operation => result,
            }
        })
        .await
        .unwrap_or_else(|_| Err(Error::Custom("Avatar search timed out.".into())));
        if let Some(id) = id {
            if let Ok(mut entries) = self.entries.lock() {
                entries.remove(&id);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    #[tokio::test]
    async fn cancellation_before_registration_never_polls_the_network_operation() {
        let requests = AvatarSearchRequests::default();
        requests.cancel("canceled-before-start").unwrap();
        let called = AtomicBool::new(false);
        let result = requests
            .run(Some("canceled-before-start".into()), async {
                called.store(true, Ordering::SeqCst);
                Ok(())
            })
            .await;
        assert!(result.unwrap_err().to_string().contains("canceled"));
        assert!(!called.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn cancellation_drops_a_pending_operation_and_preserves_other_requests() {
        let requests = AvatarSearchRequests::default();
        let mut operation =
            Box::pin(requests.run(Some("pending".into()), std::future::pending::<Result<()>>()));
        assert!(
            tokio::time::timeout(Duration::from_millis(1), &mut operation)
                .await
                .is_err()
        );
        requests.cancel("pending").unwrap();
        assert!(operation
            .await
            .unwrap_err()
            .to_string()
            .contains("canceled"));
        assert_eq!(
            requests
                .run(Some("other".into()), async { Ok(42) })
                .await
                .unwrap(),
            42
        );
    }
}
