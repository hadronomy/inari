//! The encoded form of each administrative message at Contract Major 1.
//!
//! A failure means that the wire changed. Append a request variant, or raise the
//! Contract Major. Never edit the bytes of a released major.

use std::fmt::Debug;

use contract::admin::{
    AdminEvent, AdminRequest, GetReadiness, Readiness, ReadinessState, Subscribe,
};
use contract::{BootId, Principal};
use serde::Serialize;
use serde::de::DeserializeOwned;

fn assert_wire<T: Serialize + DeserializeOwned + Debug>(value: T, wire: &str) {
    let encoded = postcard::to_stdvec(&value).expect("the message encodes");
    assert_eq!(hex::encode(&encoded), wire, "{value:?}");
    let decoded: T = postcard::from_bytes(&encoded).expect("the message decodes");
    assert_eq!(format!("{decoded:?}"), format!("{value:?}"));
}

fn readiness(state: ReadinessState) -> Readiness {
    Readiness { state, boot: BootId::from_random([0xab; 16]), version: "1.2.3".to_owned() }
}

#[test]
fn requests() {
    assert_wire(AdminRequest::Readiness(GetReadiness), "00");
    assert_wire(AdminRequest::Subscribe(Subscribe), "01");
}

#[test]
fn readiness_states() {
    assert_wire(
        readiness(ReadinessState::Starting),
        // state, 16 bytes of boot identity, length and bytes of the version
        "00abababababababababababababababab05312e322e33",
    );
    assert_wire(readiness(ReadinessState::Ready), "01abababababababababababababababab05312e322e33");
}

#[test]
fn events() {
    let principal = Principal::try_from("uid:0".to_owned()).expect("a valid principal");
    assert_wire(
        AdminEvent::Readiness(readiness(ReadinessState::Ready)),
        "0001abababababababababababababababab05312e322e33",
    );
    assert_wire(AdminEvent::AdministratorConnected { principal }, "01057569643a30");
    // 300 is a two-byte varint.
    assert_wire(AdminEvent::Gap { missed: 300 }, "02ac02");
}

#[test]
fn a_hostile_principal_does_not_decode() {
    // `AdministratorConnected` with an escape character in the account name.
    let wire = hex::decode("01051b5b324a78").expect("valid hex");
    assert!(postcard::from_bytes::<AdminEvent>(&wire).is_err());
}
