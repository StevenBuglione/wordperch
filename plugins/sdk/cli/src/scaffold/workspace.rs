use std::fs;
use std::path::Path;

pub(super) const MANIFEST: &str = "plugins/Cargo.toml";
const OPENS: &str = "members = [";

fn matches(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((before, after)) => name.strip_prefix(before).is_some_and(|rest| {
            rest.char_indices()
                .map(|(at, _)| at)
                .chain([rest.len()])
                .any(|at| rest.get(at..).is_some_and(|rest| matches(after, rest)))
        }),
    }
}

fn covers(pattern: &str, member: &str) -> bool {
    let (pattern, member): (Vec<_>, Vec<_>) = (pattern.split('/').collect(), member.split('/').collect());
    pattern.len() == member.len() && pattern.iter().zip(&member).all(|(one, name)| matches(one, name))
}

pub(super) fn joined(root: &Path, member: &str) -> Result<Option<String>, String> {
    let path = root.join(MANIFEST);
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let line = text
        .lines()
        .find(|line| line.starts_with(OPENS) && line.ends_with(']'))
        .ok_or("plugins/Cargo.toml has no one-line `members = [...]` to add the plugin to")?;
    let listed = line.trim_start_matches(OPENS).trim_end_matches(']');
    let members: Vec<&str> = listed.split(',').map(|one| one.trim().trim_matches('"')).collect();
    if members.iter().any(|pattern| covers(pattern, member)) {
        return Ok(None);
    }
    let longer = format!("{OPENS}{}, \"{member}\"]", listed.trim().trim_end_matches(','));
    Ok(Some(text.replacen(line, &longer, 1)))
}
