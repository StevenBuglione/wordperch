import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../domain/alert_policy.dart';
import '../native_settings.dart'
    if (dart.library.js_interop) '../web_settings.dart'
    as store;
import '../offline/storage.dart' show ownerKey;
import '../reader_account.dart';
import 'device.dart';
import 'host.dart' if (dart.library.js_interop) 'web.dart' as platform;
import 'registration.dart';

class DeviceAlerts extends ChangeNotifier {
  DeviceAlerts(
    this.account,
    String reader, {
    required this.wording,
    this.locate = platform.device,
    this.read = store.read,
    this.write = store.write,
    this.clock = DateTime.now,
  }) : registration = AlertRegistration(account.api, reader),
       owner = ownerKey(account.api.server, reader, display: false);
  final ReaderAccount account;
  final AlertRegistration registration;
  final String owner;
  final Future<AlertDevice?> Function() locate;
  final Future<Values> Function(List<String>) read;
  final Future<void> Function(Map<String, String?>) write;
  final DateTime Function() clock;
  final ReminderWords Function() wording;
  AlertDevice? _device;
  AlertDevice? get device => _device;
  bool get remindsHere => _device?.localReminders ?? !kIsWeb;
  final _local = <String, String>{};
  AlertPolicy get _policy => AlertPolicy(_device!.form, _local);
  String get status => _local['push.state'] ?? 'off';
  bool get enabled => _local['alerts.device'] == 'on';
  bool _closed = false, _leaving = false;
  bool reading = false;
  int? _checkedOn;
  Timer? _poll;
  Future<void> _tail = Future.value();
  int get _now => clock().millisecondsSinceEpoch ~/ 1000;
  int get _minutes => clock().timeZoneOffset.inMinutes;
  int get _today => AlertPolicy.day(_now, _minutes);
  static const _whose = 'alerts.reader';
  static const _keys = [
    _whose,
    'alerts.device',
    'alerts.seen',
    'alerts.readDay',
    'alerts.remindedDay',
    'alerts.book',
    'alerts.language',
    'push.state',
    'push.device',
    'push.registered',
  ];
  bool get _registered => _local['push.registered'] != null;
  String get _id => _local['push.device']!;

  Future<void> _queue(Future<void> Function() action) {
    if (_closed || _leaving || account.api.isDisplay) return Future.value();
    return _tail = _tail.then((_) async {
      if (_closed || _leaving) return;
      try {
        await action();
      } on Object catch (_) {}
    });
  }

  Future<void> _save(Map<String, String?> changes) async {
    if (_closed) return;
    for (final e in changes.entries) {
      final value = e.value;
      if (value == null) {
        _local.remove(e.key);
      } else {
        _local[e.key] = value;
      }
    }
    await write(changes);
  }

  Future<void> start() => _queue(() async {
    final host = await locate();
    if (host == null || _closed) return;
    _local.clear();
    _local.addAll(
      await read([
        ..._keys,
        for (final p in AlertPolicy.preferences) 'alerts.pref.$p',
      ]),
    );
    if (_closed) return;
    if (_local[_whose] != owner) {
      await _save({
        if (_local[_whose] != null)
          for (final p in AlertPolicy.preferences) 'alerts.pref.$p': null,
        'alerts.book': null,
        'alerts.readDay': null,
        'alerts.remindedDay': null,
        _whose: owner,
      });
    }
    if (_closed) return;
    _device = host;
    notifyListeners();
    _poll = Timer.periodic(const Duration(minutes: 3), (_) async {
      if (_closed || _leaving) return;
      try {
        await raise(await account.inbox());
      } on Object catch (_) {}
    });
    await _sync();
  });
  Future<void> changed(Values values) => _queue(() async {
    if (_device != null) await _sync(values);
  });
  Future<void> returned() => _queue(() async {
    if (_device != null && enabled && _checkedOn != _today) await _sync();
  });
  Future<void> languageChanged() => _queue(() async {
    if (_device != null) await _sync();
  });

  Future<bool> enable(bool on) async {
    final host = _device;
    if (host == null || _closed || _leaving) return false;
    try {
      if (on && !await host.allow()) return false;
    } on Object {
      return false;
    }
    await _queue(() async {
      await _save({
        'alerts.device': on ? 'on' : 'off',
        if (on && !_local.containsKey('alerts.seen')) 'alerts.seen': '$_now',
      });
      await _sync();
    });
    return enabled == on;
  }

