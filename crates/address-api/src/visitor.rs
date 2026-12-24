use serde::{Deserialize, Serialize};

pub const LONGEST: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Owner {
    pub id: i64,
    pub login: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub tagged: bool,
    pub shared: bool,
    pub owner: Option<Owner>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Visitor {
    Internet,
    Tailnet(Device),
}

impl Visitor {
    pub fn person(&self) -> Option<&Owner> {
        match self {
            Self::Internet => None,
            Self::Tailnet(device) if device.tagged || device.shared => None,
            Self::Tailnet(device) => device.owner.as_ref().filter(|owner| owner.id > 0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_persons_own_untagged_device_says_who_they_are() {
        let own = Device {
            id: "nABC".to_owned(),
            name: "phone".to_owned(),
            tagged: false,
            shared: false,
            owner: Some(Owner {
                id: 7,
                login: "ada@example.com".to_owned(),
                name: "Ada".to_owned(),
            }),
        };
        assert_eq!(Visitor::Tailnet(own.clone()).person().map(|owner| owner.id), Some(7));
        let nobody = Owner {
            id: 0,
            login: String::new(),
            name: String::new(),
        };
        for unknown in [
            Visitor::Internet,
            Visitor::Tailnet(Device {
                tagged: true,
                ..own.clone()
            }),
            Visitor::Tailnet(Device {
                shared: true,
                ..own.clone()
            }),
            Visitor::Tailnet(Device {
                owner: None,
                ..own.clone()
            }),
            Visitor::Tailnet(Device {
                owner: Some(nobody),
                ..own.clone()
            }),
        ] {
            assert_eq!(unknown.person(), None, "{unknown:?}");
        }
    }
}
