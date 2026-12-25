use crate::errors::AppError;
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use tauri::State;

const MAX_MESSAGE_CHARS: usize = 200;

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EchoRequest {
    pub message: String,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EchoResponse {
    pub message: String,
    pub app_name: String,
}

fn validate_request(request: &EchoRequest) -> Result<(), AppError> {
    if request.message.trim().is_empty() {
        return Err(AppError::invalid_input("Message must not be empty."));
    }

    if request.message.chars().count() > MAX_MESSAGE_CHARS {
        return Err(AppError::invalid_input(
            "Message must be 200 characters or fewer.",
        ));
    }

    Ok(())
}

#[tauri::command]
pub fn example_echo(
    request: EchoRequest,
    _state: State<'_, AppState>,
) -> Result<EchoResponse, AppError> {
    validate_request(&request)?;

    Ok(EchoResponse {
        message: request.message,
        app_name: "Glance".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::{EchoRequest, EchoResponse, MAX_MESSAGE_CHARS, validate_request};
    use crate::errors::AppErrorCode;
    use serde_json::json;

    #[test]
    fn dto_uses_camel_case() {
        let request: EchoRequest = serde_json::from_value(json!({ "message": "hello" })).unwrap();
        assert_eq!(request.message, "hello");

        let response = EchoResponse {
            message: "hello".to_string(),
            app_name: "Glance".to_string(),
        };
        assert_eq!(
            serde_json::to_value(response).unwrap(),
            json!({ "message": "hello", "appName": "Glance" })
        );
    }

    #[test]
    fn valid_message_passes_validation() {
        assert!(
            validate_request(&EchoRequest {
                message: "hello".to_string()
            })
            .is_ok()
        );

        let boundary_message = "a".repeat(MAX_MESSAGE_CHARS);
        assert!(
            validate_request(&EchoRequest {
                message: boundary_message
            })
            .is_ok()
        );
    }

    #[test]
    fn empty_message_is_rejected() {
        let error = validate_request(&EchoRequest {
            message: "   ".to_string(),
        })
        .unwrap_err();

        assert_eq!(error.code, AppErrorCode::InvalidInput);
        assert_eq!(error.message, "Message must not be empty.");
    }

    #[test]
    fn over_limit_message_is_rejected() {
        let error = validate_request(&EchoRequest {
            message: "a".repeat(MAX_MESSAGE_CHARS + 1),
        })
        .unwrap_err();

        assert_eq!(error.code, AppErrorCode::InvalidInput);
        assert_eq!(error.message, "Message must be 200 characters or fewer.");
    }
}
