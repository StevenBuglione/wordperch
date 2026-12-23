import 'package:flutter/widgets.dart';

typedef NoteSpot = ({String page, String? block});

class OpenNote extends ChangeNotifier {
  OpenNote(this._reach);
  final Future<bool> Function(String page, String change, int revision) _reach;
  NoteSpot? _at;
  bool _closed = false;
  Future<void> Function()? settled;

  NoteSpot? get at => _at;

  void turn(NoteSpot? next) {
    if (_closed || next == _at) return;
    _at = next;
    notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    settled = null;
    super.dispose();
  }

  void leave(String page) {
    if (_at?.page != page) return;
    settled = null;
    turn(null);
  }

  Future<bool> shows(String page, String change, int revision) async {
    if (!await _reach(page, change, revision)) return false;
    WidgetsBinding.instance.ensureVisualUpdate();
    await WidgetsBinding.instance.endOfFrame;
    if (_at?.page == page) await settled?.call();
    return true;
  }
}
