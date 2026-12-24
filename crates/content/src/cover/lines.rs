#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Lines {
    pub(super) count: usize,
    pub(super) even: f64,
    pub(super) letters: f64,
}

fn sorted(values: &[f64]) -> Vec<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted
}

fn part_of(sorted: &[f64], hundredths: usize) -> f64 {
    sorted.get(sorted.len() * hundredths / 100).copied().unwrap_or_default()
}

fn number(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::MAX, f64::from)
}

fn middle(values: &[usize]) -> usize {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    sorted.get(sorted.len() / 2).copied().unwrap_or_default()
}

impl Lines {
    pub(super) fn of(rows: &[f64]) -> Self {
        let ground = part_of(&sorted(rows), 97);
        let ink: Vec<f64> = rows.iter().map(|row| (ground - row).max(0.0)).collect();
        let level = part_of(&sorted(&ink), 85) * 0.45;
        if level < 1.0 {
            return Self::default();
        }
        let (mut starts, mut heights, mut from) = (Vec::new(), Vec::new(), None);
        for (y, inked) in ink.iter().map(|ink| *ink > level).chain([false]).enumerate() {
            match (inked, from) {
                (true, None) => from = Some(y),
                (false, Some(start)) => {
                    starts.push(start);
                    heights.push(y - start);
                    from = None;
                }
                _ => {}
            }
        }
        let gaps: Vec<usize> = starts
            .iter()
            .zip(starts.iter().skip(1))
            .map(|(before, after)| after - before)
            .collect();
        if gaps.is_empty() {
            return Self {
                count: starts.len(),
                ..Self::default()
            };
        }
        let usual = middle(&gaps);
        let near = gaps
            .iter()
            .filter(|gap| number(gap.abs_diff(usual)) <= number(usual).mul_add(0.15, 1.0))
            .count();
        Self {
            count: starts.len(),
            even: number(near) / number(gaps.len()),
            letters: number(middle(&heights)) / number(rows.len()),
        }
    }
}
