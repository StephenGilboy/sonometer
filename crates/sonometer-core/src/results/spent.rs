//! The tokens and the cost of a run, from its calls.

use super::{Cost, RoleTokens};
use crate::budget::{self, Spent, Used, actual_cost};
use crate::catalogue::Role;
use crate::records::{Call, CameBack, Model, Recorded, Records};
use crate::repository::Prices;
use std::collections::BTreeMap;

pub(super) fn tokens(records: &Records) -> BTreeMap<Role, RoleTokens> {
    let mut roles: BTreeMap<Role, RoleTokens> = BTreeMap::new();
    for call in &records.calls {
        let sums = roles.entry(call.role).or_default();
        match spent(call) {
            Spent::Nothing => {}
            Spent::Bound(_) => sums.calls_without_tokens += 1,
            Spent::Reported(tokens) => {
                sums.input = sums.input.saturating_add(tokens.input);
                sums.output = sums.output.saturating_add(tokens.output);
                match tokens.cached_input {
                    Some(cached) => sums.cached_input = sums.cached_input.saturating_add(cached),
                    None => sums.calls_without_cached_input += 1,
                }
            }
        }
    }
    roles
}

pub(super) fn cost(records: &Records, prices: &Prices) -> Cost {
    let roles = &records.run.configuration.roles;
    let used = |call| used(call, roles);
    let calls: Vec<Used> = records.calls.iter().map(used).collect();
    let cost = actual_cost(&calls, prices);
    let is_whole = records.end.is_some();
    Cost {
        dollars: match cost.dollars {
            Some(dollars) if is_whole => Recorded::Recorded(dollars),
            Some(_) | None => Recorded::NotRecorded,
        },
        at_least: cost.at_least,
        cached_input_not_reported: cost.cached_input_not_reported as u64,
    }
}

fn used<'a>(call: &'a Call, roles: &'a BTreeMap<Role, Model>) -> Used<'a> {
    Used {
        // No price is for a provider without a name, so a role that the run
        // doesn't have leaves the cost not recorded.
        provider: roles.get(&call.role).map_or("", |it| &it.provider),
        // What another model answered isn't at the price of the one asked.
        model: match &call.model_answered {
            Recorded::Recorded(answered) => answered,
            Recorded::NotRecorded => &call.model_asked,
        },
        spent: spent(call),
    }
}

/// `read` lets no tokens through that the budget wouldn't believe.
fn spent(call: &Call) -> Spent {
    match (call.came_back, &call.tokens) {
        (CameBack::NotTaken, _) => Spent::Nothing,
        (_, Recorded::Recorded(tokens)) => Spent::Reported(budget::Tokens {
            input: tokens.input,
            output: tokens.output,
            cached_input: match tokens.cached_input {
                Recorded::Recorded(cached) => Some(cached),
                Recorded::NotRecorded => None,
            },
        }),
        (_, Recorded::NotRecorded) => Spent::Bound(call.held),
    }
}
