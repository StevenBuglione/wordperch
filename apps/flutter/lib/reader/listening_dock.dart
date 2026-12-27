import 'dart:async';
import 'package:flutter/widgets.dart';

import '../data/catalog.dart';
import 'listen_controller.dart';
import 'listening/heard_book.dart';
import 'player_seat.dart';

typedef ListeningItem = ({CatalogBook book, HeardBook player});

extension ListeningKind on ListeningItem {
  ListenController? get voice => switch (player) {
    final ListenController voice => voice,
    _ => null,
  };
  bool get heard => voice == null;
  Size get seat => PlayerSeat.barOf(heard: heard);

  void end() {
    final read = voice?.r;
    player.dispose();
    read?.dispose();
  }
}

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

  void follow(ListeningItem next) {
    final before = _item!;
    _item = next;
    notifyListeners();
    before.end();
  }

  ListeningItem take({bool expanding = false}) {
    final value = _item!;
    _item = null;
    WidgetsBinding.instance.removeObserver(this);
    if (expanding) {
      _departing = value;
    } else {
      notifyListeners();
    }
    return value;
  }

  void expanded(ListeningItem item) {
    if (_departing != item) return;
    _departing = null;
    notifyListeners();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    final player = _item?.player;
    if (player == null || state == AppLifecycleState.resumed) return;
    if (state == AppLifecycleState.paused ||
        state == AppLifecycleState.detached) {
      if (!player.keepsPlaying) player.pause();
    }
    if (!_saving) unawaited(player.save().catchError((Object _) => false));
  }

  void putDown(String book) {
    if (_item case final item?
        when item.book.id == book && !item.player.canPause) {
      _stop();
    }
  }

  bool setDown() {
    final item = _item;
    if (item == null || !item.heard || _saving) return false;
    item.player.pause();
    take();
    unawaited(
      item.player.save().catchError((Object _) => false).whenComplete(item.end),
    );
    return true;
  }

  Future<bool> finish() async {
    final item = _item;
    if (item == null) return true;
    final player = item.player;
    if (_saving) return false;
    _saving = true;
    player.pause();
    try {
      final saved = item.heard
          ? await player.save().then((_) => true, onError: (Object _) => true)
          : await player.save();
      if (!saved || player != _item?.player) return false;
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
    last?.end();
    super.dispose();
  }

  void _stop() {
    if (_item == null) return;
    take().end();
  }
}
