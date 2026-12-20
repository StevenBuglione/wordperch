import 'dart:async';
import 'package:flutter/widgets.dart';

import '../data/catalog.dart';
import 'listen_controller.dart';

typedef ListeningItem = ({CatalogBook book, ListenController player});

class ListeningDock extends ChangeNotifier with WidgetsBindingObserver {
  ListeningItem? _item, _departing;
  ListeningItem? get visibleItem => _item ?? _departing;
  bool _saving = false;
  ListeningItem? get item => _item;
  bool get saving => _saving;

  void park(ListeningItem item) {
    assert(_item == null);
    _departing = null;
    _item = item;
    WidgetsBinding.instance.addObserver(this);
    notifyListeners();
  }

  ListeningItem take({bool expanding = false}) {
    final value = _item!;
    _item = null;
    WidgetsBinding.instance.removeObserver(this);
    if (expanding) {
      _departing = value;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (_departing != value) return;
        _departing = null;
        notifyListeners();
      });
    } else {
      notifyListeners();
    }
    return value;
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    final player = _item?.player;
    if (player == null || state == AppLifecycleState.resumed) return;
    if (state == AppLifecycleState.paused ||
        state == AppLifecycleState.detached) {
      player.pause();
    }
    if (!_saving) unawaited(player.r.save().catchError((Object _) => false));
  }

  Future<bool> finish() async {
    final player = _item?.player;
    if (player == null) return true;
    if (_saving) return false;
    _saving = true;
    player.pause();
    try {
      if (!await player.r.save() || player != _item?.player) return false;
      _stop();
      return true;
    } finally {
      _saving = false;
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    final last = _item;
    _departing = null;
    _item = null;
    last?.player.dispose();
    last?.player.r.dispose();
    super.dispose();
  }

  void _stop() {
    if (_item == null) return;
    final player = take().player;
    player.dispose();
    player.r.dispose();
  }
}
