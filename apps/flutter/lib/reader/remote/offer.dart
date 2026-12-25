import 'package:flutter/foundation.dart';

import '../../data/remote.dart';
import '../tv_watch.dart';

class TvOffer extends ChangeNotifier {
  TvOffer(this.tvs);
  final TvWatch tvs;
  final _declined = <String>{};
  String _facts = '';

  bool get on => tvs.on.isNotEmpty;

  RemoteNow? get handing => tvs.on
      .where((tv) => tv.handoff != null && !_declined.contains(tv.handoff!.id))
      .firstOrNull;
  RemoteNow? get typing => tvs.on.where((tv) => tv.field != null).firstOrNull;
  RemoteNow? get reading =>
      tvs.reading.where((tv) => tv.playing).firstOrNull ??
      tvs.reading.firstOrNull;
  RemoteNow? get first => reading ?? tvs.on.firstOrNull;
  RemoteNow? get asks => handing ?? typing;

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
          tv.data['bookId'],
          tv.data['title'],
          tv.chapter,
          tv.field?.id,
          tv.handoff?.id,
          _declined.contains(tv.handoff?.id),
        ].join('|'),
    ].join('\n');
    if (next == _facts) return;
    _facts = next;
    notifyListeners();
  }
}
