import 'package:flutter/foundation.dart';

import '../../../data/api/calls.g.dart';
import '../../../data/api/models.g.dart' show ChapterPeopleState;
import '../../../data/catalog.dart';
import '../../library_session.dart';

typedef PersonMet = ({
  String name,
  String quote,
  String href,
  int start,
  bool here,
});
typedef FindsPeople = Future<List<PersonMet>> Function(String href, int at);

extension PeopleInBook on LibrarySession {
  FindsPeople peopleIn(CatalogBook book) => (href, at) async {
    final reply = await ApiCalls(
      api,
    ).readerChapterPeople(id: book.id, href: href, at: at);
    return [
      if (reply.state == ChapterPeopleState.known)
        for (final one in reply.people)
          (
            name: one.name_,
            quote: one.quote,
            href: one.href,
            start: one.start,
            here: one.here,
          ),
    ];
  };
}

class PeopleSoFar extends ChangeNotifier {
  PeopleSoFar(this._find);
  final FindsPeople _find;

  static const _moved = 1200;

  List<PersonMet> _met = const [];
  List<PersonMet> get met => _met;
  (String, int)? _asked;
  bool _closed = false;

  Future<void> look(String href, int at, {bool again = false}) async {
    if (_asked case (
      final chapter,
      final before,
    ) when !again && chapter == href && (at - before).abs() < _moved) {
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
        if (!one.here || one.href != href || one.start <= at) one,
    ];
    notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}
