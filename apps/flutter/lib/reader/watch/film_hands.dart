import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

class FilmHands extends ChangeNotifier {
  FilmHands({this.single = kIsWeb});
  final bool single;
  final key = GlobalKey(debugLabel: 'the running film');
  final _seats = <Object>[];
  bool _staged = false, _closed = false;
  OverlayEntry? _pocket;

  static const stage = #stage, pocket = #pocket;

  bool get staged => _staged;
  Object get _front => _staged ? stage : _seats.lastOrNull ?? pocket;

  bool shows(Object who) => single ? _front == who : who != pocket;

  void keep(OverlayState overlay, WidgetBuilder film) {
    if (!single || _pocket != null) return;
    final entry = _pocket = OverlayEntry(
      maintainState: true,
      builder: (context) => Offstage(child: film(context)),
    );
    overlay.insert(entry);
  }

  void lift() => _stage(true);
  void land() => _stage(false);

  void _stage(bool staged) {
    if (_staged == staged) return;
    _staged = staged;
    _tell();
  }

  void stow() {
    if (_seats.isEmpty) return;
    _seats.clear();
    _tell();
  }

  void take(Object seat) {
    if (_seats.lastOrNull == seat) return;
    _seats
      ..remove(seat)
      ..add(seat);
    _tell();
  }

  void drop(Object seat) {
    if (_seats.remove(seat)) _tell();
  }

  void _tell() {
    if (!single || _closed) return;
    if (SchedulerBinding.instance.schedulerPhase !=
        SchedulerPhase.persistentCallbacks) {
      return notifyListeners();
    }
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (!_closed) notifyListeners();
    });
  }

  @override
  void dispose() {
    _closed = true;
    _pocket
      ?..remove()
      ..dispose();
    super.dispose();
  }
}
