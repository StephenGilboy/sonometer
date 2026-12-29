//! Which tool a script asks the target's adapter for.

use super::Run;
use crate::catalogue::Role;
use crate::reached::{self, Tool};
use crate::records::{Call, Recorded, Within};
use crate::scripts;

impl Run {
    /// The tool that this call to the target asks for, when it is to ask for one.
    /// `scored_for` holds the ids of the cases that the trial counts for.
    pub(super) fn tool(
        &self,
        case: &str,
        scored_for: &[String],
        within: Within,
        request: &str,
    ) -> Result<Option<String>, String> {
        let offered = offered(request)?;
        let its = |it: &&Call| it.within == within && it.role == Role::Target;
        let mut earlier = self.records.calls.iter().rev().take_while(its);
        let wanted = self.wanted(case, scored_for);
        let tool = scripts::tool(&offered, wanted, earlier.any(asked_for_one));
        Ok(tool.map(str::to_string))
    }

    /// What `looks_up` named for a trial. A control has the tool of the case that
    /// it covers, and a reference case that of the first case whose cost goes by
    /// it, so that the two sides look up the same.
    fn wanted(&self, case: &str, scored_for: &[String]) -> Option<&str> {
        let goes_by_it = |id: &&String| {
            let of_case = self.records.run.case(id);
            let mut all = of_case.iter().flat_map(|it| &it.assertions);
            all.any(|it| it.reference.as_deref() == Some(case))
        };
        let tools = &self.texts.tools;
        let mut others = self.records.run.cases.iter().map(|it| &it.id);
        let its = match scored_for {
            [] => others.find(goes_by_it).and_then(|id| tools.get(id)),
            ids => ids.iter().find_map(|id| tools.get(id)),
        };
        its.map(String::as_str)
    }

    /// The tool that `looks_up` named for a trial, when its calls offered tools
    /// and never that one, and no trial before it was told of the same. It is only
    /// said of a case's own trial. A control and a reference case have the name of
    /// another case, and may rightly be offered less.
    pub(super) fn never_offered(
        &self,
        case: &str,
        calls: &[Call],
    ) -> Result<Option<String>, String> {
        let Some(wanted) = self.texts.tools.get(case) else {
            return Ok(None);
        };
        if self.never_offered.iter().any(|(_, name)| name == wanted) {
            return Ok(None);
        }
        let mut has_tools = false;
        for call in calls.iter().filter(|it| it.role == Role::Target) {
            let offered = offered(&call.request)?;
            if offered.iter().any(|name| name == wanted) {
                return Ok(None);
            }
            has_tools |= !offered.is_empty();
        }
        Ok(has_tools.then(|| wanted.to_string()))
    }
}

/// What a person is told of such a name.
pub(super) fn sentence(name: &str) -> String {
    format!(
        "The adapter's `looks_up` names the tool `{name}`, and no call of this trial offered it. A script then asks for the first tool that is offered. Correct the name."
    )
}

fn offered(request: &str) -> Result<Vec<String>, String> {
    let tools = reached::request(request)?.tools.unwrap_or_default();
    let names = tools.into_iter();
    let names = names.map(|Tool::Function { function }| function.name);
    Ok(names.collect())
}

fn asked_for_one(call: &Call) -> bool {
    matches!(&call.reply, Recorded::Recorded(reply) if !reply.tool_calls.is_empty())
}
