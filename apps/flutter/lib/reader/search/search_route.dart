import 'package:flutter/foundation.dart';

import '../../data/location.dart';

class SearchRoute {
  String? _query;
  bool _returnHome = false;
  bool _browsed = false;
  int _revision = 0;
  final asked = ValueNotifier('');

  int get revision => _revision;
  String? get query => _query;
  bool get searching => _query != null;
  bool get keepGrid => _browsed || !searching;
  bool get returnHome => searching && _returnHome;
  ReaderLocation get location => switch (_query) {
    null => const ReaderLocation(['library'], 'Library'),
    final term => ReaderLocation([
      'search',
      if (term.isNotEmpty) term,
    ], 'Search'),
  };

  void enter(String term, {required bool fromHome}) {
    if (!searching) _returnHome = fromHome;
    _query = term;
    _revision++;
  }

  void ask(String words) {
    enter(words, fromHome: false);
    asked.value = '';
    asked.value = words;
  }

  void dispose() => asked.dispose();

  void edit(String value) {
    if (searching) _query = value;
  }

  void leave() {
    _query = null;
    _returnHome = false;
  }

  void visitLibrary() {
    if (!searching) _browsed = true;
  }
}
