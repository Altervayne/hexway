//! A read of the Windows account on the imagery worker, never the UI thread:
//! the display name by the steps asked for, the picture's stamp for a box,
//! the session policies and what the power menu may offer. With the person's
//! own name or picture set, that half is not asked for, so nothing of the
//! real one is read. Nothing read is written anywhere or printed.

// -- Crate Imports --
use crate::platform::{
    NameSteps, PictureStamp, PowerOffer, SessionPolicies, account_picture_stamp, read_display_name,
    read_power_offer, read_session_policies,
};

/// What a read asks for: the name by these steps, the stamp of the picture
/// a box this many pixels across shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct AccountAsk {
    pub(in crate::app) name: Option<NameSteps>,
    pub(in crate::app) picture_side: Option<u32>,
}

/// What a read found; `None` for a part it did not ask for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct AccountReading {
    pub(in crate::app) name: Option<Option<String>>,
    pub(in crate::app) picture: Option<Option<PictureStamp>>,
    pub(in crate::app) policies: SessionPolicies,
    pub(in crate::app) power: PowerOffer,
}

/// Read what `ask` asks for.
pub(in crate::app) fn read_account(ask: AccountAsk) -> AccountReading {
    AccountReading {
        name: ask.name.map(read_display_name),
        picture: ask.picture_side.map(account_picture_stamp),
        policies: read_session_policies(),
        power: read_power_offer(),
    }
}
