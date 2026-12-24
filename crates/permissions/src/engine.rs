mod situation;

use std::collections::{HashMap, HashSet};
use std::fmt::Display;
use std::sync::{LazyLock, PoisonError, RwLock};

use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityId, EntityTypeName, EntityUid, PolicySet, Request,
    RestrictedExpression, Schema, ValidationMode, Validator,
};
use wordperch_permissions_api::{Administration, Ask, Permission, Role, Switches};

use situation::{Means, Situation, Whose};

pub(crate) const SCHEMA: &str = include_str!("../policies/wordperch.cedarschema");
const POLICIES: [&str; 3] = [
    include_str!("../policies/reader.cedar"),
    include_str!("../policies/admin.cedar"),
    include_str!("../policies/programs.cedar"),
];

static ENGINE: LazyLock<Result<Engine, String>> = LazyLock::new(|| Engine::new(SCHEMA, &POLICIES.concat()));

pub(crate) fn ready() -> Result<(), String> {
    ENGINE.as_ref().map(|_| ()).map_err(Clone::clone)
}

pub(crate) fn allows(ask: &Ask<'_>) -> bool {
    ENGINE
        .as_ref()
        .is_ok_and(|engine| engine.remembered(Situation::of(ask)).is_ok_and(|allowed| allowed))
}

const MYSELF: &str = "myself";
const SOMEONE_ELSE: &str = "someone-else";
const GIVEN: &str = "given";
const NOT_GIVEN: &str = "not-given";
const THIS: &str = "this";

struct Types {
    action: EntityTypeName,
    role: EntityTypeName,
    person: EntityTypeName,
    program: EntityTypeName,
    library: EntityTypeName,
    server: EntityTypeName,
}

pub(crate) struct Engine {
    authorizer: Authorizer,
    schema: Schema,
    policies: PolicySet,
    fixed: Entities,
    types: Types,
    decided: RwLock<HashMap<Situation, bool>>,
}

fn said(problem: impl Display) -> String {
    problem.to_string()
}

fn uid(kind: &EntityTypeName, id: &str) -> EntityUid {
    EntityUid::from_type_name_and_id(kind.clone(), EntityId::new(id))
}

fn text(value: &str) -> RestrictedExpression {
    RestrictedExpression::new_string(value.to_owned())
}

impl Types {
    fn new() -> Result<Self, String> {
        let named = |name: &str| format!("WordPerch::{name}").parse::<EntityTypeName>().map_err(said);
        Ok(Self {
            action: named("Action")?,
            role: named("Role")?,
            person: named("Person")?,
            program: named("Program")?,
            library: named("Library")?,
            server: named("Server")?,
        })
    }

    fn roles(&self) -> Result<[Entity; 2], String> {
        let reader = uid(&self.role, Role::Reader.name());
        let admin = uid(&self.role, Role::Admin.name());
        Ok([
            Entity::new(reader.clone(), HashMap::new(), HashSet::new()).map_err(said)?,
            Entity::new(admin, HashMap::new(), HashSet::from([reader])).map_err(said)?,
        ])
    }

    fn person(&self, role: Role, switches: Switches, whose: Whose) -> Result<Entity, String> {
        let given = [GIVEN].into_iter().filter(|_| whose == Whose::GivenLibrary);
        let every = !matches!(whose, Whose::GivenLibrary | Whose::OtherLibrary);
        let facts = HashMap::from(
            [
                ("download", RestrictedExpression::new_bool(switches.download)),
                ("upload", RestrictedExpression::new_bool(switches.upload)),
                ("details", RestrictedExpression::new_bool(switches.details)),
                ("ai", RestrictedExpression::new_bool(switches.ai)),
                ("everyLibrary", RestrictedExpression::new_bool(every)),
                (
                    "libraries",
                    RestrictedExpression::new_set(
                        given.map(|id| RestrictedExpression::new_entity_uid(uid(&self.library, id))),
                    ),
                ),
            ]
            .map(|(name, value)| (name.to_owned(), value)),
        );
        Entity::new(
            uid(&self.person, MYSELF),
            facts,
            HashSet::from([uid(&self.role, role.name())]),
        )
        .map_err(said)
    }

