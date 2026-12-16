import 'dart:async';
import 'package:flutter/foundation.dart';
import '../../data/computer_links.dart';

class ComputersController extends ChangeNotifier {
  ComputersController(this.remote, this.trials);
  final ComputerLinks remote;
  final bool trials;
  bool busy = false, _closed = false;
  List<LinkedComputer> devices = const [];
  LinkCode? link;
  Sample? sample;
  String? error;
  Timer? _catalog, _pair, _status;
  int _revision = 0;
  static const _refreshError =
      'Couldn’t refresh linked computers. Check your connection.';

  bool _current(int n) => !_closed && n == _revision;
  Duration get _interval => devices.any((d) => d.kind != 'demo' && !d.closed)
      ? const Duration(milliseconds: 1800)
      : Duration(seconds: trials || devices.any((d) => !d.online) ? 3 : 10);

  Future<void> refresh() async {
    if (_closed || busy) return;
    _catalog?.cancel();
    final n = _revision;
    try {
      final next = await remote.devices();
      if (!_current(n)) return;
      devices = next;
      if (error == _refreshError) error = null;
    } on Object {
      if (!_current(n)) return;
      devices = const [];
      error = _refreshError;
    }
    _catalog = Timer(_interval, refresh);
    notifyListeners();
  }

  Future<void> _pollLink() async {
    final before = link;
    if (before == null || _closed || busy) return;
    final n = _revision;
    try {
      final next = await remote.pairing();
      if (!_current(n)) return;
      link = next.code == before.code ? next : null;
    } on Object {
      if (!_current(n)) return;
      link = null;
      error =
          'The link expired or your computer disconnected. Start a new link.';
    }
    if (link != null) _pair = Timer(const Duration(seconds: 2), _pollLink);
    notifyListeners();
  }

  Future<void> _pollSample() async {
    final before = sample;
    if (before == null || !before.pending || busy || _closed) return;
    final n = _revision;
    try {
      final next = await remote.progress(before.operation);
      if (!_current(n)) return;
      sample = next;
      if (next.pending) {
        _status = Timer(const Duration(milliseconds: 1500), _pollSample);
      }
    } on Object {
      if (!_current(n)) return;
      error = 'Couldn’t check the request. Check your computer.';
    }
    notifyListeners();
  }

  void _stop() {
    _revision++;
    _catalog?.cancel();
    _pair?.cancel();
    _status?.cancel();
  }

  Future<void> _change(Future<void> Function() action) async {
    if (busy || _closed) return;
    _stop();
    busy = true;
    error = null;
    notifyListeners();
    try {
      await action();
    } on Object {
      error = 'Link unavailable. Check your computer and try again.';
    } finally {
      if (!_closed) {
        busy = false;
        if (link != null) _pair = Timer(const Duration(seconds: 2), _pollLink);
        if (sample?.pending == true) {
          _status = Timer(const Duration(milliseconds: 1500), _pollSample);
        }
        _catalog = Timer(_interval, refresh);
        notifyListeners();
      }
    }
  }

  Future<void> start() => _change(() async {
    link = await remote.pairing(start: true);
  });
  Future<void> cancel(LinkCode code) => _change(() async {
    if (link != code) return;
    try {
      await remote.cancel(code);
    } finally {
      link = null;
    }
  });
  Future<void> confirm(LinkCode code) => _change(() async {
    if (link != code || code.confirmation == null) return;
    final computer = await remote.confirm(code);
    link = null;
    devices = [...devices.where((d) => d.id != computer.id), computer];
  });
  Future<void> disconnect(LinkedComputer d) => _change(() async {
    await remote.disconnect(d.id);
    devices = devices.where((v) => v.id != d.id).toList();
    if (!d.personal) sample = null;
  });
  Future<void> request(LinkedComputer device, {Choice? model}) =>
      _change(() async {
        if (!devices.contains(device) ||
            !device.online ||
            device.closed ||
            device.trial != null) {
          return;
        }
        if (device.personal && (!trials || device.offer != null)) return;
        final result = await remote.request(device, choice: model);
        if (!device.personal) {
          sample = result;
          return;
        }
        if (result.status == 'offline') {
          error = 'Reconnect your computer and try again.';
        } else {
          _update(device, result);
        }
      });
  void _update(LinkedComputer device, Sample next) {
    devices = [for (final d in devices) d == device ? d.withTrial(next) : d];
  }

  Future<void> review(LinkedComputer device, Offer offer, Choice? choice) =>
      _change(() async {
        if (!devices.contains(device) ||
            !device.simulation ||
            !trials ||
            device.offer != offer ||
            device.trial != null ||
            choice != null && !device.choices.contains(choice)) {
          return;
        }
        await remote.review(offer, choice);
        if (_closed) return;
        devices = const [];
        devices = await remote.devices();
      });
  Future<void> stopSample([LinkedComputer? device]) => _change(() async {
    final item = device == null ? sample : device.trial;
    if (item == null || !item.pending) return;
    final next = await remote.progress(item.operation, cancel: true);
    if (device == null) {
      sample = next;
    } else {
      _update(device, next);
    }
  });
  @override
  void dispose() {
    _closed = true;
    _stop();
    super.dispose();
  }
}
