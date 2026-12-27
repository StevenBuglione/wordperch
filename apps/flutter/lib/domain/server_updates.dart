import 'wire_values.dart';

enum ServerInstall {
  managed(null),
  container('docker compose pull\ndocker compose up -d'),
  nix(null),
  other(null);

  const ServerInstall(this.command);
  final String? command;
}

enum ChangeState {
  asked,
  preparing,
  trying,
  backingUp,
  restarting,
  checking,
  done,
  wentBack,
  refused;

  bool get ended => index >= done.index;
  bool get failed => this == wentBack || this == refused;
}

class ServerChange {
  ServerChange.from(Json data)
    : version = data['version'] as String? ?? '',
      goingBack = data['kind'] == 'back',
      state =
          ChangeState.values.asNameMap()[data['state']] ??
          ChangeState.preparing,
      percent = data['percent'] as int? ?? 0,
      automatic = data['automatic'] == true,
      at = data['at'] as int?,
      returned = data['returned'] as int? ?? 0,
      code = _problem(data)?['code'] as String?,
      cause = _problem(data)?['cause'] as String?;

  static Json? _problem(Json data) => data['problem'] as Json?;

  final String version;
  final bool goingBack, automatic;
  final ChangeState state;
  final int percent, returned;
  final int? at;
  final String? code, cause;

  double get share => percent.clamp(0, 100) / 100;
}

class EarlierVersion {
  EarlierVersion.from(Json data)
    : version = data['version'] as String? ?? '',
      since = data['since'] as int?,
      keepsWriting = data['keepsWriting'] == true;

  final String version;
  final int? since;
  final bool keepsWriting;
}

class ServerUpdate {
  ServerUpdate.from(Json data)
    : current = data['current'] as String? ?? '',
      latest = data['newer'] == true ? data['latest'] as String? : null,
      checks = data['checks'] == true,
      checkedAt = data['checkedAt'] as int?,
      notes = _link(data['notes'] as String?),
      whatsNew = [...?(data['whatsNew'] as List?)?.whereType<String>()],
      automatic = data['automatic'] as bool?,
      setAside = data['setAside'] == true,
      back = switch (data['back']) {
        final Json back => EarlierVersion.from(back),
        _ => null,
      },
      change = switch (data['change']) {
        final Json change => ServerChange.from(change),
        _ => null,
      },
      install =
          ServerInstall.values.asNameMap()[data['install']] ??
          ServerInstall.other;

  final String current;
  final String? latest, notes;
  final List<String> whatsNew;
  final bool checks, setAside;
  final bool? automatic;
  final int? checkedAt;
  final EarlierVersion? back;
  final ServerChange? change;
  final ServerInstall install;

  bool get managed => install == ServerInstall.managed;
  bool get changing => change?.state.ended == false;

  ServerChange? get trouble => switch (change) {
    final last?
        when last.state.failed && (last.goingBack || last.version == latest) =>
      last,
    _ => null,
  };

  int get returned => switch (change) {
    final last? when last.state == ChangeState.done && !last.goingBack =>
      last.returned,
    _ => 0,
  };

  static String? _link(String? address) =>
      Uri.tryParse(address ?? '')?.scheme == 'https' ? address : null;
}

class Absence {
  static const patience = Duration(minutes: 10);
  DateTime? _since;

  bool get away => _since != null;
  bool tooLong(DateTime now) =>
      _since != null && now.difference(_since!) >= patience;

  void missed(DateTime now) => _since ??= now;
  void ended() => _since = null;
}
