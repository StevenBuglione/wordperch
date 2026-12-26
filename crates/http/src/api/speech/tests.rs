use wordperch_contract::types::PluginPayer;

use super::withheld;

mod timed;

#[test]
fn only_a_voice_the_reader_pays_for_waits_for_their_yes_on_a_tv() {
    for (paid_by, lent, waits) in [
        (PluginPayer::Reader, false, true),
        (PluginPayer::Reader, true, false),
        (PluginPayer::Owner, false, false),
        (PluginPayer::Nobody, false, false),
    ] {
        assert_eq!(withheld(paid_by, lent), waits, "{paid_by:?} {lent}");
    }
}
