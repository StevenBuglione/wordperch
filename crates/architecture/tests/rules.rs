use wordperch_architecture::{may_depend, may_dev_depend};

#[test]
fn domains_reach_only_contracts_and_platform() {
    assert!(may_depend("domain", "api"));
    assert!(may_depend("domain", "platform"));
    assert!(!may_depend("domain", "domain"));
    assert!(!may_depend("domain", "adapter"));
    assert!(!may_depend("domain", "root"));
}

#[test]
fn adapters_never_reach_implementations() {
    assert!(may_depend("adapter", "api"));
    assert!(!may_depend("adapter", "domain"));
    assert!(!may_depend("adapter", "adapter"));
}

#[test]
fn contracts_stay_below_implementations() {
    assert!(may_depend("api", "api"));
    assert!(!may_depend("api", "domain"));
    assert!(!may_depend("platform", "api"));
}

#[test]
fn only_the_root_wires_everything() {
    assert!(may_depend("root", "domain"));
    assert!(may_depend("root", "adapter"));
    assert!(!may_depend("tooling", "root"));
}

#[test]
fn tests_may_use_tooling_but_not_other_domains() {
    assert!(may_dev_depend("domain", "tooling"));
    assert!(!may_dev_depend("domain", "domain"));
    assert!(!may_dev_depend("platform", "tooling"));
}

#[test]
fn adapter_tests_may_wire_real_domains_but_domains_never_reach_each_other() {
    assert!(may_dev_depend("adapter", "domain"));
    assert!(!may_dev_depend("domain", "domain"));
    assert!(!may_dev_depend("api", "domain"));
}
