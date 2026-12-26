import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listening_dock.dart';
import '../player_pull.dart';
import 'heard_book.dart';
import 'heard_jacket.dart';
import 'heard_page.dart';

class HeardDoor {
  HeardDoor(
    this.session,
    this.dock, {
    required this.parked,
    this.docks = true,
  }) {
    dock.addListener(_tell);
  }
  final LibrarySession session;
  final ListeningDock dock;
  final ValueChanged<ListeningItem> parked;
  final bool docks;
  HeardBook? _open;

  bool get open => _open != null;

  HeardBook? _resting;

  void _tell() {
    session.heard.value =
        _open ??
        switch (dock.visibleItem) {
          final item? when item.heard => item.player,
          _ => null,
        };
    final resting = switch (dock.item) {
      final item? when item.heard => item.player,
      _ => null,
    };
    if (resting == _resting) return;
    _resting?.removeListener(_keepOurs);
    _resting = resting?..addListener(_keepOurs);
  }

  void _keepOurs() {
    final book = _resting;
    if (book != null && book.playing && book.elsewhere != null) book.stayHere();
  }

  bool holds(String id) => switch (dock.item) {
    final item? => item.heard && item.player.id == id,
    null => false,
  };

  Future<CatalogBook?> show(
    BuildContext context,
    HeardBook book, {
    Rect? from,
    Rect? lifted,
    bool contents = false,
  }) async {
    final back = dock.item != null;
    final item = back
        ? dock.take(expanding: true)
        : (book: heardJacket(session, book), player: book);
    final heard = item.player;
    if (!identical(heard, book)) book.dispose();
    final display = displayOf(context);
    final navigator = Navigator.of(context);
    var closing = false;
    CatalogBook? instead;
    late final ReaderRoute<void> route;
    void close() {
      if (closing || !route.isCurrent) return;
      closing = true;
      heard.pause();
      navigator.pop();
    }

    route = ReaderRoute<void>(
      settings: RouteSettings(
        arguments: ReaderLocation(['heard', heard.id], heard.title),
      ),
      listening: true,
      mobile: display.mobile,
      portraitDock: display.mobile && !display.short,
      dockBounds: from,
      dockViewport: MediaQuery.sizeOf(context),
      lifted: lifted,
      expanded: back ? () => dock.expanded(item) : null,
      reduced: MediaQuery.disableAnimationsOf(context),
      builder: (_) => HeardPage(
        session,
        heard,
        contents: contents,
        close: close,
        instead: (written) {
          instead = written;
          close();
        },
        minimize: docks
            ? () {
                if (closing || !route.isCurrent) return;
                route.docking = true;
                _park(item);
                navigator.pop();
              }
            : null,
      ),
    );
    _open = heard;
    heard.music?.minimized(on: false);
    _tell();
    await navigator.push(route);
    if (_open != heard) return null;
    if (closing || !docks || dock.item != null || !navigator.mounted) {
      _open = null;
      _tell();
      heard.pause();
      await Future.wait([_keep(heard), route.completed]);
      heard.dispose();
    } else {
      _park(item);
    }
    return instead;
  }

  void _park(ListeningItem item) {
    _open = null;
    item.player.music?.minimized(on: true);
    dock.park(item);
    unawaited(_keep(item.player));
    parked(item);
  }

  Future<void> rest() async {
    final heard = _open;
    if (heard == null) return;
    heard.pause();
    await _keep(heard);
  }

  static Future<bool> _keep(HeardBook heard) =>
      heard.save().catchError((Object _) => false);

  void dispose() {
    _resting?.removeListener(_keepOurs);
    dock.removeListener(_tell);
  }
}

Future<bool> finishListening(BuildContext context, ListeningDock dock) async {
  try {
    final saved = await dock.finish();
    if (!context.mounted) return false;
    if (!saved) toast(context, context.words.clientYourPlaceChanged);
    return saved;
  } on Object catch (error) {
    if (context.mounted) toast(context, humanError(error));
    return false;
  }
}
