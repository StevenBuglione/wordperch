import 'dart:convert';

/// The native account preview is scoped to one reader. No provider credential
/// or free-form error crosses this boundary.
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
    this.ended = false,
    this.preferred,
    this.models,
  });
  final String state, notice;
  final bool ended;
  final String? preferred;
  final List<PersonalChoice>? models;
  bool get connected => const {'PLAN', 'KEY', 'IDENTITY'}.contains(state);
  bool get removable => connected || state == 'EXPIRED';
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
        preferred = data['preferredModel'] as String?;
    if (!states.contains(state) ||
        !notices.contains(notice) ||
        (preferred != null && !_safeTitle(preferred)) ||
        (preferred != null || data['models'] != null) && state != 'PLAN') {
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
      ended: data['ended'] == true,
      preferred: preferred,
      models: menu,
    );
  }
}

class PersonalAccounts {
  PersonalAccounts(
    this._exchange, {
    this.supported = const {
      PersonalProvider.chatgpt,
      PersonalProvider.openrouter,
    },
  });
  final LocalExchange _exchange;
  final Set<PersonalProvider> supported;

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
        action.model && provider != PersonalProvider.chatgpt) {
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
