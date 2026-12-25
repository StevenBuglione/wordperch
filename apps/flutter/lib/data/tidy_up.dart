import '../domain/tidy_up.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show TidyChoice, TidyJoin;

export '../domain/tidy_up.dart';

class TidyDesk {
  TidyDesk(Api api) : _calls = ApiCalls(api);
  final ApiCalls _calls;

  Future<AdminTidy> load() => _calls.adminTidy();

  Future<AdminTidy> decide(TidyDecision decision) => switch (decision) {
    (:final suggestion, stays: null) => _calls.adminTidyKeepApart(
      id: suggestion.id,
    ),
    (:final suggestion, :final stays) => _calls.adminTidyJoin(
      body: TidyJoin(
        suggestions: [TidyChoice(id: suggestion.id, stays: stays)],
      ),
    ),
  };

  Future<AdminTidy> joinAll(List<TidySuggestion> suggestions) =>
      _calls.adminTidyJoin(
        body: TidyJoin(
          suggestions: [for (final one in suggestions) TidyChoice(id: one.id)],
        ),
      );

  Future<AdminTidy> undo(TidyStep step) => _calls.adminTidyUndo(id: step.id);

  static bool outOfDate(ApiFailure failure) =>
      const {'suggestion_changed', 'step_not_found'}.contains(failure.code);
}
