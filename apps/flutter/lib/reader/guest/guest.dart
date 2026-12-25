import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';

import '../../data/api/models.g.dart' show RemoteHandoff;
import '../tv_controls.dart';

enum HandKind { note, draft, chat, list, source, problem }

class TvGuest extends ChangeNotifier {
  TvGuest(this._controls);
  final ValueListenable<TvControls?> _controls;

  static const offerLasts = Duration(minutes: 10);

  String? _thread;
  bool _hears = false, _takes = false, _closed = false;
  int _asked = 0;
  TvControls? _paused;
  RemoteHandoff? _handoff;
  Timer? _offer;
  final taken = ValueNotifier<String?>(null);

  String? get showing => _thread;
  bool get hears => _hears;
  bool get open => _thread != null || _hears;
  bool get waits => _paused != null && _paused == _controls.value;
  int get asked => _asked;
  RemoteHandoff? get handoff => _handoff;
  bool get canHandOver => _takes;

  set takesHandoffs(bool on) {
    if (on == _takes) return;
    _takes = on;
    notifyListeners();
  }

  void show(String? thread) {
    if (thread == null) return leave();
    _thread = thread;
    _asked++;
    _stop();
    notifyListeners();
  }

  void hear({required bool on}) {
    if (on == _hears) return;
    if (!on && _thread == null) return leave();
    _hears = on;
    if (on) _stop();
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
    if (!open && _paused == null) return;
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
    _offer = Timer(offerLasts, () => _end(offer.id));
    notifyListeners();
    return offer.id;
  }

  void took(String id) {
    if (_handoff?.id != id) return;
    taken.value = id;
    _end(id);
  }

  void _end(String id) {
    if (_handoff?.id != id) return;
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
