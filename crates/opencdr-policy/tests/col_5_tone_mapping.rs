//! COL-5 in 0.1.x (owner decision #258): `tone_mapping` accepts only `none`. The HDR mappings are reserved and a usage
//! error naming `none`, before any input is read, and an unknown spelling is an ordinary unknown value.

use opencdr_policy::{Policy, ToneMapping, UsageError, UsageReason};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn usage(tone: &str) -> Result<UsageError, String> {
    match Policy::from_pairs([("kind", "image"), ("tone_mapping", tone)]) {
        Err(error) => Ok(error),
        Ok(policy) => Err(format!("{tone} built a policy: {policy:?}")),
    }
}

#[test]
fn col_5_each_reserved_tone_mapping_is_a_usage_error_naming_none() -> TestResult {
    for reserved in ["bt2408", "reinhard", "clip"] {
        let error = usage(reserved)?;
        if error.reason() != UsageReason::ToneMappingReserved {
            return Err(format!("{reserved}: reason {:?}", error.reason()).into());
        }
        if error.key() != Some("tone_mapping") || error.valid() != ["none"] {
            return Err(format!(
                "{reserved}: key {:?}, valid {:?}",
                error.key(),
                error.valid()
            )
            .into());
        }
        if error.echoed() != Some(reserved) {
            return Err(format!("{reserved}: echoed {:?}", error.echoed()).into());
        }
    }
    Ok(())
}

#[test]
fn col_5_an_unknown_tone_mapping_is_not_reserved() -> TestResult {
    let error = usage("hable")?;
    if error.reason() != UsageReason::UnknownValue {
        return Err(format!("hable: reason {:?}", error.reason()).into());
    }
    Ok(())
}

#[test]
fn col_5_none_is_the_only_tone_mapping_and_the_default() -> TestResult {
    let explicit = Policy::from_pairs([("kind", "image"), ("tone_mapping", "none")])?;
    let default = Policy::from_pairs([("kind", "image")])?;
    if explicit.tone_mapping() != ToneMapping::None || default.tone_mapping() != ToneMapping::None {
        return Err("the tone mapping is not none".into());
    }
    Ok(())
}
