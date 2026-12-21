use open_shen_proto::game::{GetPlayerTokenReq, PingReq, QueryCurrRegionHttpRsp};
use open_shen_proto::{CmdId, Command, MessageKind, StandaloneRef, Version};

struct Client {
    protocol: &'static str,
    release: &'static str,
    token_request: CmdId,
    ping: CmdId,
    ping_body: &'static [u8],
    enabled: bool,
}

const CLIENTS: &[Client] = &[
    Client {
        protocol: "v72",
        release: "7.2.0",
        token_request: CmdId(24604),
        ping: CmdId(26605),
        ping_body: &[0x70, 0x96, 0x01],
        enabled: cfg!(feature = "v72"),
    },
    Client {
        protocol: "v73",
        release: "7.3.0",
        token_request: CmdId(9973),
        ping: CmdId(7921),
        ping_body: &[0x60, 0x96, 0x01],
        enabled: cfg!(feature = "v73"),
    },
];

#[test]
fn manifest_versions_match_the_cargo_features_and_crates() {
    let manifest: toml::Table = toml::from_str(include_str!("../protocol.toml")).unwrap();
    let listed: Vec<_> = manifest["version"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["name"].as_str().unwrap())
        .collect();
    let expected: Vec<_> = CLIENTS.iter().map(|client| client.protocol).collect();
    assert_eq!(listed, expected);

    let enabled: Vec<_> = Version::ALL.iter().map(|version| version.name()).collect();
    let configured: Vec<_> = CLIENTS
        .iter()
        .filter(|client| client.enabled)
        .map(|client| client.protocol)
        .collect();
    assert_eq!(enabled, configured);
}

#[test]
fn every_enabled_version_has_a_cmd_id_for_each_first_packet() {
    for client in CLIENTS.iter().filter(|client| client.enabled) {
        let version = Version::from_name(client.protocol).unwrap();
        assert_eq!(
            version.cmd_id(GetPlayerTokenReq::KIND),
            Some(client.token_request)
        );
        assert_eq!(
            Version::first_packet_candidates(client.token_request),
            [version]
        );
    }
}

#[test]
fn every_command_kind_decodes_from_an_empty_body_in_every_enabled_version() {
    for version in Version::ALL {
        for &kind in MessageKind::ALL {
            let Some(cmd_id) = version.cmd_id(kind) else {
                continue;
            };

            let packet = version.decode(cmd_id, &[]).unwrap();
            assert_eq!(packet.kind(), kind, "{version:?} {cmd_id:?}");
        }
    }
}

#[test]
fn the_ping_sequence_uses_the_client_field_number_in_both_directions() {
    let packet = PingReq { seq: 150, ..PingReq::default() }.into();
    for client in CLIENTS.iter().filter(|client| client.enabled) {
        let version = Version::from_name(client.protocol).unwrap();
        let mut body = Vec::new();
        assert_eq!(version.encode(&packet, &mut body).unwrap(), client.ping);
        assert_eq!(body, client.ping_body);
        assert_eq!(
            version.decode(client.ping, client.ping_body).unwrap(),
            packet
        );
    }
}

#[test]
fn mobile_and_desktop_client_versions_map_to_their_protocol() {
    for client in CLIENTS {
        let expected = Version::from_name(client.protocol);
        for platform in ["CNRELAndroid", "CNRELiOS", "OSRELWin"] {
            let text = format!("{platform}{}", client.release);
            assert_eq!(Version::from_client_version(&text), expected, "{text}");
        }
    }
}

#[test]
fn query_curr_region_http_rsp_encodes_in_every_enabled_version() {
    let rsp = QueryCurrRegionHttpRsp { msg: "dev".into(), ..Default::default() };
    for version in Version::ALL {
        let mut body = Vec::new();
        version
            .encode_standalone(StandaloneRef::QueryCurrRegionHttpRsp(&rsp), &mut body)
            .unwrap();
        assert_eq!(body, b"\x12\x03dev", "{version:?}");
    }
}

#[cfg(feature = "v73")]
#[test]
fn the_7_3_login_reply_carries_both_resource_digests() {
    use open_shen_proto::game::PlayerLoginRsp;

    let reply = PlayerLoginRsp {
        client_md5: "a".into(),
        client_silence_md5: "b".into(),
        ..Default::default()
    };
    let mut body = Vec::new();
    let id = Version::V73.encode(&reply.into(), &mut body).unwrap();

    assert_eq!(id, CmdId(24411));
    assert_eq!(body, b"\xc2\x3b\x01a\xe2\x25\x01b");
}

#[test]
fn enabled_mobile_versions_use_the_neutral_entity_id_layout() {
    #[cfg(feature = "v72")]
    assert_eq!(open_shen_proto_v72::ENTITY_ID_SHIFT, 27);
    #[cfg(feature = "v73")]
    assert_eq!(open_shen_proto_v73::ENTITY_ID_SHIFT, 27);
}
