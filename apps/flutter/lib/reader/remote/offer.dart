import 'package:flutter/foundation.dart';

import '../../data/reading_settings.dart';
import '../../data/remote.dart';
import '../reading_spot.dart';
import '../tv_link.dart' show wayNamed;
import '../tv_watch.dart';

typedef TvBeside = ({RemoteNow tv, bool here, VoidCallback open});

class TvOffer extends ChangeNotifier {
  TvOffer(this.tvs);
  final TvWatch tvs;
  final _declined = <String>{};
  String _facts = '';
  int _pages = 0;

  bool get on => tvs.on.isNotEmpty;

  RemoteNow? get handing => tvs.on
      .where((tv) => tv.handoff != null && !_declined.contains(tv.handoff!.id))
      .firstOrNull;
  RemoteNow? get typing => tvs.on
      .where((tv) => tv.field != null && !_declined.contains(tv.field!.id))
      .firstOrNull;
  RemoteNow? get reading =>
      tvs.reading.where((tv) => tv.playing).firstOrNull ??
      tvs.reading.firstOrNull;
  RemoteNow? get first => reading ?? tvs.on.firstOrNull;
  RemoteNow? get asks => _pages > 0 ? null : handing ?? typing;

  void pageOpened({required bool on}) {
    _pages += on ? 1 : -1;
    notifyListeners();
  }

  ReadingSpot? spot(ReadingSpot? here) {
    final tv = reading;
    if (tv == null || tv.data['bookId'] == here?.book.id) return null;
    if (here != null && !tv.playing) return null;
    return ReadingSpot(
      tv.book,
      wayNamed(tv.mode) ?? ReadingWay.focus,
      null,
      tv.percent ?? 0,
      here: true,
    );
  }

  RemoteNow? holding(String book) {
    final same = tvs.reading.where((tv) => tv.data['bookId'] == book);
    return same.where((tv) => tv.playing).firstOrNull ?? same.firstOrNull;
  }

  TvBeside? beside(String book, VoidCallback open) {
    final holds = holding(book), tv = holds ?? first;
    return tv == null ? null : (tv: tv, here: holds != null, open: open);
  }

  void decline(String handoff) {
    if (_declined.add(handoff)) _look();
  }

  bool declined(String handoff) => _declined.contains(handoff);

  @override
  void addListener(VoidCallback listener) {
    if (!hasListeners) tvs.addListener(_look);
    super.addListener(listener);
  }

  @override
  void removeListener(VoidCallback listener) {
    super.removeListener(listener);
    if (!hasListeners) tvs.removeListener(_look);
  }

  void _look() {
    final next = [
      for (final tv in tvs.on)
        [
          tv.id,
          tv.name,
          tv.reading,
          tv.playing,
          tv.mode,
          tv.percent,
          tv.data['bookId'],
          tv.data['title'],
          tv.can('settle'),
          tv.chapter,
          tv.field?.id,
          tv.handoff?.id,
          _declined.contains(tv.handoff?.id),
          _declined.contains(tv.field?.id),
        ].join('|'),
    ].join('\n');
    if (next == _facts) return;
    _facts = next;
    notifyListeners();
  }
}
