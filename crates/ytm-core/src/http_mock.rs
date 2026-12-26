use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::Value;

use crate::error::CoreError;
use crate::traits::HttpTransport;

/// Recorded outbound request captured by [`MockTransport`].
#[derive(Debug, Clone)]
pub struct RecordedRequest {
    pub endpoint: String,
    pub body: Value,
    pub headers: Vec<(String, String)>,
}

/// Deterministic queue-backed mock transport for unit and integration tests.
#[derive(Debug, Clone, Default)]
pub struct MockTransport {
    responses: Arc<Mutex<VecDeque<Result<Value, CoreError>>>>,
    recorded: Arc<Mutex<Vec<RecordedRequest>>>,
}

impl MockTransport {
    #[must_use]
    pub fn with_responses(responses: Vec<Result<Value, CoreError>>) -> Self {
        Self {
            responses: Arc::new(Mutex::new(VecDeque::from(responses))),
            recorded: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Push an extra mock response onto the FIFO queue.
    pub fn push_ok(&self, val: Value) {
        self.responses.lock().expect("mock lock").push_back(Ok(val));
    }

    /// Return all recorded POST requests in invocation order.
    #[must_use]
    pub fn recorded_requests(&self) -> Vec<RecordedRequest> {
        self.recorded.lock().expect("mock lock").clone()
    }
}

#[async_trait]
impl HttpTransport for MockTransport {
    async fn post_json(
        &self,
        endpoint: &str,
        body: &Value,
        headers: &[(String, String)],
    ) -> Result<Value, CoreError> {
        self.recorded
            .lock()
            .expect("mock lock")
            .push(RecordedRequest {
                endpoint: endpoint.to_string(),
                body: body.clone(),
                headers: headers.to_vec(),
            });

        self.responses
            .lock()
            .expect("mock lock")
            .pop_front()
            .unwrap_or_else(|| {
                Err(CoreError::HttpError(format!(
                    "MockTransport queue exhausted on '{endpoint}'"
                )))
            })
    }

    async fn get_text(
        &self,
        url: &str,
        _headers: &[(String, String)],
    ) -> Result<String, CoreError> {
        Err(CoreError::HttpError(format!(
            "MockTransport does not support GET '{url}'"
        )))
    }
}
