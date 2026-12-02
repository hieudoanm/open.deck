//! Integration tests for the WebSocket wire protocol (`src/protocol.rs`).
//! Covers JSON encode/decode of client and server messages plus the
//! scope-enforcement predicate clients rely on.

use open_deck_server::protocol::{ButtonState, ClientMessage, MouseButton, ServerMessage};

fn decode(json: &str) -> ClientMessage {
    serde_json::from_str(json).expect("client message should decode")
}

#[test]
fn client_messages_decode() {
    let cases: &[(&str, &str)] = &[
        (r#"{"type":"hello","name":"phone","version":1}"#, "hello"),
        (r#"{"type":"mouse_move","x":-12,"y":340}"#, "mouse_move"),
        (
            r#"{"type":"mouse_button","button":"right","state":"down"}"#,
            "mouse_button",
        ),
        (r#"{"type":"scroll","dx":0,"dy":-3}"#, "scroll"),
        (r#"{"type":"key","key":"Control+S","state":"press"}"#, "key"),
        (r#"{"type":"text","text":"héllo"}"#, "text"),
        (r#"{"type":"run_action","name":"lock"}"#, "run_action"),
        (r#"{"type":"ping"}"#, "ping"),
    ];
    for (json, expected) in cases {
        // The wire tag is the snake_case variant name.
        let wire: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(wire["type"], *expected, "{json}");
        decode(json);
    }
}

#[test]
fn client_message_fields_roundtrip() {
    match decode(r#"{"type":"mouse_move","x":10,"y":-20}"#) {
        ClientMessage::MouseMove { x, y } => {
            assert_eq!((x, y), (10, -20));
        }
        other => panic!("expected MouseMove, got {other:?}"),
    }
    match decode(r#"{"type":"mouse_button","button":"back","state":"up"}"#) {
        ClientMessage::MouseButton { button, state } => {
            assert_eq!(button, MouseButton::Back);
            assert_eq!(state, ButtonState::Up);
        }
        other => panic!("expected MouseButton, got {other:?}"),
    }
    match decode(r#"{"type":"key","key":"F5","state":"down"}"#) {
        ClientMessage::Key { key, .. } => assert_eq!(key, "F5"),
        other => panic!("expected Key, got {other:?}"),
    }
}

#[test]
fn malformed_client_messages_are_rejected() {
    for json in [
        "",
        "not json",
        r#"{"type":"bogus"}"#,
        // Missing required fields.
        r#"{"type":"mouse_move","x":1}"#,
        r#"{"type":"scroll","dy":1}"#,
        r#"{"type":"key","state":"press"}"#,
        // Wrong enum spellings (protocol is snake_case).
        r#"{"type":"mouse_button","button":"Right","state":"down"}"#,
        r#"{"type":"key","key":"a","state":"Pressed"}"#,
    ] {
        assert!(
            serde_json::from_str::<ClientMessage>(json).is_err(),
            "{json} should fail to decode"
        );
    }
}

#[test]
fn input_messages_require_full_scope() {
    for json in [
        r#"{"type":"mouse_move","x":1,"y":1}"#,
        r#"{"type":"mouse_button","button":"left","state":"down"}"#,
        r#"{"type":"scroll","dx":0,"dy":1}"#,
        r#"{"type":"key","key":"a","state":"press"}"#,
        r#"{"type":"text","text":"x"}"#,
        r#"{"type":"run_action","name":"lock"}"#,
    ] {
        assert!(
            decode(json).requires_full_scope(),
            "{json} must require full scope"
        );
    }
}

#[test]
fn passive_messages_do_not_require_full_scope() {
    for json in [r#"{"type":"hello","name":"phone"}"#, r#"{"type":"ping"}"#] {
        assert!(
            !decode(json).requires_full_scope(),
            "{json} must not require full scope"
        );
    }
}

#[test]
fn server_hello_serializes_with_snake_case_type_tag() {
    let msg = ServerMessage::Hello {
        version: 1,
        name: "desk".into(),
        scope: "view".into(),
        desktop_width: 1920,
        desktop_height: 1080,
        stream_width: 1280,
        stream_height: 720,
        fps: 15,
        max_fps: 30,
    };
    let json = serde_json::to_value(&msg).unwrap();
    assert_eq!(json["type"], "hello");
    assert_eq!(json["scope"], "view");
    assert_eq!(json["desktop_width"], 1920);
    assert_eq!(json["stream_height"], 720);
}

#[test]
fn server_control_messages_serialize() {
    assert_eq!(
        serde_json::to_value(ServerMessage::Pong).unwrap(),
        serde_json::json!({"type": "pong"})
    );
    assert_eq!(
        serde_json::to_value(ServerMessage::Error {
            message: "boom".into()
        })
        .unwrap(),
        serde_json::json!({"type": "error", "message": "boom"})
    );
}

#[test]
fn server_stats_message_uses_stats_type_tag() {
    let msg = ServerMessage::Stats(Box::new(open_deck_server::protocol::StatsPayload {
        cpu_percent: 12.5,
        mem_used: 1,
        mem_total: 2,
        swap_used: 0,
        swap_total: 0,
        disk_used: 3,
        disk_total: 4,
        net_rx_rate: 10,
        net_tx_rate: 20,
        net_interfaces: Vec::new(),
        uptime_secs: 60,
        battery_percent: None,
        battery_state: None,
        memory_pressure: None,
        host_model: None,
        cpu_brand: None,
        physical_cores: None,
        logical_cores: None,
        load_avg_1: None,
        load_avg_5: None,
        load_avg_15: None,
        mem_active: None,
        mem_wired: None,
        mem_compressed: None,
        mem_cached: None,
        mem_inactive: None,
        mem_free: None,
        disk_free: None,
        disk_purgeable: None,
    }));
    let json = serde_json::to_value(&msg).unwrap();
    assert_eq!(json["type"], "stats");
    assert_eq!(json["cpu_percent"], 12.5);
    // Optional fields stay absent when unset — clients rely on this.
    assert!(json.get("battery_percent").is_none());
}
