use std::collections::BTreeMap;
use std::net::SocketAddr;

use crate::diff::two_file_fixture;
use crate::protocol::DiffVersion;
use crate::protocol::DiffVersionOffer;

pub struct ReviewPair {
    pub base: String,
    pub head: String,
}

#[derive(Clone, Copy)]
pub enum VersionSelector {
    Latest,
    Number(i32),
}

impl VersionSelector {
    pub fn parse(text: &str) -> Option<Self> {
        if text == "latest" {
            return Some(Self::Latest);
        }
        text.parse::<i32>()
            .ok()
            .filter(|number| *number >= 1)
            .map(Self::Number)
    }
}

pub struct ReviewSession {
    latest: i32,
    pair: ReviewPair,
    address: SocketAddr,
    versions: BTreeMap<i32, DiffVersion>,
}

impl ReviewSession {
    pub fn start(pair: ReviewPair, address: SocketAddr) -> Self {
        let mut versions = BTreeMap::new();
        versions.insert(1, two_file_fixture(1));
        Self {
            latest: 1,
            pair,
            address,
            versions,
        }
    }

    pub fn announcement(&self) -> String {
        format!("Reviewing {}...{}", self.pair.base, self.pair.head)
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn review_origin(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn offer_of_latest(&self) -> DiffVersionOffer {
        DiffVersionOffer {
            number: self.latest,
        }
    }

    pub fn diff_version(&self, selector: VersionSelector) -> Option<&DiffVersion> {
        match selector {
            VersionSelector::Latest => self.versions.get(&self.latest),
            VersionSelector::Number(number) => self.versions.get(&number),
        }
    }
}
