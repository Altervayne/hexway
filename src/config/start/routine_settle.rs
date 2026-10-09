//! Settling routines once every record is read: each routine gets its steps
//! in the order they run (by `order`, then by place in the file) and its
//! fingerprint over its own text and theirs, and is set aside when any step
//! cannot be used, a command or hive a step names is missing, or a step's
//! lines cannot be read. A step whose routine does not exist is reported
//! alone. A member a step names, or a `finish_on` step, that the file does not
//! hold is reported and ignored.

// -- Crate Imports --
use super::problem::StartProblem;
use super::routine::StepRecord;
use super::runnable::StepRun;
use super::{StartRecordSink, StartRecords};
use crate::config::trust::fingerprint_of;

/// Count, order and fingerprint each routine's steps, and set a routine aside
/// when one of them cannot be used.
pub(super) fn settle_routines(
    records: &mut StartRecords,
    mut steps: Vec<StepRecord>,
    broken_steps: Vec<(String, String, usize)>,
    sink: &mut StartRecordSink<'_>,
) {
    steps.sort_by_key(|step| {
        (
            step.order.is_none(),
            step.order.unwrap_or(0),
            step.line_number,
        )
    });
    let mut texts: Vec<(String, Vec<String>)> = records
        .routines
        .iter()
        .map(|routine| (routine.id.clone(), vec![routine.canonical.clone()]))
        .collect();
    for step in steps {
        let step_name = format!("routine_step.{}.{}", step.routine, step.id);
        let Some(routine) = records
            .routines
            .iter_mut()
            .find(|routine| routine.id == step.routine)
        else {
            let owner = format!("routine.{}", step.routine);
            sink.problem_at(
                step.line_number,
                &step_name,
                StartProblem::OrphanStep { routine: owner },
            );
            continue;
        };
        routine.step_count += 1;
        if let Some((_, routine_texts)) = texts.iter_mut().find(|(id, _)| *id == routine.id) {
            let position = routine_texts.len();
            routine_texts.push(format!("[step {position}]\n{}", step.canonical));
        }
        let holds = |name: &str| {
            records
                .span_names
                .iter()
                .any(|held| held.eq_ignore_ascii_case(name))
        };
        let missing_command = step
            .command
            .as_ref()
            .filter(|command| !records.commands.iter().any(|known| &known.id == *command))
            .map(|command| StartProblem::BadExecutableValue {
                key: format!("target (command.{command} is missing or not used)"),
            });
        let missing_hive = match &step.verdict {
            Ok(typed) => match &typed.run {
                StepRun::Hive(id) if !holds(&format!("hive.{id}")) => {
                    Some(StartProblem::Dangling {
                        key: "target",
                        value: format!("hive.{id}"),
                    })
                }
                _ => None,
            },
            Err(_) => None,
        };
        let missing = missing_command.or(missing_hive);
        let problem = match step.verdict {
            Ok(mut typed) if missing.is_none() => {
                if let Some(member) = typed.member.take() {
                    if holds(&member) {
                        typed.member = Some(member);
                    } else {
                        let dangling = StartProblem::Dangling {
                            key: "member",
                            value: member,
                        };
                        sink.problem_at(step.line_number, &step_name, dangling);
                    }
                }
                routine.steps.push(typed);
                continue;
            }
            Ok(_) => missing,
            Err(problem) => Some(problem),
        };
        if let Some(problem) = problem {
            sink.problem_at(step.line_number, &step_name, problem);
            if routine.usable {
                routine.usable = false;
                let line = step.line_number;
                let record = format!("routine.{}", routine.id);
                sink.problem_at(
                    line,
                    &record,
                    StartProblem::RoutineStepUnusable { step: step.id },
                );
            }
        }
    }
    for (routine_id, step_name, line_number) in broken_steps {
        if let Some(routine) = records
            .routines
            .iter_mut()
            .find(|routine| routine.id == routine_id)
        {
            routine.step_count += 1;
            routine.usable = false;
            let record = format!("routine.{}", routine.id);
            let step = step_name.rsplit('.').next().unwrap_or_default().to_owned();
            sink.problem_at(
                line_number,
                &record,
                StartProblem::RoutineStepUnusable { step },
            );
        }
    }
    for routine in &mut records.routines {
        if let Some((_, routine_texts)) = texts.iter().find(|(id, _)| *id == routine.id) {
            routine.fingerprint = fingerprint_of(routine_texts);
        }
        if !routine.usable {
            routine.steps.clear();
        }
        let dangling_finish = routine.finish_on.as_ref().filter(|finish| {
            routine.usable && !routine.steps.iter().any(|step| step.id == **finish)
        });
        if let Some(finish) = dangling_finish.cloned() {
            let record = format!("routine.{}", routine.id);
            sink.problem_at(
                routine.line_number,
                &record,
                StartProblem::Dangling {
                    key: "finish_on",
                    value: finish,
                },
            );
            routine.finish_on = None;
        }
    }
}
