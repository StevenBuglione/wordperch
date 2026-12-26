import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/lending.dart';
import '../data/pairing.dart';
import '../data/remote.dart';
import 'book_keep.dart';
import 'library_session.dart';
import 'recording_keep.dart';

typedef PairedScreen = ({String id, String name});

class BookMenuAnswers extends ChangeNotifier {
  BookMenuAnswers(this.session, this.book);
  final LibrarySession session;
  final CatalogBook book;
  late final lending = Lending(session.api, book.id);
  late final remote = RemoteControl(session.api);
  Json? marks;
  BookLoans? loans;
  bool loansKnown = false, _closed = false;
  List<PairedScreen> screens = const [];
  final _heard = <String, RemoteNow?>{};
  BookKeep? keep;
  RecordingKeep? heard;

  bool get _asks => !session.offline && !session.api.isDisplay;
  bool get _text => !book.recorded;

  bool waitsFor(PairedScreen screen) => !_heard.containsKey(screen.id);
  RemoteNow? on(PairedScreen screen) => switch (_heard[screen.id]) {
    final now? when now.live => now,
    _ => null,
  };

  bool get lends => switch (loans) {
    final loans? =>
      loans.enabled || loans.borrowed != null || loans.lent.isNotEmpty,
    null => false,
  };

  Future<Json> askMarks() async => marks = await session.browse.marks(book.id);

  void ask() {
    if (keep == null) {
      if (session.downloads case final downloads? when _text) {
        keep = BookKeep(downloads, book)..addListener(_tell);
      }
    } else {
      unawaited(keep!.look());
    }
    if (heard == null) {
      heard = RecordingKeep.of(session.downloads, book)?..addListener(_tell);
    } else {
      unawaited(heard!.look());
    }
    if (!_asks) {
      loansKnown = true;
      return;
    }
    if (_text) {
      unawaited(askLoans());
    } else {
      loansKnown = true;
    }
    unawaited(_askScreens());
  }

  Future<void> askLoans() async {
    try {
      loans = await lending.load();
    } on Object catch (_) {}
    loansKnown = true;
    _tell();
  }

  Future<void> _askScreens() async {
    try {
      screens = [
        for (final screen in await Pairing(session.api).devices())
          (id: screen['id'] as String, name: screen['name'] as String),
      ];
      _tell();
      await Future.wait(screens.map(_hear));
    } on Object catch (_) {}
  }

  Future<void> _hear(PairedScreen screen) async {
    RemoteNow? now;
    try {
      now = await remote.now(screen.id);
    } on Object catch (_) {}
    _heard[screen.id] = now;
    _tell();
  }

  void _tell() {
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    keep?.dispose();
    heard?.dispose();
    super.dispose();
  }
}
