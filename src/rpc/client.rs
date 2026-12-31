use crate::{AppState, APP_VERSION};
use serde_json::json;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::protocol::Message;
use std::time::Duration;

pub async fn authenticate(ws_tx: mpsc::Sender<Message>, state: AppState, _client_id: String) {
    let mut last_log_state = 0; // 0 = init, 1 = wait uid, 2 = wait code
    let mut settings_rx = state.read().await.overlay_tx.subscribe();

    loop {
        if state.read().await.is_shutting_down { break; }

        let (uid, code, token) = {
            let s = state.read().await;
            if s.settings.is_none() { return; }
            let st = s.settings.as_ref().unwrap();
            (st.user_id.clone().unwrap_or_default(), st.code.clone().unwrap_or_default(), st.session_token.clone())
        };

        if uid.is_empty() {
            state.write().await.ws_status = "Waiting for pairing".to_string();
            if last_log_state != 1 {
                info!("[Auth] Waiting for User ID. Required for server security.");
                last_log_state = 1;
            }
            tokio::select! {
                _ = settings_rx.recv() => {},
                _ = tokio::time::sleep(Duration::from_millis(250)) => {},
            }
            continue;
        }

        if code.len() == 6 {
            state.write().await.ws_status = "Authenticating...".to_string();
            let auth_msg = json!({ "type": "authenticate", "userId": uid, "code": code, "clientType": "desktop", "version": APP_VERSION });
            if ws_tx.send(Message::Text(auth_msg.to_string())).await.is_err() { break; }
            info!("[Auth] Authenticating with Pairing Code. Linking to Discord User: {}", uid);
            break;
        }

        if let Some(t) = token {
            if !t.is_empty() {
                state.write().await.ws_status = "Authenticating...".to_string();
                let auth_msg = json!({ "type": "authenticate", "userId": uid, "token": t, "clientType": "desktop", "version": APP_VERSION });
                if ws_tx.send(Message::Text(auth_msg.to_string())).await.is_err() { break; }
                info!("[Auth] Authenticating with secure Session Token...");
                break;
            }
        }

        state.write().await.ws_status = "Waiting for pairing".to_string();
        if last_log_state != 2 {
            info!("[Auth] Waiting for valid 6-digit Pairing Code...");
            last_log_state = 2;
        }
        tokio::select! {
            _ = settings_rx.recv() => {},
            _ = tokio::time::sleep(Duration::from_millis(250)) => {},
        }
    }
}
