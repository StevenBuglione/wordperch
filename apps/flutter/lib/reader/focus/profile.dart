import 'dart:async';

import 'package:flutter/widgets.dart';

import '../../data/focus_store.dart';
import '../../data/reader_fonts.dart';
import '../../domain/focus_design.dart';

class FocusProfile extends ChangeNotifier with WidgetsBindingObserver {
  FocusProfile(this.fonts)
    : store = FocusStore(fonts.api.server, fonts.reader) {
    WidgetsBinding.instance.addObserver(this);
    ready = _restore();
  }
  final ReaderFonts fonts;
  final FocusStore store;
  late final Future<void> ready;
  FocusCollection collection = FocusCollection();
  FocusDesign get design => collection.current;
  bool loaded = false;
  String? family;
  bool fontUnavailable = false;
  Timer? _pending;
  bool _closed = false;
  double _covered = 0;
  double get covered => _covered;
  set covered(double height) {
    if (_closed || (height - _covered).abs() < .5) return;
    _covered = height;
    notifyListeners();
  }

  int _fontRevision = 0;

  Future<void> _restore() async {
    final data = await store.read();
    if (_closed) return;
    collection = data;
    loaded = true;
    notifyListeners();
    await _loadFont();
  }

  Future<void> _loadFont() async {
    final turn = ++_fontRevision;
    final font = design.family;
    family = null;
    fontUnavailable = false;
    if (font == null || !font.startsWith('font:')) return;
    String? alias;
    try {
      alias = await fonts.load(font);
    } on Object {
      alias = null;
    }
    if (!_closed && turn == _fontRevision) {
      family = alias;
      fontUnavailable = alias == null;
      notifyListeners();
    }
  }

  void update(FocusDesign design) => change((c) => c.update(design));
  void brightness(int value) => change((c) => c.brightness = value);
  void change(void Function(FocusCollection) apply) {
    if (!loaded || _closed) return;
    final font = design.family;
    apply(collection);
    if (font != design.family) unawaited(_loadFont());
    _pending?.cancel();
    _pending = Timer(const Duration(milliseconds: 160), flush);
    notifyListeners();
  }

  Future<void> flush() async {
    if (_pending == null) return;
    _pending?.cancel();
    _pending = null;
    final before = store.available;
    await store.save(collection);
    if (!_closed && before != store.available) notifyListeners();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed) unawaited(flush());
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _closed = true;
    unawaited(flush());
    super.dispose();
  }
}
