use wordperch_providers_api::task::AnswerForm;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    SummarySources,
    SummaryTrail,
    SummaryCompare,
    TrailSummary,
    RecallSummarySources,
    SummaryTrailPractice,
    SummarySourcesPractice,
}

impl From<AnswerForm> for Layout {
    fn from(form: AnswerForm) -> Self {
        match form {
            AnswerForm::SummarySources => Self::SummarySources,
            AnswerForm::TrailSummary => Self::TrailSummary,
            AnswerForm::Recall => Self::RecallSummarySources,
            AnswerForm::Compare => Self::SummaryCompare,
            AnswerForm::TrailPractice => Self::SummaryTrailPractice,
            AnswerForm::SourcesPractice => Self::SummarySourcesPractice,
        }
    }
}

impl Layout {
    pub const ALL: [Self; 7] = [
        Self::SummarySources,
        Self::SummaryTrail,
        Self::SummaryCompare,
        Self::TrailSummary,
        Self::RecallSummarySources,
        Self::SummaryTrailPractice,
        Self::SummarySourcesPractice,
    ];

    const fn parts(self) -> &'static [&'static str] {
        match self {
            Self::SummarySources => &["Summary", "Sources"],
            Self::SummaryTrail => &["Summary", "Trail"],
            Self::SummaryCompare => &["Summary", "Compare"],
            Self::TrailSummary => &["Trail", "Summary"],
            Self::RecallSummarySources => &["Recall", "Summary", "Sources"],
            Self::SummaryTrailPractice => &["Summary", "Trail", "Practice"],
            Self::SummarySourcesPractice => &["Summary", "Sources", "Practice"],
        }
    }

    pub fn components(self) -> Vec<String> {
        self.parts().iter().map(|&part| part.to_owned()).collect()
    }

    pub const fn text_for_older_apps(self) -> &'static str {
        match self {
            Self::SummarySources => "root = Stack([Summary(), Sources()])",
            Self::SummaryTrail => "root = Stack([Summary(), Trail()])",
            Self::SummaryCompare => "root = Stack([Summary(), Compare()])",
            Self::TrailSummary => "root = Stack([Trail(), Summary()])",
            Self::RecallSummarySources => "root = Stack([Recall(), Summary(), Sources()])",
            Self::SummaryTrailPractice => "root = Stack([Summary(), Trail(), Practice()])",
            Self::SummarySourcesPractice => "root = Stack([Summary(), Sources(), Practice()])",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_app_reads_the_same_parts_from_the_text() {
        let written = Layout::ALL.map(|layout| (layout.components().join(" "), layout.text_for_older_apps()));
        for (parts, text) in &written {
            let named: Vec<&str> = text
                .strip_prefix("root = Stack([")
                .and_then(|rest| rest.strip_suffix("])"))
                .unwrap_or_default()
                .split(", ")
                .filter_map(|part| part.strip_suffix("()"))
                .collect();
            assert_eq!(&named.join(" "), parts);
        }
        let mut told: Vec<&str> = written.iter().map(|(_, text)| *text).collect();
        told.dedup();
        assert_eq!(told.len(), Layout::ALL.len());
    }

    #[test]
    fn every_form_a_model_picks_keeps_its_order() {
        let order = |form: AnswerForm| Layout::from(form).components().join(" ");
        assert_eq!(order(AnswerForm::SummarySources), "Summary Sources");
        assert_eq!(order(AnswerForm::TrailSummary), "Trail Summary");
        assert_eq!(order(AnswerForm::Recall), "Recall Summary Sources");
        assert_eq!(order(AnswerForm::Compare), "Summary Compare");
        assert_eq!(order(AnswerForm::TrailPractice), "Summary Trail Practice");
        assert_eq!(order(AnswerForm::SourcesPractice), "Summary Sources Practice");
    }
}
