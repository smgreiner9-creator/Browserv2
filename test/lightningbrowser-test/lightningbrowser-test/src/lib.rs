use crate::hyperware::process::lightningbrowser::{
    LightningbrowserMessage, Request as LightningbrowserRequest, Response as LightningbrowserResponse, SendRequest,
};
use crate::hyperware::process::tester::{
    FailResponse, Request as TesterRequest, Response as TesterResponse, RunRequest,
};

use hyperware_process_lib::{
    await_message, call_init, print_to_terminal, println, Address, ProcessId, Request, Response,
};

mod tester_lib;

wit_bindgen::generate!({
    path: "../target/wit",
    world: "lightningbrowser-test-template-dot-os-v0",
    generate_unused_types: true,
    additional_derives: [PartialEq, serde::Deserialize, serde::Serialize, process_macros::SerdeJsonInto],
});

fn handle_message(our: &Address) -> anyhow::Result<()> {
    let message = await_message().unwrap();

    if !message.is_request() {
        unimplemented!();
    }
    let source = message.source();
    if our.node != source.node {
        return Err(anyhow::anyhow!(
            "rejecting foreign Message from {:?}",
            source,
        ));
    }
    let TesterRequest::Run(RunRequest {
        input_node_names: node_names,
        ..
    }) = message.body().try_into()?;
    print_to_terminal(0, "lightningbrowser_test: a");
    assert!(node_names.len() >= 2);
    if our.node != node_names[0] {
        // we are not master node: return
        Response::new()
            .body(TesterResponse::Run(Ok(())))
            .send()
            .unwrap();
        return Ok(());
    }

    // we are master node

    let our_lightningbrowser_address = Address {
        node: our.node.clone(),
        process: ProcessId::new(Some("lightningbrowser"), "lightningbrowser", "template.os"),
    };
    let their_lightningbrowser_address = Address {
        node: node_names[1].clone(),
        process: ProcessId::new(Some("lightningbrowser"), "lightningbrowser", "template.os"),
    };

    // Send
    print_to_terminal(0, "lightningbrowser_test: b");
    let message: String = "hello".into();
    let _ = Request::new()
        .target(our_lightningbrowser_address.clone())
        .body(LightningbrowserRequest::Send(SendRequest {
            target: node_names[1].clone(),
            message: message.clone(),
        }))
        .send_and_await_response(15)?
        .unwrap();

    // Get history from receiver & test
    print_to_terminal(0, "lightningbrowser_test: c");
    let response = Request::new()
        .target(their_lightningbrowser_address.clone())
        .body(LightningbrowserRequest::History(our.node.clone()))
        .send_and_await_response(15)?
        .unwrap();
    if response.is_request() {
        fail!("lightningbrowser_test");
    };
    let LightningbrowserResponse::History(messages) = response.body().try_into()? else {
        fail!("lightningbrowser_test");
    };
    let expected_messages = vec![LightningbrowserMessage {
        author: our.node.clone(),
        content: message,
    }];

    if messages != expected_messages {
        println!("{messages:?} != {expected_messages:?}");
        fail!("lightningbrowser_test");
    }

    Response::new()
        .body(TesterResponse::Run(Ok(())))
        .send()
        .unwrap();

    Ok(())
}

call_init!(init);
fn init(our: Address) {
    print_to_terminal(0, "begin");

    loop {
        match handle_message(&our) {
            Ok(()) => {}
            Err(e) => {
                print_to_terminal(0, format!("lightningbrowser_test: error: {e:?}").as_str());

                fail!("lightningbrowser_test");
            }
        };
    }
}
