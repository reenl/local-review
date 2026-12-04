use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::Path;

use crate::diff::DiffError;
use crate::diff::diff_version;
use crate::protocol::DiffVersion;
use crate::protocol::DiffVersionOffer;

const FIRST_VERSION: i32 = 1;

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
    pub fn start(
        repository: &Path,
        pair: ReviewPair,
        address: SocketAddr,
    ) -> Result<Self, DiffError> {
        let version = diff_version(repository, &pair.base, &pair.head, FIRST_VERSION)?;
        let mut versions = BTreeMap::new();
        versions.insert(FIRST_VERSION, version);
        Ok(Self {
            latest: FIRST_VERSION,
            pair,
            address,
            versions,
        })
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
