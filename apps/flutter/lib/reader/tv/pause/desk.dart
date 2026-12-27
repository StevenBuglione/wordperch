import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../ui/wp_symbol.dart' show WpSymbol;

enum PausePart { line, buttons, pills, cards }

abstract interface class PauseTrack {
  int get first;
  int get count;
  int get here;
  Future<bool>? playFrom(int step);
}

typedef PauseButton = ({
  String name,
  String? value,
  IconData? icon,
  WpSymbol? symbol,
  ValueChanged<BuildContext> run,
});

typedef PauseCard = ({
  String name,
  VoidCallback run,
  Widget Function(BuildContext context, bool lit) face,
});

class PausePanel {
  const PausePanel(
    this.id,
    this.name, {
    required this.width,
    required this.cards,
    this.first = 0,
    this.beside,
  });
  final Object id;
  final String name;
  final double width;
  final int first;
  final List<PauseCard> cards;
  final Widget? beside;
}

class PauseDesk extends ChangeNotifier {
  PauseTrack? track;
  List<PauseButton> buttons = const [];
  List<PausePanel> panels = const [];
  bool Function()? stays;
  final places = <int, BuildContext>{};

  bool scans = false;

  static const patience = Duration(seconds: 8);

  PausePart _part = PausePart.line;
  int _button = 0, _card = 0;
  Object? _pill;
  int? _step;
  bool _open = false, _quiet = false;
  Timer? _rest;

  bool get open => _open;
  bool get quiet => _quiet;
  PausePart get part => _part;
  bool get onLine => _part == PausePart.line;
  int? get step => _step;
  bool get stepping => _step != null;
  int get button => _button.clamp(0, buttons.isEmpty ? 0 : buttons.length - 1);

  int get _pillAt {
    final at = panels.indexWhere((one) => one.id == _pill);
    return at < 0 ? 0 : at;
  }

  PausePanel? get panel => switch (_part) {
    PausePart.pills ||
    PausePart.cards when panels.isNotEmpty => panels[_pillAt],
    _ => null,
  };

  int get card {
    final cards = panel?.cards.length ?? 0;
    return cards == 0 ? 0 : _card.clamp(0, cards - 1);
  }

  bool get closes => _open && (stepping || !_quiet);

  void take(PauseTrack next) {
    track = next;
    _pill = null;
    _button = _card = 0;
    stays = null;
    scans = _open = false;
    _step = null;
    _rest?.cancel();
  }

  void leave(PauseTrack mine) {
    if (track != mine) return;
    show(open: false);
    track = null;
    stays = null;
    scans = false;
  }

  void show({required bool open}) {
    if (open == _open) return;
    _open = open;
    _step = null;
    _part = PausePart.line;
    _quiet = false;
    open ? _wait() : _rest?.cancel();
  }

  void _wait() {
    _rest?.cancel();
    _rest = Timer(patience, () {
      if (!_open || _quiet) return;
      if (stepping || (stays?.call() ?? false)) return _wait();
      _hush();
    });
  }

  void _hush() {
    _quiet = true;
    _part = PausePart.line;
    notifyListeners();
  }

  void stir() {
    if (_open) _changed();
  }

  void _changed() {
    _quiet = false;
    _wait();
    notifyListeners();
  }

  void along(int by) {
    final track = this.track;
    if (track == null || track.count == 0) return;
    _part = PausePart.line;
    final next = ((_step ?? track.here) + by).clamp(
      track.first,
      track.first + track.count - 1,
    );
    _step = next == track.here ? null : next;
    _changed();
  }

  void look(int step) {
    final track = this.track;
    if (track == null) return;
    _part = PausePart.line;
    _step = step == track.here
        ? null
        : step.clamp(track.first, track.first + track.count - 1);
    _changed();
  }

  void across(int by) {
    switch (_part) {
      case PausePart.line:
        return along(by);
      case PausePart.buttons:
        _button = (button + by).clamp(0, buttons.length - 1);
      case PausePart.pills:
        _pill = panels[(_pillAt + by).clamp(0, panels.length - 1)].id;
      case PausePart.cards:
        _card = (card + by).clamp(0, panel!.cards.length - 1);
    }
    _changed();
  }

  void up() {
    if (stepping) return _wait();
    _part = switch (_part) {
      PausePart.line when buttons.isNotEmpty => PausePart.buttons,
      PausePart.cards => PausePart.pills,
      PausePart.pills => PausePart.line,
      final part => part,
    };
    _changed();
  }

  void down() {
    if (stepping) return _wait();
    switch (_part) {
      case PausePart.buttons:
        _part = PausePart.line;
      case PausePart.line when panels.isNotEmpty:
        _part = PausePart.pills;
      case PausePart.pills:
        _enter();
      case PausePart.line || PausePart.cards:
    }
    _changed();
  }

  void _enter() {
    final panel = this.panel;
    if (panel == null || panel.cards.isEmpty) return;
    _part = PausePart.cards;
    _card = panel.first;
  }

  void press() {
    switch (_part) {
      case PausePart.line:
        return;
      case PausePart.buttons:
        if (places[button] case final place?) buttons[button].run(place);
        return _wait();
      case PausePart.pills:
        _enter();
        return _changed();
      case PausePart.cards:
        panel?.cards.elementAtOrNull(card)?.run();
        return _wait();
    }
  }

  void point(PausePart part, int at) {
    if (stepping) return;
    switch (part) {
      case PausePart.line:
        break;
      case PausePart.buttons:
        _button = at;
      case PausePart.pills:
        _pill = panels.elementAtOrNull(at)?.id;
      case PausePart.cards:
        _card = at;
    }
    _part = part;
    _changed();
    if (part != PausePart.pills) press();
  }

  void back() {
    if (stepping) {
      _step = null;
      return _changed();
    }
    if (panel != null) {
      _part = PausePart.line;
      return _changed();
    }
    _rest?.cancel();
    _hush();
  }

  bool _going = false;

  Future<bool>? settle() {
    final step = _step, track = this.track;
    if (step == null || track == null) return null;
    if (_going) return Future.value(false);
    final going = track.playFrom(step);
    if (going != null) return _arrive(going);
    _step = null;
    notifyListeners();
    return null;
  }

  Future<bool> _arrive(Future<bool> going) async {
    _going = true;
    try {
      if (!await going) return false;
    } finally {
      _going = false;
    }
    _step = null;
    if (track != null) notifyListeners();
    return true;
  }

  @override
  void dispose() {
    _rest?.cancel();
    super.dispose();
  }
}
