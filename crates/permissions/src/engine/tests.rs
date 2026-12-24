use wordperch_permissions_api::{Administration, Ask, Permission, Person, Role, SignedIn, Switches, Through};

use super::situation::Situation;
use super::{Engine, POLICIES, SCHEMA};

#[test]
fn a_policy_that_does_not_fit_the_schema_is_refused() {
    for policy in [
        r#"permit (principal, action == WordPerch::Action::"Fly", resource);"#,
        r"permit (principal is WordPerch::Person, action, resource) when { principal.owner };",
        r"permit (principal, action, resource) when { context.through == true };",
        "permit (principal, action, resource",
    ] {
        assert!(Engine::new(SCHEMA, policy).is_err(), "{policy}");
    }
}

#[test]
fn a_schema_without_every_permission_is_refused() {
    let schema = SCHEMA.replace("ManagePeople, ", "");
    let problem = Engine::new(&schema, "").err().unwrap_or_default();
    assert!(problem.contains("ManagePeople"), "{problem}");
}

#[test]
fn without_policies_nothing_is_allowed() {
    let engine = Engine::new(SCHEMA, "").unwrap_or_else(|problem| unreachable!("{problem}"));
    let who = SignedIn {
        person: Some(Person {
            id: "ann".into(),
            role: Role::Admin,
            switches: Switches::ON,
            libraries: None,
        }),
        through: Through::App,
        administration: Administration::Confirmed,
    };
    for permission in Permission::ALL {
        let situation = Situation::of(&Ask::own(&who, permission));
        assert_eq!(engine.decide(&situation), Ok(false), "{permission:?}");
        assert_eq!(engine.remembered(situation), Ok(false), "{permission:?}");
        assert_eq!(engine.remembered(situation), Ok(false), "{permission:?} again");
    }
}

#[test]
fn every_policy_has_a_name() {
    let policies = POLICIES.concat();
    let rules = policies
        .lines()
        .filter(|line| line.starts_with("permit") || line.starts_with("forbid"))
        .count();
    assert_eq!(policies.matches("@id(\"").count(), rules);
}
