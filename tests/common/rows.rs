use review::DiffFile;
use review::Side;

pub fn in_order(file: &DiffFile) -> Vec<(Option<i32>, Option<i32>, Side, String)> {
    file.hunks
        .iter()
        .flat_map(|hunk| {
            hunk.rows
                .iter()
                .map(|row| (row.old_line, row.new_line, row.side(), row.text.clone()))
        })
        .collect()
}
