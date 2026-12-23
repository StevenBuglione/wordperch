enum SetupPart { owner, books, ai, people }

enum PartState { todo, later, done }

class SetupPlan {
  const SetupPlan(this.states);

  factory SetupPlan.read(
    Map<String, dynamic> progress, {
    required bool hasAccount,
  }) {
    final steps = {
      for (final step in progress['steps'] as List? ?? const [])
        (step as Map)['id']: step['state'],
    };
    PartState state(Object? wire) => switch (wire) {
      'done' => PartState.done,
      'skipped' => PartState.later,
      _ => PartState.todo,
    };
    return SetupPlan({
      SetupPart.owner: steps['owner'] == 'done' && hasAccount
          ? PartState.done
          : PartState.todo,
      SetupPart.books: state(steps['library']),
      SetupPart.ai: state(progress['ai'] ?? 'skipped'),
      SetupPart.people: state(steps['invite']),
    });
  }

  static const fresh = SetupPlan({});

  final Map<SetupPart, PartState> states;

  PartState of(SetupPart part) => states[part] ?? PartState.todo;

  bool get owned => of(SetupPart.owner) == PartState.done;

  bool canOpen(SetupPart part) =>
      part == SetupPart.owner ? !owned : owned && of(part) != PartState.done;

  SetupPart? get next =>
      SetupPart.values.where((part) => of(part) == PartState.todo).firstOrNull;

  bool get started => states.values.contains(PartState.done);
}

String? setupLinkCode(String entry) {
  final uri = Uri.tryParse(entry.trim());
  if (uri == null || !uri.hasFragment) return null;
  final route = Uri.tryParse(uri.fragment);
  if (route == null || route.path != '/setup' || route.hasAuthority) {
    return null;
  }
  final code = route.queryParameters['code'];
  return code != null && RegExp(r'^[\w-]{43}$').hasMatch(code) ? code : null;
}

enum ServerKey {
  ready,
  unavailable,
  lost;

  static ServerKey read(Map<String, dynamic> progress) =>
      switch (progress['key']) {
        'unavailable' => unavailable,
        'lost' => lost,
        _ => ready,
      };
}

class ServerKeyMissing implements Exception {
  const ServerKeyMissing({required this.lost});
  final bool lost;
}
