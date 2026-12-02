use wac_sdk::{mock, *};

#[test]
fn provides_function_services_with_utf8_names() {
    mock::reset();
    mock::set_result("provide", 42);
    assert_eq!(provide("web_search", "do_search"), 42);
    let calls = mock::calls();
    let call = calls.iter().find(|c| c.name == "provide").unwrap();
    assert_eq!(call.text, vec!["web_search", "do_search"]);
    assert_eq!(call.args[1], 10);
    assert_eq!(call.args[3], 9);
}

#[test]
fn resolves_and_calls_another_plugins_function() {
    mock::reset();
    mock::set_result("get", 7);
    mock::set_result("call", 99);
    let service = get("web_search");
    let arg = resource_new_str("rust-query");
    assert_eq!(service, 7);
    assert_eq!(call(service, arg), 99);
    let calls = mock::calls();
    assert!(calls
        .iter()
        .any(|c| c.name == "get" && c.text[0] == "web_search"));
    assert!(calls
        .iter()
        .any(|c| c.name == "call" && c.args == vec![7, arg]));
}

#[test]
fn resources_round_trip_bytes_and_utf8() {
    mock::reset();
    let payload = "中文 payload";
    let h = resource_new_str(payload);
    assert_eq!(resource_len(h), payload.len() as u32);
    assert_eq!(resource_read_to_vec(h), payload.as_bytes());
    assert_eq!(resource_drop(h), 1);
}

#[test]
fn effects_and_events_register_export_names() {
    mock::reset();
    effect("cleanup");
    on("turn", "on_turn");
    emit("turn", 33);
    let calls = mock::calls();
    assert!(calls
        .iter()
        .any(|c| c.name == "effect" && c.text == vec!["cleanup"]));
    assert!(calls
        .iter()
        .any(|c| c.name == "on" && c.text == vec!["turn", "on_turn"]));
    assert!(calls
        .iter()
        .any(|c| c.name == "emit" && c.text == vec!["turn"] && c.args[2] == 33));
}

#[test]
fn ring_buffer_writes_and_reads_in_batches() {
    mock::reset();
    assert_eq!(ring_write(b"batch-one"), 9);
    let mut out = vec![0u8; 16];
    assert_eq!(wac_sdk::ring_read_into(&mut out), 9);
    assert_eq!(&out[..9], b"batch-one");
}

#[test]
fn log_encodes_message_as_utf8_ptr_len() {
    mock::reset();
    log("你好");
    let calls = mock::calls();
    let call = calls.iter().find(|c| c.name == "log").unwrap();
    assert_eq!(call.text[0], "你好");
    assert_eq!(call.args[1], 6);
}
