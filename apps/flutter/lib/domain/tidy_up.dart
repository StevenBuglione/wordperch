import '../data/api/models.g.dart'
    show
        AdminTidy,
        TidyAbout,
        TidyCertainty,
        TidyReason,
        TidyReasonKind,
        TidySide,
        TidyStep,
        TidySuggestion;

export '../data/api/models.g.dart'
    show
        AdminTidy,
        TidyAbout,
        TidyCertainty,
        TidyOutcome,
        TidyReasonKind,
        TidySide,
        TidyStep,
        TidySuggestion;

typedef TidyDecision = ({TidySuggestion suggestion, String? stays});

extension TidyUp on AdminTidy {
  bool get empty => suggestions.isEmpty && done.isEmpty;

  List<TidySuggestion> get onlySpelling => [
    for (final one in suggestions)
      if (one.onlySpelling) one,
  ];

  List<TidySuggestion> toLookAt(TidyAbout about) => [
    for (final one in suggestions)
      if (one.about == about && !one.onlySpelling) one,
  ];
}

extension TidyNames on TidySuggestion {
  bool get onlySpelling => certainty == TidyCertainty.spelling;
  bool get guess => certainty == TidyCertainty.guess;

  TidySide get kept =>
      sides.where((side) => side.id == stays).firstOrNull ?? sides.first;

  List<TidySide> get keptFirst => [
    kept,
    for (final side in sides)
      if (side.id != kept.id) side,
  ];

  Set<String> get otherNames => {
    for (final side in sides)
      if (side.name_ != kept.name_) side.name_,
  };

  TidyReason? reason(TidyReasonKind kind) =>
      why.where((one) => one.kind == kind).firstOrNull;
}

extension TidyDone on TidyStep {
  Set<String> get otherNames => {
    for (final one in names)
      if (one != name_) one,
  };
}
