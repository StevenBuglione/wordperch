use super::{Agreement, ReaderProviders, lock};

impl ReaderProviders {
    pub fn stand_by(&self, reader: &str) {
        let known = Self::connection(reader).is_ok() && self.operated_by(reader);
        let agreed = matches!(self.agreement(reader), Ok(Agreement::Given));
        let usable = (self.precheck)(reader).is_none() && !lock(&self.refused).contains(reader);
        if known && agreed && usable && !self.busy(reader) {
            self.provider.stand_by(reader);
        }
    }
}
