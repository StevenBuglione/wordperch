import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';
import 'tidy_up.dart';

export '../domain/tidy_up.dart';
export 'api/models.g.dart'
    show
        MatchBook,
        WorkMatches,
        WorkMatchesDecisionsItem,
        WorkMatchesDecisionsItemDecision,
        WorkMatchesLinksItem,
        WorkMatchesSuggestionsItem,
        WorkMatchesSuggestionsItemReason;

typedef Untidy = ({AdminTidy names, WorkMatches books});

extension UntidyParts on Untidy {
  List<WorkMatchesSuggestionsItem> get pairs => [
    for (final one in books.suggestions)
      if (!one.sameLibrary) one,
  ];

  bool get empty =>
      names.empty &&
      pairs.isEmpty &&
      books.links.isEmpty &&
      books.decisions.isEmpty;
  int get open => names.suggestions.length + pairs.length;
}

class SameBooks {
  SameBooks(this.api) : _calls = ApiCalls(api);
  final Api api;
  final ApiCalls _calls;

  static const _none = WorkMatches(suggestions: [], links: [], decisions: []);

  Future<WorkMatches> load() async {
    try {
      return await _calls.workMatches();
    } on ApiFailure {
      return _none;
    }
  }

  Future<Untidy> untidy() async {
    final (names, books) = await (TidyDesk(api).load(), load()).wait;
    return (names: names, books: books);
  }

  Future<void> decide(MatchBook a, MatchBook b, {required bool same}) =>
      _calls.decideDifferentWorks(
        body: WorkPair(a: a.work, b: b.work, same: same),
      );

  Future<void> separate(WorkMatchesLinksItem one) =>
      _calls.splitWorkCopy(work: one.work, copy: one.copy);

  Future<void> undo(WorkMatchesDecisionsItem one) =>
      _calls.reverseWorkDecision(a: one.a.work, b: one.b.work);
}