  Future<void> _sync([Values? choices]) async {
    final host = _device!;
    try {
      choices ??= await account.preferences();
    } on Object catch (_) {}
    if (_closed || _leaving) return;
    if (choices != null) {
      await _save({
        for (final p in AlertPolicy.preferences)
          if (choices[p] case final String v) 'alerts.pref.$p': v,
      });
    }
    await _schedule();
    if (_closed || _leaving) return;
    if (!enabled || _policy.routed.isEmpty) {
      if (_registered) await _remove();
      await _setStatus(enabled ? 'none' : 'off');
      return;
    }
    try {
      final config = await registration.config();
      if (_closed || _leaving) return;
      final sub = await host.subscribe(config);
      if (_closed || _leaving) return;
      if (sub == null) {
        _checkedOn = _today;
        await _setStatus(host.background ? 'background' : 'unavailable');
        return;
      }
      if (!RegExp(
        r'^[A-Za-z0-9_-]{8,64}$',
      ).hasMatch(_local['push.device'] ?? '')) {
        await _save({'push.device': newPushId()});
      }
      final language = account.api.language;
      if (language != null) await _save({'alerts.language': language});
      await registration.register(_id, host, sub, _minutes);
      _checkedOn = _today;
      await _save({'push.registered': '1'});
      await _setStatus('on');
    } on Object {
      await _setStatus(host.background ? 'background' : 'failed');
    }
  }

  Future<void> _setStatus(String state) async {
    if (_closed) return;
    if (status != state) await _save({'push.state': state});
    if (_closed) return;
    notifyListeners();
    await _try(() => _device!.watch(state == 'background'));
  }

  Future<void> _try(Future<void> Function() work) async {
    try {
      await work();
    } on Object catch (_) {}
  }

  Future<void> _remove({bool leaving = false}) async {
    if (_registered && _local['push.device'] != null) {
      await _try(() async {
        await registration.remove(_id);
        await _save({'push.registered': null});
      });
    }
    if (leaving && _registered) {
      await _try(() => _save({'push.registered': null}));
    }
    await _try(_device!.unsubscribe);
  }

  Future<bool> test() async {
    if (_closed || _leaving || !enabled || !_registered || status != 'on') {
      return false;
    }
    try {
      return await registration.test(_id);
    } on Object {
      return false;
    }
  }

  Future<void> _schedule() async {
    final host = _device!;
    if (!host.localReminders || _closed) return;
    final book = _local['alerts.book'];
    final times = _policy.reminders(
      now: _now,
      offsetMinutes: _minutes,
      slackSeconds: host.slackSeconds,
    );
    final words = wording();
    await _try(
      () => host.reminders(
        times,
        words.title,
        book == null ? words.waiting : words.resume(book),
      ),
    );
  }

  Future<void> opened(String title) {
    reading = true;
    return _queue(() async {
      if (_device == null) return;
      await _save({
        'alerts.readDay': '$_today',
        if (title.trim().isNotEmpty) 'alerts.book': title,
      });
      await _schedule();
    });
  }

  Future<void> raise(List<News> items) => _queue(() async {
    if (_device == null || !enabled) return;
    final current = await read(const ['alerts.seen']);
    if (_closed || _leaving) return;
    final seen = int.tryParse(current['alerts.seen'] ?? '');
    if (seen == null) return;
    if (seen > (int.tryParse(_local['alerts.seen'] ?? '') ?? 0)) {
      _local['alerts.seen'] = '$seen';
    }
    final fresh = _policy.fresh(items, reading: reading, hour: clock().hour);
    if (fresh == null) return;
    for (final item in fresh.show) {
      if (_closed || _leaving) return;
      await _try(() => _device!.show(item.id, item.title, item.body));
    }
    await _save({'alerts.seen': '${fresh.seen}'});
  });

  Future<void> retryAfterFailedExit() {
    _leaving = false;
    return start();
  }

  Future<void> forget({bool revoked = false}) async {
    _leaving = true;
    _poll?.cancel();
    await _tail;
    _poll?.cancel();
    final host = _device;
    if (host == null) return;
    if (revoked) {
      await _try(host.unsubscribe);
      await _try(() => _save({'push.registered': null}));
    } else {
      await _remove(leaving: true);
    }
    await _try(() => host.watch(false));
    if (host.localReminders) await _try(() => host.reminders([], '', ''));
    await _try(
      () => _save({
        'alerts.book': null,
        'alerts.pref.notify.reminder': null,
        'push.state': null,
      }),
    );
  }

  @override
  void dispose() {
    _closed = true;
    _poll?.cancel();
    super.dispose();
  }
}
