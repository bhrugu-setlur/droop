//! Preparation and coordination for a separately approved native held-out run.
//! No native entry point is enabled by the contract parser.

mod authorization;
mod contract;
mod coordinator;
mod governing;
mod identity;
mod launch;
mod preparation;
mod recovery;
#[cfg(test)]
mod tests;
pub use launch::{
    publish_native_full54_acceptance, verify_native_full54_plan, NativeAcceptancePaths,
};
pub(crate) fn content_digest(bytes: &[u8]) -> super::types::Sha256 {
    contract::digest(bytes)
}

pub use preparation::{
    verify_full53_acceptance_preparation, verify_full54_acceptance_preparation,
    verify_full54_outer_twelfths_acceptance_preparation, verify_refined_acceptance_preparation,
    verify_uneven_acceptance_preparation,
};

/// Only the closed contract and the actual operator-authenticated records can
/// construct this capability. Existing calibration approvals cannot mint it.
pub(crate) struct NativeAcceptanceApproval {
    contract: contract::Contract,
    authorization: authorization::Authorization,
}

impl NativeAcceptanceApproval {
    pub(crate) fn verify_inputs(
        &self,
        inputs: &super::InputManifest,
        profile: &super::ReferenceProfile,
    ) -> super::Result<()> {
        let fields = self.contract.fields();
        // Each fresh contract is bound to its own set; the others to the
        // consumed quarter-point set.
        let set = if let Some(route) = self.contract.uneven_route() {
            route.set
        } else if self.contract.is_outer_twelfths() {
            super::HeldOutSet::OuterTwelfths
        } else {
            super::HeldOutSet::Quarter
        };
        if !matches!(
            fields.format.as_str(),
            "powerscope-native-full54-acceptance-contract-v1"
                | "powerscope-native-full54-infrastructure-recovery-contract-v1"
                | contract::OUTER_TWELFTHS_FORMAT
                | recovery::OUTER_FORMAT
                | contract::UNEVEN_FORMAT
                | contract::UNEVEN_LOWER_FORMAT
                | contract::REFINED_FORMAT
        ) || self.authorization.contract_sha256() != self.contract.sha256()
            || inputs.original_bytes_sha256().as_str() != fields.input_manifest_sha256
            || inputs.held_out_set() != set
            || profile.profile_sha256().as_str() != fields.reference_policy_sha256
            || !profile.proposed_acceptance_reference()
            || profile.uneven_acceptance() != self.contract.is_uneven()
        {
            return Err(super::Error::approval(
                "native acceptance authority does not bind these exact inputs",
            ));
        }
        profile.verify_inputs(inputs)?;
        self.authorization.verify()
    }
}

/// The candidate54 held-out policies a native acceptance contract may bind.
pub(crate) fn is_contract_policy(identity: &super::types::Sha256) -> bool {
    [
        super::acceptance_reference::FULL54_POLICY_BYTES,
        super::acceptance_reference::OUTER_TWELFTHS_POLICY_BYTES,
    ]
    .iter()
    .any(|bytes| contract::digest(bytes) == *identity)
}
