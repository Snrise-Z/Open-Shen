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

#[cfg(feature = "v73")]
mod story {
    use open_shen_proto::game::{
        AddQuestContentProgressBatchRsp, CancelCoopTaskReq, CancelFinishParentQuestNotify,
        CoopChapter, CoopChapterUpdateNotify, FinishedParentQuestNotify,
        FinishedParentQuestUpdateNotify, ParentQuest, PersonalLineAllDataRsp, PlayerSetPauseRsp,
        QuestQuickLaunchUpdateNotify, RedeemLegendaryKeyRsp, ServerCondMeetQuestListUpdateNotify,
        SetCoopChapterViewedReq, UnlockCoopChapterReq,
    };
    use open_shen_proto::{CmdId, Packet, Version};

    fn wire(message: impl Into<Packet>, id: u16, expected: &[u8]) {
        let packet = message.into();
        let mut body = Vec::new();
        assert_eq!(Version::V73.encode(&packet, &mut body).unwrap(), CmdId(id));
        assert_eq!(body, expected);
        assert_eq!(Version::V73.decode(CmdId(id), expected).unwrap(), packet);
    }

    #[test]
    fn each_request_board_action_keeps_the_city_and_request_distinct() {
        use open_shen_proto::game::{
            AcceptCityReputationRequestReq, CancelCityReputationRequestReq,
        };

        let accept =
            AcceptCityReputationRequestReq { city_id: 5, request_id: 150, ..Default::default() };
        let cancel =
            CancelCityReputationRequestReq { city_id: 5, request_id: 150, ..Default::default() };
        wire(accept, 29677, b"\x70\x05\x40\x96\x01");
        wire(cancel, 27210, b"\x60\x96\x01\x78\x05");
    }

    #[test]
    fn parent_history_carries_the_id_and_state() {
        let quest = ParentQuest {
            parent_quest_state: 1,
            parent_quest_id: 42,
            ..Default::default()
        };
        let history = FinishedParentQuestNotify {
            parent_quest_list: vec![quest],
            ..Default::default()
        };
        wire(history, 26811, b"\x6a\x04\x70\x01\x50\x2a");
    }

    #[test]
    fn a_parent_update_keeps_the_variable_sequence() {
        let quest = ParentQuest { quest_var_seq: 150, ..Default::default() };
        let update = FinishedParentQuestUpdateNotify {
            parent_quest_list: vec![quest],
            ..Default::default()
        };
        wire(update, 27103, b"\x4a\x03\x20\x96\x01");
    }

    #[test]
    fn cancelling_a_finished_parent_names_that_parent() {
        wire(
            CancelFinishParentQuestNotify { parent_quest_id: 42, ..Default::default() },
            28322,
            b"\x28\x2a",
        );
    }

    #[test]
    fn offers_distinguish_removals_from_additions() {
        let update = ServerCondMeetQuestListUpdateNotify {
            del_quest_id_list: vec![2],
            add_quest_id_list: vec![4, 6],
            ..Default::default()
        };
        wire(update, 2732, b"\x0a\x01\x02\x2a\x02\x04\x06");
    }

    #[test]
    fn a_hangout_reports_locks_and_ending_totals() {
        let chapter = CoopChapter {
            lock_reason_list: vec![1, 2],
            total_end_count: 6,
            finished_end_count: 3,
            ..Default::default()
        };
        let update = CoopChapterUpdateNotify { chapter_list: vec![chapter], ..Default::default() };
        wire(update, 2501, b"\x5a\x08\x62\x02\x01\x02\x18\x06\x58\x03");
    }

    #[test]
    fn hangout_actions_keep_their_distinct_chapter_tags() {
        wire(
            UnlockCoopChapterReq { chapter_id: 9, ..Default::default() },
            24378,
            b"\x08\x09",
        );
        wire(
            SetCoopChapterViewedReq { chapter_id: 9, ..Default::default() },
            24733,
            b"\x20\x09",
        );
        wire(
            CancelCoopTaskReq { chapter_id: 9, ..Default::default() },
            5210,
            b"\x30\x09",
        );
    }

    #[test]
    fn the_story_page_counts_keys_and_completed_commissions() {
        let reply = PersonalLineAllDataRsp {
            legendary_key_count: 2,
            cur_finished_daily_task_count: 7,
            ..Default::default()
        };
        wire(reply, 1881, b"\x58\x02\x38\x07");
    }

    #[test]
    fn redeeming_a_story_key_returns_the_new_count() {
        let reply = RedeemLegendaryKeyRsp {
            legendary_key_count: 2,
            retcode: 1,
            ..Default::default()
        };
        wire(reply, 25553, b"\x28\x02\x30\x01");
    }

    #[test]
    fn the_batch_progress_reply_carries_a_failure() {
        wire(
            AddQuestContentProgressBatchRsp { retcode: 1, ..Default::default() },
            21836,
            b"\x28\x01",
        );
    }

    #[test]
    fn the_pause_reply_carries_a_failure() {
        wire(
            PlayerSetPauseRsp { retcode: 1, ..Default::default() },
            5596,
            b"\x08\x01",
        );
    }

    #[test]
    fn a_quick_launch_update_names_the_quest() {
        let update =
            QuestQuickLaunchUpdateNotify { quest_id_list: vec![150], ..Default::default() };
        wire(update, 3794, b"\x2a\x02\x96\x01");
    }
}

#[test]
fn enabled_mobile_versions_use_the_neutral_entity_id_layout() {
    #[cfg(feature = "v72")]
    assert_eq!(open_shen_proto_v72::ENTITY_ID_SHIFT, 27);
    #[cfg(feature = "v73")]
    assert_eq!(open_shen_proto_v73::ENTITY_ID_SHIFT, 27);
}
