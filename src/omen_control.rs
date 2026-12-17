//! How this app lives beside OMEN Gaming Hub: who has the OMEN key, the block
//! and the removal offered in Settings.

use windows::Win32::Foundation::E_FAIL;
use windows::core::{Error, Result};

use victushub::config::{OmenKey, Switch};
use victushub::omen::Removal;
use victushub::text::Text;

use crate::app::App;
use crate::omen_hub;

impl App {
    /// Keeps the OMEN key with this app unless OMEN Gaming Hub is open, and
    /// keeps that closed while it is blocked.
    pub fn check_omen_hub(&mut self) {
        self.omen_installed = omen_hub::is_installed();
        let blocked = self.config.is_on(Switch::BlockOmenHub);
        // HP's helpers clean up after themselves once it is uninstalled, so from
        // the start of a removal they are left alone.
        let ended = match self.omen_installed && self.removing.is_none() {
            true if blocked => omen_hub::stop_all(),
            true => omen_hub::take_key(),
            false => false,
        };
        if ended {
            self.took_omen_key = true;
            self.overridden = true;
        }
        self.offers_omen_key = !self.config.omen_hub_asked
            && self.config.omen_key == OmenKey::OmenHub
            && self.omen_installed;
    }

    /// Follows the block being turned on or off.
    pub(crate) fn apply_omen_block(&mut self, on: bool) {
        self.config = self.config.with_omen_hub_blocked(on);
        if !on {
            omen_hub::allow();
        }
        self.check_omen_hub();
    }

    /// The first click asks for a second one, which starts the removal.
    pub(crate) fn remove_omen_hub(&mut self) -> Result<()> {
        self.omen_removal = match self.omen_removal {
            Removal::Idle => Removal::ASK,
            Removal::Confirm(_) => {
                omen_hub::start_helpers();
                let child =
                    omen_hub::remove().map_err(|error| Error::new(E_FAIL, error.to_string()))?;
                self.removing = Some(child);
                Removal::Running
            }
            Removal::Running => Removal::Running,
        };
        Ok(())
    }

    /// Every 3 seconds: forgets an unanswered question and sees a removal end.
    pub(crate) fn follow_omen_removal(&mut self) {
        self.omen_removal = self.omen_removal.after_tick();
        let Some(child) = &mut self.removing else {
            return;
        };
        if matches!(child.try_wait(), Ok(None)) {
            return;
        }
        self.removing = None;
        self.omen_removal = Removal::Idle;
        self.omen_installed = omen_hub::is_installed();
        let result = if self.omen_installed {
            Text::OmenRemoveFailed
        } else {
            // Installed again one day, it should open as usual.
            self.config = self.config.with(Switch::BlockOmenHub, false);
            self.save();
            self.took_omen_key = false;
            // Those that did not see the removal notice it when they start.
            omen_hub::start_helpers();
            Text::OmenRemoved
        };
        self.message = result.get().into();
    }

    /// Lets OMEN Gaming Hub work as usual once this app is closed.
    pub fn give_omen_key_back(&mut self) {
        if !self.omen_installed {
            return;
        }
        if self.config.is_on(Switch::BlockOmenHub) {
            omen_hub::allow();
        }
        if std::mem::take(&mut self.took_omen_key) {
            omen_hub::give_key_back();
        }
    }
}
