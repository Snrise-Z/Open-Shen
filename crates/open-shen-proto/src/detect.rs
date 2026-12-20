use open_shen_protobuf::CmdId;

use crate::Version;

/// One version the first packet decoded under, and the version its verified ticket names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TicketReading {
    pub decoded_as: Version,
    pub ticket: Option<Version>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DetectError {
    #[error("cmd id {} is not a first packet of any enabled version", .0 .0)]
    Unknown(CmdId),
    #[error("the ticket names {ticket:?} but the packet only decodes as {packet:?}")]
    TicketMismatch { ticket: Version, packet: Version },
    #[error("cmd id {} fits {candidates:?} and no ticket picks one", cmd_id.0)]
    Ambiguous {
        cmd_id: CmdId,
        candidates: Vec<Version>,
    },
}

/// The session's version from the decodes of its first packet.
///
/// A lone decode may lack a ticket. Among several, exactly one must match its own ticket.
pub fn detect(cmd_id: CmdId, readings: &[TicketReading]) -> Result<Version, DetectError> {
    match readings {
        [] => Err(DetectError::Unknown(cmd_id)),
        [only] => match only.ticket {
            Some(ticket) if ticket != only.decoded_as => {
                Err(DetectError::TicketMismatch { ticket, packet: only.decoded_as })
            }
            _ => Ok(only.decoded_as),
        },
        several => {
            let mut self_named = several
                .iter()
                .filter(|reading| reading.ticket == Some(reading.decoded_as));
            match (self_named.next(), self_named.next()) {
                (Some(reading), None) => Ok(reading.decoded_as),
                _ => Err(DetectError::Ambiguous {
                    cmd_id,
                    candidates: several.iter().map(|reading| reading.decoded_as).collect(),
                }),
            }
        }
    }
}

#[cfg(all(test, feature = "v72", feature = "v73"))]
mod tests {
    use super::*;

    const CMD_ID: CmdId = CmdId(1);

    fn reading(decoded_as: Version, ticket: Option<Version>) -> TicketReading {
        TicketReading { decoded_as, ticket }
    }

    #[test]
    fn single_reading_without_a_ticket_is_accepted() {
        let found = detect(CMD_ID, &[reading(Version::V73, None)]);

        assert_eq!(found, Ok(Version::V73));
    }

    #[test]
    fn single_reading_whose_ticket_names_the_same_version_is_accepted() {
        let found = detect(CMD_ID, &[reading(Version::V73, Some(Version::V73))]);

        assert_eq!(found, Ok(Version::V73));
    }

    #[test]
    fn single_reading_whose_ticket_names_another_version_is_rejected() {
        let found = detect(CMD_ID, &[reading(Version::V73, Some(Version::V72))]);

        let mismatch = DetectError::TicketMismatch { ticket: Version::V72, packet: Version::V73 };
        assert_eq!(found, Err(mismatch));
    }

    #[test]
    fn no_reading_is_rejected_as_unknown() {
        assert_eq!(detect(CMD_ID, &[]), Err(DetectError::Unknown(CMD_ID)));
    }

    #[test]
    fn two_readings_are_resolved_by_the_one_whose_ticket_names_itself() {
        let readings = [
            reading(Version::V72, None),
            reading(Version::V73, Some(Version::V73)),
        ];

        assert_eq!(detect(CMD_ID, &readings), Ok(Version::V73));
    }

    #[test]
    fn two_readings_without_a_deciding_ticket_are_rejected_as_ambiguous() {
        let readings = [reading(Version::V72, None), reading(Version::V73, None)];

        let ambiguous = DetectError::Ambiguous {
            cmd_id: CMD_ID,
            candidates: vec![Version::V72, Version::V73],
        };
        assert_eq!(detect(CMD_ID, &readings), Err(ambiguous));
    }
}
