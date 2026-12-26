import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';

import '../../data/api/models.g.dart' show RemoteHandoff;
import '../tv_controls.dart';

enum HandKind { note, draft, chat, list, source, problem }

abstract interface class GuestSeat {
  void show(String thread);
  void hear({required bool on});
}

class TvGuest extends ChangeNotifier {
  TvGuest(this._controls, {Future<bool> Function()? phoneNear})
    : _phoneNear = phoneNear;
  final ValueListenable<TvControls?> _controls;
  final Future<bool> Function()? _phoneNear;

  static const offerLasts = Duration(minutes: 10);

  String? _thread;
  bool _hears = false, _takes = false, _closed = false;
  int _asked = 0;
  GuestSeat? _seat;
  TvControls? _paused;
  RemoteHandoff? _handoff;
  Timer? _offer;
  final taken = ValueNotifier<String?>(null);

  String? get showing => _thread;
  bool get hears => _hears;
  bool get open => _seat == null && (_thread != null || _hears);
  bool get waits => _paused != null && _paused == _controls.value;
  int get asked => _asked;
  RemoteHandoff? get handoff => _handoff;
  bool get canHandOver => _takes;

  set takesHandoffs(bool on) {
    if (on == _takes) return;
    _takes = on;
    notifyListeners();
  }

  Future<bool> phoneNear() async {
    if (!_takes || _closed) return false;
    return await _phoneNear?.call() ?? false;
  }

  void seat(GuestSeat seat) {
    if (identical(seat, _seat) || _closed) return;
    _seat = seat;
    notifyListeners();
  }

  void unseat(GuestSeat seat) {
    if (!identical(seat, _seat) || _closed) return;
    _seat = null;
    if (_thread != null || _hears || _paused != null) return _end();
    notifyListeners();
  }

  void show(String? thread) {
    if (thread == null && _seat != null) {
      _thread = null;
      return notifyListeners();
    }
    if (thread == null) return leave();
    _thread = thread;
    _asked++;
    _stop();
    _seat?.show(thread);
    notifyListeners();
  }

  void hear({required bool on}) {
    if (on == _hears) return;
    if (!on && _thread == null && _seat == null) return leave();
    _hears = on;
    if (on) _stop();
    _seat?.hear(on: on);
    notifyListeners();
  }

  void _stop() {
    final tv = _controls.value;
    if (tv == null || !tv.playing) return;
    tv.pause();
    _paused = tv;
  }

  void stayPaused() {
    if (_paused == null) return;
    _paused = null;
    notifyListeners();
  }

  void leave({bool goOn = true}) {
    if (_seat != null || !open && _paused == null) return;
    _end(goOn: goOn);
  }

  void _end({bool goOn = true}) {
    final again = waits && goOn ? _paused : null;
    _thread = null;
    _hears = false;
    _paused = null;
    notifyListeners();
    if (again != null && !again.playing) again.play();
  }

  String? handOver(
    HandKind kind, {
    String? book,
    String? target,
    String? title,
    String? link,
  }) {
    if (!_takes || _closed) return null;
    final offer = _handoff = RemoteHandoff(
      id: const Uuid().v4(),
      kind: kind.name,
      bookId: book,
      target: target,
      title: title,
      link: link,
    );
    taken.value = null;
    _offer?.cancel();
    _offer = Timer(offerLasts, () => withdraw(offer.id));
    notifyListeners();
    return offer.id;
  }

  void took(String id) {
    if (_handoff?.id != id) return;
    taken.value = id;
    withdraw(id);
  }

  void withdraw(String id) {
    if (_closed || _handoff?.id != id) return;
    _offer?.cancel();
    _offer = null;
    _handoff = null;
    notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    _offer?.cancel();
    taken.dispose();
    super.dispose();
  }
}
