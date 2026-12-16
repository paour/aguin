use std::collections::{HashMap, HashSet};

use crate::threads_db::{Block, Message, Role};

/// The longest text that counts as a remark between two tool uses. Nearly all of them are
/// under 200 characters, and the replies that end a turn are much longer.
const MAX_REMARK_CHARS: usize = 300;
/// A run's title names this many tools.
const MAX_TOOL_NAMES: usize = 4;

/// A block's message seq and position, which keeps its folded state across reloads.
pub type BlockId = (i64, usize);

/// Where a block is: its message's index in the transcript and seq, and its index in the message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    pub message: usize,
    pub seq: i64,
    pub block: usize,
}

impl At {
    pub fn id(self) -> BlockId {
        (self.seq, self.block)
    }
}

/// Something in the transcript that folds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fold {
    /// The run that starts at this block.
    Run(BlockId),
    Block(BlockId),
}

/// Which folds of a thread are open.
#[derive(Default)]
pub struct Folds {
    /// The state of the folds that are not in `changed`.
    open: bool,
    changed: HashSet<Fold>,
}

impl Folds {
    pub fn is_open(&self, fold: Fold) -> bool {
        self.open != self.changed.contains(&fold)
    }

    pub fn set(&mut self, fold: Fold, open: bool) {
        if open == self.open {
            self.changed.remove(&fold);
        } else {
            self.changed.insert(fold);
        }
    }

    pub fn set_all(&mut self, open: bool) {
        self.open = open;
        self.changed.clear();
    }
}

/// The title of a run of agent work.
#[derive(Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub failed: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RowKind {
    Block,
    /// The title that a run of tool calls, thinking and remarks folds into.
    Run(Run),
    /// A block in the run that starts at this block.
    InRun(BlockId),
}

/// One row of the transcript.
#[derive(Debug)]
pub struct Row {
    pub at: At,
    pub kind: RowKind,
    /// Whether the row starts a turn, so that the speaker's name goes above it.
    pub speaker: bool,
    /// Measured when the row was last laid out, so that rows off screen are skipped.
    pub height: Option<f32>,
}

impl Row {
    pub fn is_hidden(&self, folds: &Folds) -> bool {
        matches!(self.kind, RowKind::InRun(run) if !folds.is_open(Fold::Run(run)))
    }

    fn key(&self) -> (BlockId, bool) {
        (self.at.id(), matches!(self.kind, RowKind::Run(_)))
    }
}

/// The transcript's blocks in order, with a title row before each run of two or more blocks of
/// agent work. A lone tool call has a one-line title of its own, so it needs no second one.
pub fn rows(messages: &[Message]) -> Vec<Row> {
    let mut blocks: Vec<(At, &Role, &Block, bool)> = messages
        .iter()
        .enumerate()
        .flat_map(|(index, message)| {
            message.blocks.iter().enumerate().map(move |(block, b)| {
                let at = At {
                    message: index,
                    seq: message.seq,
                    block,
                };
                (at, &message.role, b, is_work(&message.role, b))
            })
        })
        .collect();
    fold_remarks(&mut blocks);
    let mut rows = Vec::with_capacity(blocks.len());
    let mut last_role: Option<&Role> = None;
    for part in blocks.chunk_by(|a, b| a.3 && b.3) {
        let (first, role, ..) = part[0];
        let mut speaker = last_role.is_none_or(|last| !same_speaker(last, role));
        let run = (part.len() > 1).then(|| run(part.iter().map(|(_, _, block, _)| *block)));
        let in_run = run.is_some();
        if let Some(run) = run {
            rows.push(Row {
                at: first,
                kind: RowKind::Run(run),
                speaker: std::mem::take(&mut speaker),
                height: None,
            });
        }
        rows.extend(part.iter().map(|&(at, ..)| Row {
            at,
            kind: if in_run {
                RowKind::InRun(first.id())
            } else {
                RowKind::Block
            },
            speaker,
            height: None,
        }));
        last_role = part.last().map(|(_, role, ..)| *role);
    }
    rows
}

/// Marks the remarks that have a tool use before and after them in the same turn, so that they
/// fold with the work around them. The last text of a turn is its reply and stays in view.
fn fold_remarks(blocks: &mut [(At, &Role, &Block, bool)]) {
    let mut last_tool = None;
    for index in 0..blocks.len() {
        let (_, role, block, work) = blocks[index];
        if work && matches!(block, Block::Tool(_) | Block::Output(_)) {
            if let Some(last) = last_tool {
                for (.., folds) in &mut blocks[last..index] {
                    *folds = true;
                }
            }
            last_tool = Some(index);
        } else if !work && !is_remark(role, block) {
            last_tool = None;
        }
    }
}

