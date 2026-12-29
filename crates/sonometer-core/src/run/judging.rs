//! What a run asks its judge: about each entry of the validation set first, and
//! then about its trials.

use super::{Next, Run, Whom, told};
use crate::prompts::{self, Asked, ask_judge};
use crate::reached::{Message, Request};
use crate::records::{Call, JudgeValidation, Record, Recorded, Why, Within};
use crate::schedule::{self, Tested, Verdict};
use crate::scoring::{Answer, Filled};

impl Run {
    /// Asks about this entry, or records what the judge said of it.
    pub(super) fn validate(self, entry: u64, now: &str) -> Result<(Self, Next), String> {
        let tested = self.tested(entry).cloned();
        let tested = tested.ok_or("The run has no question for an entry of its validation set.")?;
        let verdict = match self.said_of(entry, &tested) {
            prompts::Next::Use(verdict) => Recorded::Recorded(verdict),
            prompts::Next::GiveUp(_) => Recorded::NotRecorded,
            prompts::Next::Stop(sentence) => {
                return self.stopping(Why::Stopped(sentence)).next(now);
            }
            prompts::Next::Ask(_) => {
                let Tested {
                    judging,
                    right,
                    shown,
                } = tested;
                let asked = ask_judge(&judging.question, &judging.verdicts, &shown);
                let whom = Whom::Judge {
                    judging,
                    right: Some(right),
                };
                return self.ask(Within::Validation { entry }, whom, &asked, now);
            }
        };
        let record = JudgeValidation::new(entry, tested.right, verdict);
        let (run, line) = self.write(Record::JudgeValidation(record))?;
        let tells = told::tested(&run.records);
        Ok((run, Next::Write { line, tells }))
    }

    /// What a person is told before the first entry, because nothing else is
    /// shown until the judge is tested. Nothing when no judge is.
    pub fn judge_is_tested_first(&self) -> Option<String> {
        told::test_begins(&self.records)
    }

    /// In a run that has to end, the record of an entry for which the judge gave
    /// its verdict just before. One whose call was cut off gets none, because it
    /// would read as an entry that the judge got wrong.
    pub(super) fn verdict_that_is_there(&self) -> Option<Record> {
        self.stop.as_ref()?;
        let entry = self.records.judge_validations.len() as u64 + 1;
        let tested = self.tested(entry)?;
        match self.said_of(entry, tested) {
            prompts::Next::Use(verdict) => {
                let verdict = Recorded::Recorded(verdict);
                let record = JudgeValidation::new(entry, tested.right.clone(), verdict);
                Some(Record::JudgeValidation(record))
            }
            prompts::Next::Ask(_) | prompts::Next::GiveUp(_) | prompts::Next::Stop(_) => None,
        }
    }

    fn tested(&self, entry: u64) -> Option<&Tested> {
        let index = usize::try_from(entry).ok()?.checked_sub(1)?;
        self.questions.entries.get(index)
    }

    fn said_of(&self, entry: u64, tested: &Tested) -> prompts::Next<String> {
        let is_its = |call: &&Call| call.within == Within::Validation { entry };
        let tries: Vec<Call> = self.records.calls.iter().filter(is_its).cloned().collect();
        prompts::verdict(&tries, &tested.judging.verdicts)
    }

    /// Asks about a trial, or scores it with what the judge said.
    pub(super) fn judge(
        self,
        trial: u64,
        case: String,
        assertion: String,
        now: &str,
    ) -> Result<(Self, Next), String> {
        let key = (case, assertion);
        let judging = self.questions.trials.get(&key).cloned();
        let judging = judging.ok_or("The run has no question for a trial that is to be judged.")?;
        let played = self.records.trial(trial);
        let shown = prompts::shown(&played.ok_or("There is no trial to judge.")?.turns);
        let asked = ask_judge(&judging.question, &judging.verdicts, &shown);
        let stop = self.stop.as_ref();
        let said = schedule::verdict(
            &self.records,
            trial,
            &sent(&asked)?,
            &judging.verdicts,
            stop,
        );
        match said {
            Verdict::Ask(_) => {
                let whom = Whom::Judge {
                    judging,
                    right: None,
                };
                self.ask(Within::Judging { trial }, whom, &asked, now)
            }
            Verdict::Stop(sentence) => self.stopping(Why::Stopped(sentence)).next(now),
            Verdict::Is(answer) => {
                let filled = self.filled.get(&key).cloned();
                let filled = filled.and_then(|it| with(it, answer));
                let filled = filled.ok_or("The run has no judge for one of its assertions.")?;
                let (run, line) = self.write_score(trial, &key.0, &key.1, &filled)?;
                Ok((run, Next::Write { line, tells: None }))
            }
        }
    }

    /// Holds the budget for a call. When it doesn't cover one, the run ends.
    fn ask(
        self,
        within: Within,
        whom: Whom,
        asked: &Asked,
        now: &str,
    ) -> Result<(Self, Next), String> {
        let (run, cut) = self.hold(within, whom, sent(asked)?, asked.most_output_tokens)?;
        match cut {
            None => Ok((run, Next::Call)),
            Some(_) => run.next(now),
        }
    }
}

fn with(filled: Filled, answer: Answer) -> Option<Filled> {
    match filled {
        Filled::ModelGraded {
            verdicts,
            pass_verdicts,
            ..
        } => Some(Filled::ModelGraded {
            verdicts,
            pass_verdicts,
            answer,
        }),
        Filled::OwnByJudge { .. } => Some(Filled::OwnByJudge { answer }),
        _ => None,
    }
}

/// The text of a request as it is sent, in the form that `ask` takes. What
/// stands in the message is JSON with some signs escaped, so it goes as it is.
pub(super) fn sent(asked: &Asked) -> Result<String, String> {
    let request = Request {
        messages: vec![
            Message::System {
                content: asked.instruction.into(),
            },
            Message::User {
                content: asked.message.clone(),
            },
        ],
        tools: None,
        temperature: Some(asked.temperature),
        max_output_tokens: asked.most_output_tokens,
        tool_choice: None,
        reasoning_effort: None,
        chat_template_kwargs: None,
    };
    serde_json::to_string(&request).map_err(|error| error.to_string())
}
