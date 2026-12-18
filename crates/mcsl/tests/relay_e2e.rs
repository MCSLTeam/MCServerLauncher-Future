use std::fs;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use mcsl_client::registry::DaemonNode;
use mcsl_client::server::{ClientState, build_router as build_client_router};
use mcsl_daemon::dispatcher::DaemonState;
use mcsl_daemon::server::build_router as build_daemon_router;
use mcsl_protocol::frame::{BinaryFrameKind, DEFAULT_MAX_CHUNK_SIZE, encode_frame};
use mcsl_protocol::rpc::daemon_error_code;
use serde_json::Value;
use tokio::net::TcpListener;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use uuid::Uuid;

async fn rpc_call(
    ws: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    payload: &str,
) -> Value {
    ws.send(Message::Text(payload.into())).await.unwrap();
    let msg = ws.next().await.expect("response frame").unwrap();
    let Message::Text(text) = msg else {
        panic!("expected text JSON-RPC response, got {msg:?}");
    };
    serde_json::from_str(&text).unwrap()
}

#[tokio::test]
async fn client_transparently_relays_rpc_and_binary_frames_to_daemon() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let data_dir = std::env::temp_dir().join(format!("mcsl_e2e_{nanos}"));
    fs::create_dir_all(&data_dir).unwrap();

    let daemon_state = Arc::new(DaemonState::new().with_data_root(&data_dir).unwrap());
    let daemon_id = daemon_state.node_id;
    let daemon_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let daemon_addr = daemon_listener.local_addr().unwrap();
    let daemon_task = tokio::spawn(async move {
        let _ = axum::serve(daemon_listener, build_daemon_router(daemon_state)).await;
    });

    let client_state = Arc::new(ClientState::new());
    client_state.registry.upsert(DaemonNode::new(
        daemon_id,
        "local",
        format!("ws://{daemon_addr}/api/v2"),
    ));
    let client_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client_addr = client_listener.local_addr().unwrap();
    let client_task = tokio::spawn(async move {
        let _ = axum::serve(client_listener, build_client_router(client_state)).await;
    });

    let proxy_url = format!("ws://{client_addr}/proxy/{daemon_id}/api/v2");
    let (mut ws, _resp) = connect_async(&proxy_url).await.expect("connect via proxy");

    // 1. rpc.discover returns all 106 methods
    let discover = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"1","method":"rpc.discover","params":{}}"#,
    )
    .await;
    assert_eq!(discover["result"]["methods"].as_array().unwrap().len(), 106);

    // 2. Ping through proxy
    let ping = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":2,"method":"mcsl.daemon.ping","params":{}}"#,
    )
    .await;
    assert!(ping["result"]["time"].as_i64().unwrap() > 0);

    // 3. Instance create + event replay
    let created = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"3","method":"mcsl.instance.create","params":{"name":"e2e-smp"}}"#,
    )
    .await;
    assert_eq!(created["result"]["instance"]["name"], "e2e-smp");

    let replay = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"4","method":"mcsl.event.replay","params":{"event":"mcsl.event.instance.catalog.changed","after_sequence":0}}"#,
    )
    .await;
    assert_eq!(replay["result"]["events"].as_array().unwrap().len(), 1);
    assert_eq!(replay["result"]["gap_detected"], false);

    // 4. ScopedFs write/read + traversal rejection
    let written = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"5","method":"mcsl.file.write","params":{"path":"eula.txt","content":"eula=true"}}"#,
    )
    .await;
    assert_eq!(written["result"]["bytes_written"], 9);

    let traversal = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"6","method":"mcsl.file.read","params":{"path":"../etc/passwd"}}"#,
    )
    .await;
    assert_eq!(
        traversal["error"]["data"]["daemon_error_code"],
        daemon_error_code::PATH_OUT_OF_BOUNDARY
    );

    // 5. Full chunked upload cycle via 32-byte binary frame + upload.ack through proxy
    let open_resp = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"u1","method":"mcsl.file.upload.open","params":{"path":"uploaded.txt","max_chunk_size":1024}}"#,
    )
    .await;
    let session_id = Uuid::parse_str(open_resp["result"]["session_id"].as_str().unwrap()).unwrap();

    let bin = encode_frame(
        BinaryFrameKind::UploadChunk,
        session_id,
        0,
        b"chunk-payload",
        DEFAULT_MAX_CHUNK_SIZE,
    )
    .unwrap();
    ws.send(Message::Binary(bin.into())).await.unwrap();

    let ack_msg = ws.next().await.expect("upload ack").unwrap();
    let Message::Text(ack_text) = ack_msg else {
        panic!("expected text upload ack, got {ack_msg:?}");
    };
    let ack: Value = serde_json::from_str(&ack_text).unwrap();
    assert_eq!(ack["method"], "mcsl.file.upload.ack");
    assert_eq!(ack["params"]["status"], "accepted");
    assert_eq!(ack["params"]["length"], 13);

    let close_resp = rpc_call(
        &mut ws,
        &format!(
            r#"{{"jsonrpc":"2.0","id":"u2","method":"mcsl.file.upload.close","params":{{"session_id":"{session_id}"}}}}"#
        ),
    )
    .await;
    assert_eq!(close_resp["result"]["committed"], true);
    assert_eq!(close_resp["result"]["bytes_received"], 13);

    let read_uploaded = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"u3","method":"mcsl.file.read","params":{"path":"uploaded.txt"}}"#,
    )
    .await;
    assert_eq!(read_uploaded["result"]["content"], "chunk-payload");

    // Connection remains healthy after binary transfer
    let ping2 = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"7","method":"mcsl.daemon.ping","params":{}}"#,
    )
    .await;
    assert!(ping2["result"]["time"].as_i64().unwrap() > 0);

    let _ = ws.close(None).await;
    daemon_task.abort();
    client_task.abort();
    let _ = fs::remove_dir_all(&data_dir);
}