/// One short paragraph from the agent.
fn is_remark(role: &Role, block: &Block) -> bool {
    let Block::Text(text) = block else {
        return false;
    };
    let text = text.trim();
    *role == Role::Assistant && !text.contains('\n') && text.chars().nth(MAX_REMARK_CHARS).is_none()
}

/// Keeps the heights of the rows that a reloaded transcript still has.
pub fn keep_heights(rows: &mut [Row], old: &[Row]) {
    let heights: HashMap<_, _> = old.iter().map(|row| (row.key(), row.height)).collect();
    for row in rows {
        row.height = heights.get(&row.key()).copied().flatten();
    }
}

/// What the agent does between its replies. Errors stay in view.
fn is_work(role: &Role, block: &Block) -> bool {
    matches!(role, Role::Assistant | Role::Tool)
        && matches!(
            block,
            Block::Reasoning(_) | Block::Tool(_) | Block::Output(_) | Block::Other(_)
        )
}

/// Tool rows hold outputs, which belong to the agent's turn.
fn same_speaker(a: &Role, b: &Role) -> bool {
    let agent = |role: &Role| matches!(role, Role::Assistant | Role::Tool);
    a == b || (agent(a) && agent(b))
}

fn run<'a>(blocks: impl Iterator<Item = &'a Block>) -> Run {
    let mut names: Vec<(&str, usize)> = Vec::new();
    let (mut calls, mut outputs, mut remarks, mut unknown, mut failed) = (0, 0, 0, 0, 0);
    let mut thinking = false;
    for block in blocks {
        match block {
            Block::Tool(call) => {
                calls += 1;
                failed += usize::from(call.output.as_ref().is_some_and(|output| output.error));
                // MCP tools are named `mcp__server__tool`.
                let name = call.name.rsplit("__").next().unwrap_or_default();
                match names.iter_mut().find(|(known, _)| *known == name) {
                    Some((_, count)) => *count += 1,
                    None => names.push((name, 1)),
                }
            }
            Block::Output(output) => {
                outputs += 1;
                failed += usize::from(output.error);
            }
            Block::Reasoning(_) => thinking = true,
            Block::Text(_) => remarks += 1,
            _ => unknown += 1,
        }
    }
    names.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
    let more = names.len().saturating_sub(MAX_TOOL_NAMES);
    let mut names: Vec<String> = names
        .into_iter()
        .take(MAX_TOOL_NAMES)
        .map(|(name, count)| match count {
            1 => name.to_owned(),
            _ => format!("{name} ×{count}"),
        })
        .collect();
    if more > 0 {
        names.push(format!("{more} more"));
    }
    let mut parts = Vec::new();
    if calls > 0 {
        parts.push(format!(
            "{}: {}",
            count(calls, "tool call"),
            names.join(", ")
        ));
    }
    if outputs > 0 {
        parts.push(count(outputs, "tool output"));
    }
    if remarks > 0 {
        parts.push(count(remarks, "remark"));
    }
    if unknown > 0 {
        parts.push(count(unknown, "unknown block"));
    }
    if thinking {
        parts.push(
            if parts.is_empty() {
                "Thinking"
            } else {
                "thinking"
            }
            .to_owned(),
        );
    }
    Run {
        text: parts.join(" · "),
        failed,
    }
}

fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::threads_db::{ToolCall, ToolOutput};

    fn tool(name: &str, error: bool) -> Block {
        Block::Tool(ToolCall {
            id: String::new(),
            name: name.into(),
            title: name.into(),
            input: String::new(),
            output: Some(ToolOutput {
                error,
                ..ToolOutput::default()
            }),
        })
    }

    fn transcript(blocks: Vec<(Role, Block)>) -> Vec<Message> {
        (1..)
            .zip(blocks)
            .map(|(seq, (role, block))| Message {
                seq,
                timestamp: 0,
                role,
                blocks: vec![block],
            })
            .collect()
    }

    fn text(text: &str) -> Block {
        Block::Text(text.into())
    }

    #[test]
    fn groups_work_between_replies() {
        let messages = transcript(vec![
            (Role::User, text("Fix it")),
            (Role::Assistant, Block::Reasoning(Some(10))),
            (Role::Assistant, tool("Read", false)),
            (Role::Assistant, tool("Bash", true)),
            (Role::Tool, Block::Output(ToolOutput::default())),
            (Role::Assistant, tool("mcp__docs__Bash", false)),
            (Role::Assistant, text("Done.\n\nIt works.")),
            (Role::Assistant, tool("Bash", false)),
            (Role::User, text("Thanks")),
        ]);
        let rows = rows(&messages);
        let kinds: Vec<_> = rows
            .iter()
            .map(|row| {
                let kind = match row.kind {
                    RowKind::Block => "block",
                    RowKind::Run(_) => "run",
                    RowKind::InRun(_) => "in run",
                };
                (row.at.seq, kind, row.speaker)
            })
            .collect();
        assert_eq!(
            kinds,
            [
                (1, "block", true),
                (2, "run", true),
                (2, "in run", false),
                (3, "in run", false),
                (4, "in run", false),
                (5, "in run", false),
                (6, "in run", false),
                (7, "block", false),
                (8, "block", false),
                (9, "block", true),
            ]
        );
        assert_eq!(
            rows[1].kind,
            RowKind::Run(Run {
                text: "3 tool calls: Bash ×2, Read · 1 tool output · thinking".into(),
                failed: 1,
            })
        );
    }

    /// The rows as one letter each: a title, a block in its run, or a block on its own.
    fn shape(blocks: Vec<(Role, Block)>) -> String {
        rows(&transcript(blocks))
            .iter()
            .map(|row| match row.kind {
                RowKind::Block => 'b',
                RowKind::Run(_) => 'T',
                RowKind::InRun(_) => 'r',
            })
            .collect()
    }

    #[test]
    fn folds_remarks_between_tools_only() {
        let say = |words: &str| (Role::Assistant, text(words));
        let call = || (Role::Assistant, tool("Bash", false));
        let think = || (Role::Assistant, Block::Reasoning(None));
        let long = "word ".repeat(100);
        assert_eq!(shape(vec![call(), say("Next."), call()]), "Trrr");
        assert_eq!(
            shape(vec![
                say("First."),
                call(),
                say("Next."),
                think(),
                call(),
                say("Done.")
            ]),
            "bTrrrrb",
            "the first and the last text of the turn stay"
        );
        assert_eq!(shape(vec![call(), say(&long), call()]), "bbb");
        assert_eq!(shape(vec![call(), say("One.\n\nTwo."), call()]), "bbb");
        assert_eq!(
            shape(vec![call(), say("Next."), say(&long), call()]),
            "bbbb",
            "a long text ends the run"
        );
        assert_eq!(
            shape(vec![
                call(),
                say("Done."),
                (Role::User, text("Go on")),
                call()
            ]),
            "bbbb",
            "a turn ends the run"
        );
        assert_eq!(shape(vec![think(), say("Hm."), think()]), "bbb");
    }

    #[test]
    fn run_title_counts_remarks_and_caps_the_tool_names() {
        let names = ["Bash", "Read", "Edit", "Grep", "Glob", "Write", "Bash"];
        let mut blocks: Vec<_> = names.iter().map(|name| tool(name, false)).collect();
        blocks.insert(1, text("Next."));
        assert_eq!(
            run(blocks.iter()).text,
            "7 tool calls: Bash ×2, Read, Edit, Grep, 2 more · 1 remark"
        );
    }

    #[test]
    fn folds_keep_single_changes_until_all_are_set() {
        let (a, b) = (Fold::Run((1, 0)), Fold::Block((1, 0)));
        let mut folds = Folds::default();
        folds.set(a, true);
        assert!(folds.is_open(a) && !folds.is_open(b));
        folds.set_all(true);
        assert!(folds.is_open(a) && folds.is_open(b));
        folds.set(b, false);
        assert!(folds.is_open(a) && !folds.is_open(b));
        folds.set_all(false);
        assert!(!folds.is_open(a) && !folds.is_open(b));
    }

    #[test]
    fn heights_survive_a_call_that_becomes_a_run() {
        let reply = || (Role::Assistant, text("Reply"));
        let call = || (Role::Assistant, tool("Bash", false));
        let mut old = rows(&transcript(vec![reply(), call()]));
        old[0].height = Some(20.0);
        old[1].height = Some(30.0);
        let mut new = rows(&transcript(vec![reply(), call(), call()]));
        keep_heights(&mut new, &old);
        let heights: Vec<_> = new.iter().map(|row| row.height).collect();
        assert_eq!(heights, [Some(20.0), None, Some(30.0), None]);
    }
}
