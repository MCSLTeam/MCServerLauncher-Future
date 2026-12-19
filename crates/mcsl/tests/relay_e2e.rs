use std::fs;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use mcsl_client::registry::DaemonNode;
use mcsl_client::server::{ClientState, build_router as build_client_router};
use mcsl_daemon::dispatcher::DaemonState;
use mcsl_daemon::server::build_router as build_daemon_router;
use mcsl_protocol::frame::{BinaryFrameKind, DEFAULT_MAX_CHUNK_SIZE, decode_frame, encode_frame};
use mcsl_protocol::rpc::{daemon_error_code, error_code};
use serde_json::Value;
use tokio::net::TcpListener;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use uuid::Uuid;

async fn rpc_call_with_events(
    ws: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    payload: &str,
    pushed: &mut Vec<Value>,
) -> Value {
    let req: Value = serde_json::from_str(payload).unwrap();
    let expected_id = req.get("id").cloned();
    ws.send(Message::Text(payload.into())).await.unwrap();
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("timed out waiting for response frame")
            .expect("response frame")
            .unwrap();
        let Message::Text(text) = msg else {
            panic!("expected text JSON-RPC frame, got {msg:?}");
        };
        let val: Value = serde_json::from_str(&text).unwrap();
        if val.get("id").is_some() && val.get("id") == expected_id.as_ref() {
            return val;
        }
        pushed.push(val);
    }
}

async fn rpc_call(
    ws: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    payload: &str,
) -> Value {
    let mut ignored = Vec::new();
    rpc_call_with_events(ws, payload, &mut ignored).await
}

