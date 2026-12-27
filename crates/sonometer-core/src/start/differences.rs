//! Which lines only one of two texts has.

use serde::Serialize;
use ts_rs::TS;

/// Both lists are empty when the texts have the same lines. Line ends, and
/// whether the last line has one, are no difference: git changes them itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
pub struct Differences {
    pub only_there: Vec<Line>,
    pub only_wanted: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Line {
    /// Its place in its own text, from 1.
    pub number: usize,
    pub text: String,
}

pub fn differences(there: &str, wanted: &str) -> Differences {
    let there: Vec<&str> = there.lines().collect();
    let wanted: Vec<&str> = wanted.lines().collect();
    let in_common = in_common(&there, &wanted);
    let (mut only_there, mut only_wanted) = (Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    while i < there.len() || j < wanted.len() {
        if i < there.len() && j < wanted.len() && there[i] == wanted[j] {
            (i, j) = (i + 1, j + 1);
        } else if j == wanted.len()
            || (i < there.len() && in_common[i + 1][j] >= in_common[i][j + 1])
        {
            only_there.push(line(&there, i));
            i += 1;
        } else {
            only_wanted.push(line(&wanted, j));
            j += 1;
        }
    }
    Differences {
        only_there,
        only_wanted,
    }
}

fn line(lines: &[&str], index: usize) -> Line {
    Line {
        number: index + 1,
        text: lines[index].into(),
    }
}

/// How many lines the rests of the two texts can have in common, in order,
/// from each line of the one and of the other.
fn in_common(there: &[&str], wanted: &[&str]) -> Vec<Vec<usize>> {
    let mut counts = vec![vec![0; wanted.len() + 1]; there.len() + 1];
    for i in (0..there.len()).rev() {
        for j in (0..wanted.len()).rev() {
            counts[i][j] = if there[i] == wanted[j] {
                counts[i + 1][j + 1] + 1
            } else {
                counts[i + 1][j].max(counts[i][j + 1])
            };
        }
    }
    counts
}
