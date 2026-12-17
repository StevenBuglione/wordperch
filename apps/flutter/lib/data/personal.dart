import 'dart:convert';

/// The desktop bridge is scoped to a single tab. No provider credential or
/// free-form error crosses this boundary.
enum PersonalProvider {
  chatgpt('ChatGPT', 3),
  openrouter('OpenRouter', 1);

  const PersonalProvider(this.label, this.slots);
  final String label;
  final int slots;
}

enum PersonalAction {
  status,
  connect,
  revoke,
  remove,
  cancel,
  acknowledge,
  listModels,
  preferModel,
  clearModel;

  String get wire => switch (this) {
    listModels => 'LIST_MODELS',
    preferModel => 'PREFER_MODEL',
    clearModel => 'CLEAR_MODEL',
    _ => name.toUpperCase(),
  };
  bool get model =>
      this == listModels || this == preferModel || this == clearModel;
}

typedef PersonalChoice = ({String title, String choice, bool selected});
typedef _Map = Map<String, dynamic>;
typedef LocalExchange =
    Future<String?> Function(String path, Map<String, Object> request);
final _choice = RegExp(r'^[A-Za-z0-9_-]{43}$');
final _reserved = RegExp(r'[\p{Cc}\p{Cf}\p{Zl}\p{Zp}@<>:/\\]', unicode: true);
bool _safeTitle(String title) =>
    title.isNotEmpty &&
    title.length <= 140 &&
    title == title.trim() &&
    !title.runes.any((r) => r >= 0xD800 && r <= 0xDFFF) &&
    !_reserved.hasMatch(title);

class DeviceAccount {
  const DeviceAccount(
    this.state, {
    this.notice = 'NONE',
    this.sample = 'NONE',
    this.ended = false,
    this.preferred,
    this.models,
  });
  final String state, notice, sample;
  final bool ended;
  final String? preferred;
  final List<PersonalChoice>? models;
  bool get connected => const {'PLAN', 'KEY', 'IDENTITY'}.contains(state);
  bool get removable => connected || state == 'EXPIRED';
  bool get liveSample => sample == 'PLAN' || sample == 'NOTES_PLAN';
  static const failed = DeviceAccount('UNKNOWN', notice: 'UNAVAILABLE');
  factory DeviceAccount.fromJson(Map<String, dynamic> data) {
    const states = {
      'PLAN',
      'KEY',
      'IDENTITY',
      'UNKNOWN',
      'SIGNED_OUT',
      'EXPIRED',
    };
    const samples = {
      'NONE',
      'PRACTICE',
      'PLAN',
      'NOTES_PRACTICE',
      'NOTES_PLAN',
    };
    const notices = {
      'NONE',
      'FIRST_PLAN',
      'REVOKED',
      'LOCAL_ONLY',
      'CHECK_CHATGPT',
      'CHECK_KEYS',
      'FAILED',
      'BUSY',
      'CANCELLED',
      'UNAVAILABLE',
      'MODEL_LIST_FAILED',
      'MODEL_LIST_CHANGED',
      'MODEL_LIMIT',
      'MODEL_ACCESS',
      'MODEL_SAVED',
      'MODEL_CLEARED',
    };
    final state = data['state'] as String,
        notice = data['notice'] as String? ?? 'NONE',
        sample = data['sample'] as String? ?? 'NONE',
        preferred = data['preferredModel'] as String?;
    if (!states.contains(state) ||
        !notices.contains(notice) ||
        !samples.contains(sample) ||
        (preferred != null && !_safeTitle(preferred)) ||
        (preferred != null || data['models'] != null) &&
            (state != 'PLAN' || sample != 'NONE')) {
      return failed;
    }
    List<PersonalChoice>? menu;
    if (data['models'] != null) {
      final rows = ((data['models'] as _Map)['rows'] as List).cast<_Map>();
      if (rows.length > 64) return failed;
      final choices = <String>{}, titles = <String>{};
      var selected = false;
      menu = [];
      for (final row in rows) {
        final choice = row['choice'] as String,
            title = row['title'] as String,
            active = row['selected'] == true;
        if (!_choice.hasMatch(choice) ||
            !choices.add(choice) ||
            !_safeTitle(title) ||
            !titles.add(title.toLowerCase()) ||
            active && selected) {
          return failed;
        }
        selected |= active;
        menu.add((title: title, choice: choice, selected: active));
      }
    }
    return DeviceAccount(
      state,
      notice: notice,
      sample: sample,
      ended: data['ended'] == true,
      preferred: preferred,
      models: menu,
    );
  }
}

enum PassageStep { enroll, start, stop }

class PersonalAccounts {
  PersonalAccounts(
    this._exchange, {
    this.sampleOnly = false,
    this.passages = false,
    this.supported = const {
      PersonalProvider.chatgpt,
      PersonalProvider.openrouter,
    },
  });
  final LocalExchange _exchange;
  final bool sampleOnly, passages;
  final Set<PersonalProvider> supported;

  /// Never carry a quote, book or arbitrary action from the tab to the helper.
  Future<({String device, String? confirmation})> passage(
    String reader,
    int slot,
    String operation,
    PassageStep step, {
    String? code,
  }) async {
    if (!passages ||
        sampleOnly ||
        !supported.contains(PersonalProvider.chatgpt) ||
        !RegExp(r'^[A-Za-z0-9_-]{1,128}$').hasMatch(reader) ||
        slot < 0 ||
        slot >= 3 ||
        !RegExp(
          r'^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$',
        ).hasMatch(operation) ||
        (step == PassageStep.enroll) != (code != null) ||
        code != null &&
            !RegExp(r'^[23456789BCDFGHJKMNPQRSTVWXYZ]{12}$').hasMatch(code)) {
      throw const FormatException('Invalid passage request');
    }
    final reply = await _exchange('passage', {
      'reader': reader,
      'slot': slot,
      'operation': operation,
      'step': step.name.toUpperCase(),
      'code': ?code,
    });
    if (reply != null && reply.length <= 1024) {
      final data = jsonDecode(reply) as _Map;
      final device = data['device'] as String,
          confirmation = data['confirmation'] as String?;
      if (device.isNotEmpty &&
          device.length <= 128 &&
          (step != PassageStep.enroll ||
              confirmation != null &&
                  confirmation.isNotEmpty &&
                  confirmation.length <= 128)) {
        return (device: device, confirmation: confirmation);
      }
    }
    throw const FormatException('No passage confirmation');
  }

  Future<DeviceAccount> command(
    String reader,
    PersonalProvider provider,
    PersonalAction action, {
    int slot = 0,
    String? choice,
  }) async {
    if (!supported.contains(provider) ||
        !RegExp(r'^[A-Za-z0-9_-]{1,128}$').hasMatch(reader) ||
        slot < 0 ||
        slot >= provider.slots ||
        (choice != null) != (action == PersonalAction.preferModel) ||
        choice != null && !_choice.hasMatch(choice) ||
        action.model && (sampleOnly || provider != PersonalProvider.chatgpt)) {
      return DeviceAccount.failed;
    }
    try {
      final reply = await _exchange('account', {
        'reader': reader,
        'provider': provider.name.toUpperCase(),
        'action': action.wire,
        if (slot != 0) 'slot': slot,
        'choice': ?choice,
      });
      if (reply == null || reply.length > 65536) return DeviceAccount.failed;
      return DeviceAccount.fromJson(jsonDecode(reply) as _Map);
    } on Object {
      return DeviceAccount.failed;
    }
  }
}