#[tokio::test]
async fn client_transparently_relays_rpc_and_binary_frames_to_daemon() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let data_dir = std::env::temp_dir().join(format!("mcsl_e2e_{nanos}"));
    fs::create_dir_all(&data_dir).unwrap();

    let daemon_state = Arc::new(
        DaemonState::new()
            .with_data_root(&data_dir)
            .unwrap()
            .with_root_token("root-secret-token"),
    );
    let daemon_state_shutdown = Arc::clone(&daemon_state);
    let daemon_id = daemon_state.node_id;

    // Seed an orphaned log-only instance to verify restart downgrade enforcement end-to-end.
    let orphaned_id = Uuid::new_v4();
    daemon_state.processes.register_orphaned_log_only(
        orphaned_id,
        99999,
        vec!["legacy boot".into()],
    );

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

    // 0. Unauthenticated and invalid-token /api/v2 connections are rejected before upgrade.
    let unauth_url = format!("ws://{daemon_addr}/api/v2");
    assert!(
        connect_async(&unauth_url).await.is_err(),
        "daemon must reject missing token"
    );
    let wrong_url = format!("ws://{daemon_addr}/api/v2?token=wrong-token");
    assert!(
        connect_async(&wrong_url).await.is_err(),
        "daemon must reject invalid token"
    );

    // Connect through mcsl-client transparent proxy with ?token=... forwarded.
    let proxy_url = format!("ws://{client_addr}/proxy/{daemon_id}/api/v2?token=root-secret-token");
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

    // 3. Instance create + event subscribe + replay
    let sub = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"s1","method":"mcsl.event.subscribe","params":{"event":"mcsl.event.instance.catalog.changed"}}"#,
    )
    .await;
    assert_eq!(sub["result"]["subscribed"], true);

    let mut pushed_events = Vec::new();
    let created = rpc_call_with_events(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"3","method":"mcsl.instance.create","params":{"name":"e2e-smp"}}"#,
        &mut pushed_events,
    )
    .await;
    let instance_id = created["result"]["instance"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(created["result"]["instance"]["name"], "e2e-smp");

    // Verify real live WebSocket push notification without polling.
    if !pushed_events
        .iter()
        .any(|e| e["method"] == "mcsl.event.instance.catalog.changed")
    {
        let push_msg = tokio::time::timeout(Duration::from_secs(2), ws.next())
            .await
            .expect("expected live WS push for instance.catalog.changed")
            .expect("ws frame")
            .unwrap();
        let Message::Text(push_text) = push_msg else {
            panic!("expected text push event, got {push_msg:?}");
        };
        pushed_events.push(serde_json::from_str(&push_text).unwrap());
    }
    assert!(
        pushed_events
            .iter()
            .any(|e| e["method"] == "mcsl.event.instance.catalog.changed"),
        "expected live push for mcsl.event.instance.catalog.changed"
    );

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

    // 6. Full chunked download cycle returning trailing P2 DownloadChunk frame
    let dl_open = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"d1","method":"mcsl.file.download.open","params":{"path":"uploaded.txt","max_chunk_size":1024}}"#,
    )
    .await;
    let dl_sid = dl_open["result"]["session_id"].as_str().unwrap().to_owned();
    assert_eq!(dl_open["result"]["size"], 13);

    let dl_read = rpc_call(
        &mut ws,
        &format!(
            r#"{{"jsonrpc":"2.0","id":"d2","method":"mcsl.file.download.read","params":{{"session_id":"{dl_sid}","offset":0,"length":1024}}}}"#
        ),
    )
    .await;
    assert_eq!(dl_read["result"]["is_final"], true);
    assert_eq!(dl_read["result"]["length"], 13);

    let dl_bin_msg = ws.next().await.expect("download chunk").unwrap();
    let Message::Binary(dl_bytes) = dl_bin_msg else {
        panic!("expected binary DownloadChunk, got {dl_bin_msg:?}");
    };
    let decoded = decode_frame(&dl_bytes, DEFAULT_MAX_CHUNK_SIZE).unwrap();
    assert_eq!(decoded.header.kind, BinaryFrameKind::DownloadChunk);
    assert_eq!(decoded.payload, b"chunk-payload");

    let dl_close = rpc_call(
        &mut ws,
        &format!(
            r#"{{"jsonrpc":"2.0","id":"d3","method":"mcsl.file.download.close","params":{{"session_id":"{dl_sid}"}}}}"#
        ),
    )
    .await;
    assert_eq!(dl_close["result"]["closed"], true);

    // 7. OrphanedLogOnly rejects console.open & command.send with CONSOLE_NOT_ATTACHABLE
    let orphan_open = rpc_call(
        &mut ws,
        &format!(
            r#"{{"jsonrpc":"2.0","id":"o1","method":"mcsl.instance.console.open","params":{{"instance_id":"{orphaned_id}"}}}}"#
        ),
    )
    .await;
    assert_eq!(orphan_open["error"]["code"], error_code::CONFLICT);
    assert_eq!(
        orphan_open["error"]["data"]["daemon_error_code"],
        daemon_error_code::CONSOLE_NOT_ATTACHABLE
    );

    // 8. Live process start -> command -> log -> console -> halt
    #[cfg(unix)]
    {
        let started = rpc_call(
            &mut ws,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"p1","method":"mcsl.instance.start","params":{{"instance_id":"{instance_id}","program":"cat"}}}}"#
            ),
        )
        .await;
        assert_eq!(started["result"]["console_attachable"], true);

        let sent = rpc_call(
            &mut ws,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"p2","method":"mcsl.instance.command.send","params":{{"instance_id":"{instance_id}","command":"e2e-line"}}}}"#
            ),
        )
        .await;
        assert_eq!(sent["result"]["sent"], true);

        tokio::time::sleep(Duration::from_millis(80)).await;
        let logs = rpc_call(
            &mut ws,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"p3","method":"mcsl.instance.log.get","params":{{"instance_id":"{instance_id}","limit":10}}}}"#
            ),
        )
        .await;
        assert!(
            logs["result"]["lines"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v.as_str() == Some("e2e-line"))
        );

        let halted = rpc_call(
            &mut ws,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"p4","method":"mcsl.instance.halt","params":{{"instance_id":"{instance_id}"}}}}"#
            ),
        )
        .await;
        assert_eq!(halted["result"]["observed_state"], "stopped");
    }

    // 9. Real .tar.gz backup + confirm_token-gated restore round-trip.
    let inst_dir = data_dir.join("instances").join(&instance_id);
    fs::create_dir_all(&inst_dir).unwrap();
    fs::write(inst_dir.join("server.properties"), b"motd=original\n").unwrap();

    let bk = rpc_call(
        &mut ws,
        &format!(
            r#"{{"jsonrpc":"2.0","id":"bk1","method":"mcsl.backup.create","params":{{"instance_id":"{instance_id}","label":"e2e"}}}}"#
        ),
    )
    .await;
    let bk_id = bk["result"]["backup"]["id"].as_str().unwrap();
    assert!(bk["result"]["backup"]["size_bytes"].as_u64().unwrap() > 0);
    let archive = bk["result"]["backup"]["archive_path"].as_str().unwrap();
    assert!(fs::metadata(archive).unwrap().len() > 0);

    fs::write(inst_dir.join("server.properties"), b"motd=corrupted\n").unwrap();
    let plan = rpc_call(
        &mut ws,
        &format!(
            r#"{{"jsonrpc":"2.0","id":"bk2","method":"mcsl.backup.restore.plan","params":{{"backup_id":"{bk_id}"}}}}"#
        ),
    )
    .await;
    let plan_id = plan["result"]["plan"]["id"].as_str().unwrap();
    let confirm_token = plan["result"]["plan"]["confirm_token"].as_str().unwrap();
    let blocked = rpc_call(
        &mut ws,
        &format!(
            r#"{{"jsonrpc":"2.0","id":"bk3","method":"mcsl.backup.restore.execute","params":{{"plan_id":"{plan_id}"}}}}"#
        ),
    )
    .await;
    assert!(blocked.get("error").is_some());

    let _ = rpc_call(
        &mut ws,
        &format!(
            r#"{{"jsonrpc":"2.0","id":"bk4","method":"mcsl.backup.restore.confirm","params":{{"plan_id":"{plan_id}","confirm_token":"{confirm_token}"}}}}"#
        ),
    )
    .await;
    let restored = rpc_call(
        &mut ws,
        &format!(
            r#"{{"jsonrpc":"2.0","id":"bk5","method":"mcsl.backup.restore.execute","params":{{"plan_id":"{plan_id}"}}}}"#
        ),
    )
    .await;
    assert_eq!(restored["result"]["plan"]["executed"], true);
    assert_eq!(
        fs::read_to_string(inst_dir.join("server.properties")).unwrap(),
        "motd=original\n"
    );

    // 10. Graceful shutdown RPC triggers daemon shutdown watch.
    let sd = rpc_call(
        &mut ws,
        r#"{"jsonrpc":"2.0","id":"sd1","method":"mcsl.daemon.shutdown.request","params":{}}"#,
    )
    .await;
    assert_eq!(sd["result"]["accepted"], true);
    tokio::time::timeout(
        Duration::from_secs(2),
        daemon_state_shutdown.wait_for_shutdown(),
    )
    .await
    .expect("daemon shutdown watch triggered");

    let _ = ws.close(None).await;
    daemon_task.abort();
    client_task.abort();
    let _ = fs::remove_dir_all(&data_dir);
}