    fn resource(&self, whose: Whose) -> EntityUid {
        match whose {
            Whose::Server => uid(&self.server, THIS),
            Whose::Mine => uid(&self.person, MYSELF),
            Whose::Theirs => uid(&self.person, SOMEONE_ELSE),
            Whose::EveryLibrary | Whose::GivenLibrary => uid(&self.library, GIVEN),
            Whose::OtherLibrary => uid(&self.library, NOT_GIVEN),
        }
    }
}

const fn through(means: Means) -> &'static str {
    match means {
        Means::App => "app",
        Means::Tv => "tv",
        Means::ReadingApp => "reading-app",
        Means::Agent => "agent",
        Means::Key(_) => "key",
    }
}

fn context(situation: &Situation) -> Result<Context, String> {
    let administration = situation.administration;
    Context::from_pairs(
        [
            ("through", text(through(situation.means))),
            (
                "confirmed",
                RestrictedExpression::new_bool(administration == Administration::Confirmed),
            ),
            (
                "serverCode",
                RestrictedExpression::new_bool(administration == Administration::ServerCode),
            ),
            ("scope", text(situation.scope.map_or("", |scope| scope.name()))),
            (
                "scopes",
                RestrictedExpression::new_set(situation.means.scopes().map(|scope| text(scope.name()))),
            ),
        ]
        .map(|(name, value)| (name.to_owned(), value)),
    )
    .map_err(said)
}

impl Engine {
    pub(crate) fn new(schema: &str, policies: &str) -> Result<Self, String> {
        let (schema, _) = Schema::from_cedarschema_str(schema).map_err(said)?;
        let policies: PolicySet = policies.parse().map_err(said)?;
        let checked = Validator::new(schema.clone()).validate(&policies, ValidationMode::Strict);
        if !checked.validation_passed_without_warnings() {
            let problems: Vec<String> = checked
                .validation_errors()
                .map(ToString::to_string)
                .chain(checked.validation_warnings().map(ToString::to_string))
                .collect();
            return Err(problems.join("\n"));
        }
        let types = Types::new()?;
        for permission in Permission::ALL {
            let action = uid(&types.action, permission.name());
            if !schema.actions().any(|known| *known == action) {
                return Err(format!("the schema has no action for {}", permission.name()));
            }
        }
        let fixed = schema
            .action_entities()
            .map_err(said)?
            .add_entities(types.roles()?, Some(&schema))
            .map_err(said)?;
        Ok(Self {
            authorizer: Authorizer::new(),
            schema,
            policies,
            fixed,
            types,
            decided: RwLock::default(),
        })
    }

    fn remembered(&self, situation: Situation) -> Result<bool, String> {
        let decided = self.decided.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(&answer) = decided.get(&situation) {
            return Ok(answer);
        }
        drop(decided);
        let answer = self.decide(&situation)?;
        self.decided
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(situation, answer);
        Ok(answer)
    }

    fn decide(&self, situation: &Situation) -> Result<bool, String> {
        let types = &self.types;
        let action = uid(&types.action, situation.permission.name());
        let (principal, entities) = match situation.person {
            Some((role, switches)) => (
                uid(&types.person, MYSELF),
                self.fixed
                    .clone()
                    .add_entities([types.person(role, switches, situation.whose)?], Some(&self.schema))
                    .map_err(said)?,
            ),
            None => (uid(&types.program, THIS), self.fixed.clone()),
        };
        let resource = types.resource(situation.whose);
        let request =
            Request::new(principal, action, resource, context(situation)?, Some(&self.schema)).map_err(said)?;
        let answer = self.authorizer.is_authorized(&request, &self.policies, &entities);
        Ok(answer.decision() == Decision::Allow && answer.diagnostics().errors().next().is_none())
    }
}

#[cfg(test)]
mod tests;
