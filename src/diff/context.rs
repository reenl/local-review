use super::git::ChangedFile;
use crate::protocol::{DiffContextGap, DiffRow, Side};

pub fn gaps(file: &ChangedFile) -> Vec<DiffContextGap> {
    if file.hunks.is_empty() {
        return Vec::new();
    }
    let base: Vec<&str> = file
        .base_text
        .split_inclusive('\n')
        .map(|line| line.strip_suffix('\n').unwrap_or(line))
        .collect();
    let head: Vec<&str> = file
        .head_text
        .split_inclusive('\n')
        .map(|line| line.strip_suffix('\n').unwrap_or(line))
        .collect();
    let mut gaps = Vec::new();
    let mut base_end = 0;
    let mut head_end = 0;
    for (index, hunk) in file.hunks.iter().enumerate() {
        let base_start = usize::try_from(hunk.base_start.saturating_sub(1)).unwrap_or_default();
        let head_start = usize::try_from(hunk.head_start.saturating_sub(1)).unwrap_or_default();
        let rows = rows_between(&base, &head, base_end..base_start, head_end..head_start);
        if !rows.is_empty() {
            gaps.push(DiffContextGap {
                before_hunk: i32::try_from(index).unwrap_or(i32::MAX),
                rows,
            });
        }
        base_end = hunk
            .rows
            .iter()
            .filter_map(|row| row.base_line)
            .filter_map(|line| usize::try_from(line).ok())
            .max()
            .unwrap_or(base_end);
        head_end = hunk
            .rows
            .iter()
            .filter_map(|row| row.head_line)
            .filter_map(|line| usize::try_from(line).ok())
            .max()
            .unwrap_or(head_end);
    }
    let rows = rows_between(&base, &head, base_end..base.len(), head_end..head.len());
    if !rows.is_empty() {
        gaps.push(DiffContextGap {
            before_hunk: i32::try_from(file.hunks.len()).unwrap_or(i32::MAX),
            rows,
        });
    }
    gaps
}

fn rows_between(
    base: &[&str],
    head: &[&str],
    old: std::ops::Range<usize>,
    new: std::ops::Range<usize>,
) -> Vec<DiffRow> {
    if old.len() != new.len() {
        return Vec::new();
    }
    let Some(base) = base.get(old.clone()) else {
        return Vec::new();
    };
    let Some(head) = head.get(new.clone()) else {
        return Vec::new();
    };
    if base != head {
        return Vec::new();
    }
    base.iter()
        .enumerate()
        .map(|(index, text)| DiffRow {
            old_line: i32::try_from(old.start + index + 1).ok(),
            new_line: i32::try_from(new.start + index + 1).ok(),
            side: Side::Head.into(),
            text: (*text).to_owned(),
        })
        .collect()
}
