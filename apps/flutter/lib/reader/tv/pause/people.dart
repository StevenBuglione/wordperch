import 'package:flutter/foundation.dart';

import '../../../data/catalog.dart';
import '../../library_session.dart';

typedef PersonMet = ({String name, String quote, String href, int start});
typedef FindsPeople = Future<List<PersonMet>> Function(String href, int at);

extension PeopleInBook on LibrarySession {
  FindsPeople chapterPeople(CatalogBook book) =>
      (href, at) async => const [];
}

class ChapterPeople extends ChangeNotifier {
  ChapterPeople(this._find);
  final FindsPeople _find;

  static const _moved = 1200;

  List<PersonMet> _met = const [];
  List<PersonMet> get met => _met;
  (String, int)? _asked;
  bool _closed = false;

  Future<void> look(String href, int at) async {
    if (_asked case (
      final chapter,
      final before,
    ) when chapter == href && (at - before).abs() < _moved) {
      return;
    }
    if (_asked?.$1 != href) _met = const [];
    final asked = _asked = (href, at);
    List<PersonMet> found;
    try {
      found = await _find(href, at);
    } on Object catch (_) {
      if (_asked == asked) _asked = null;
      return;
    }
    if (_closed || _asked != asked) return;
    _met = [
      for (final one in found)
        if (one.href == href && one.start <= at) one,
    ];
    notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}
