import '../i18n/language.dart';
import 'common.dart';

enum ProgramStage {
  unknown,
  needsPodman,
  missing,
  unavailable,
  waiting,
  downloading,
  building,
  checking,
  failed,
  update,
  installed;

  bool get busy =>
      this == waiting ||
      this == downloading ||
      this == building ||
      this == checking;
}

enum ProgramIntent { start, stop }

bool installingAny(Json data) =>
    items(data, 'harnesses').any((harness) => harness['installing'] != null);

List<AgentProgram> agentPrograms(
  Json data, [
  Map<String, ProgramIntent> intents = const {},
]) {
  final recipes = items(data['recipes'] as Json? ?? {}, 'programs');
  final harnesses = {
    for (final harness in items(data, 'harnesses')) harness['id']: harness,
  };
  final known = {for (final recipe in recipes) recipe['id']};
  AgentProgram program(String id, Json? recipe) => AgentProgram(
    id,
    recipe,
    harnesses[id],
    engine: data['engine'] != null,
    intent: intents[id],
  );
  return [
    for (final recipe in recipes) program(recipe['id'] as String, recipe),
    for (final id in harnesses.keys)
      if (!known.contains(id)) program(id as String, null),
  ];
}

class AgentProgram {
  const AgentProgram(
    this.id,
    this.recipe,
    this.harness, {
    required this.engine,
    this.intent,
  });
  final String id;
  final Json? recipe, harness;
  final bool engine;
  final ProgramIntent? intent;

  String get name => switch (id) {
    'codex' => 'ChatGPT',
    'opencode' => 'OpenRouter',
    _ => (recipe?['name'] ?? harness?['label']) as String? ?? id,
  };
  String get vendor => recipe?['vendor'] as String? ?? name;
  String? get newest => (recipe?['version'] ?? harness?['version']) as String?;
  String? get installed => harness?['installed'] as String?;
  bool get approved => recipe?['approved'] == true;
  Json? get check => harness?['lastCheck'] as Json?;
  Json? get previous => harness?['previous'] as Json?;
  Json? get installing => harness?['installing'] as Json?;

  int? get received => installing?['received'] as int?;
  int? get total => installing?['total'] as int?;
  double? get fraction => switch ((received, total)) {
    (final int got, final int all) when all > 0 => (got / all).clamp(0.0, 1.0),
    _ => null,
  };

  String? get failure => approved && check?['outcome'] == 'failed'
      ? (check?['reasons'] as List? ?? const []).join(' ')
      : null;

  ProgramStage get stage {
    if (!engine) return ProgramStage.needsPodman;
    if (intent == ProgramIntent.start && installing == null) {
      return ProgramStage.waiting;
    }
    if (installing != null && intent != ProgramIntent.stop) {
      return switch (installing!['phase']) {
        'downloading' => ProgramStage.downloading,
        'building' => ProgramStage.building,
        'checking' => ProgramStage.checking,
        _ => ProgramStage.waiting,
      };
    }
    if (harness == null) return ProgramStage.unknown;
    if (harness!['state'] == 'ready') return ProgramStage.installed;
    if (failure != null) return ProgramStage.failed;
    if (installed != null) return ProgramStage.update;
    if (recipe?['unavailable'] != null) return ProgramStage.unavailable;
    return ProgramStage.missing;
  }

  bool get canStop => stage.busy && installed == null && approved;

  String use(ReaderStrings w) => switch (id) {
    'claude' => w.adminProgramClaudeUse,
    'codex' => w.adminProgramCodexUse,
    'opencode' => w.adminProgramOpenUse,
    _ => '${w.adminAgentFromPlugin} · $vendor',
  };

  String state(ReaderStrings w) => switch (stage) {
    ProgramStage.unknown => newest ?? '',
    ProgramStage.needsPodman => w.adminProgramNeedsPodman,
    ProgramStage.missing => w.adminProgramMissing,
    ProgramStage.unavailable => recipe!['unavailable'] as String,
    ProgramStage.waiting => w.adminProgramWaiting,
    ProgramStage.downloading => w.adminProgramDownloading,
    ProgramStage.building => w.adminProgramBuilding,
    ProgramStage.checking => w.adminProgramChecking,
    ProgramStage.failed =>
      installed == null ? w.adminProgramFailed : w.adminProgramUpdateFailed,
    ProgramStage.update => w.adminProgramAvailable,
    ProgramStage.installed => w.adminProgramInstalled,
  };

  String? amount(ReaderStrings w) {
    final got = received;
    if (stage != ProgramStage.downloading || got == null || got == 0) {
      return null;
    }
    final all = total;
    if (all == null) return '${w.figures(_megabytes(got))} MB';
    return w.adminProgramOf(
      w.figures(_megabytes(got)),
      '${w.figures(_megabytes(all))} MB',
    );
  }
}

String _megabytes(int bytes) {
  final size = bytes / 1000000;
  return size < 10 ? size.toStringAsFixed(1) : '${size.floor()}';
}
