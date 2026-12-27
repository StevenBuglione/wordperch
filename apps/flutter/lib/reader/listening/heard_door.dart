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

typedef HeardWayOn = ({CatalogBook book, bool page});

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
  HeardElsewhere? _asking;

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
    final book = _resting, there = book?.elsewhere;
    if (book == null || there == null || !book.playing) return;
    if (!there.begun) return book.stayHere();
    if (_asking == there) return;
    _asking = there;
    session.playRecording?.call(book);
  }

  bool holds(String id) => switch (dock.item) {
    final item? => item.heard && item.player.id == id,
    null => false,
  };

  ValueNotifier<ListeningItem>? _page;

  bool follow(HeardBook ended, HeardBook next) {
    final page = _page;
    if (page != null && page.value.player == ended && _open == ended) {
      _open = next;
      page.value = (book: heardJacket(session, next), player: next);
      ended.dispose();
      _tell();
      return true;
    }
    final docked = dock.item;
    if (docked == null || docked.player != ended || dock.saving) return false;
    final item = (book: heardJacket(session, next), player: next);
    next.music?.minimized(on: true);
    dock.follow(item);
    parked(item);
    return true;
  }

  Future<HeardWayOn?> show(
    BuildContext context,
    HeardBook book, {
    Rect? from,
    Rect? lifted,
    bool contents = false,
  }) async {
    final back = dock.item != null;
    final first = back
        ? dock.take(expanding: true)
        : (book: heardJacket(session, book), player: book);
    final page = _page = ValueNotifier(first);
    if (!identical(first.player, book)) book.dispose();
    final display = displayOf(context);
    final navigator = Navigator.of(context);
    var closing = false;
    HeardWayOn? onward;
    late final ReaderRoute<void> route;
    void close() {
      if (closing || !route.isCurrent) return;
      closing = true;
      page.value.player.pause();
      navigator.pop();
    }

    route = ReaderRoute<void>(
      settings: RouteSettings(
        arguments: ReaderLocation([
          'heard',
          first.player.id,
        ], first.player.title),
      ),
      listening: true,
      mobile: display.mobile,
      portraitDock: display.mobile && !display.short,
      dockBounds: from,
      dockViewport: MediaQuery.sizeOf(context),
      lifted: lifted,
      expanded: back ? () => dock.expanded(first) : null,
      reduced: MediaQuery.disableAnimationsOf(context),
      builder: (_) => ValueListenableBuilder(
        valueListenable: page,
        builder: (_, item, _) => HeardPage(
          session,
          item.player,
          key: ObjectKey(item.player),
          contents: contents && identical(item.player, first.player),
          close: close,
          instead: (written) {
            onward = (book: written, page: false);
            close();
          },
          about: docks
              ? (shelved) {
                  onward = (book: shelved, page: true);
                  close();
                }
              : null,
          minimize: docks
              ? () {
                  if (closing || !route.isCurrent) return;
                  route.docking = true;
                  _park(page.value);
                  navigator.pop();
                }
              : null,
        ),
      ),
    );
    _open = first.player;
    first.player.music?.minimized(on: false);
    _tell();
    await navigator.push(route);
    final item = page.value;
    _page = null;
    if (_open != item.player) return null;
    if (closing || !docks || dock.item != null || !navigator.mounted) {
      _open = null;
      _tell();
      item.player.pause();
      await Future.wait([_keep(item.player), route.completed]);
      item.player.dispose();
    } else {
      _park(item);
    }
    return onward;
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
    final open = _open;
    _open = null;
    open?.dispose();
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
