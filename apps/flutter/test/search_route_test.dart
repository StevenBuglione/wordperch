import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/search/search_route.dart';

void main() {
  test('search from Home returns there even when the term changes', () {
    final route = SearchRoute()..enter('', fromHome: true);
    expect(route.keepGrid, isFalse);
    route.edit('red & blue');
    expect(route.location.hash, '#/search/red%20%26%20blue');
    final initial = route.revision;
    route.enter('new', fromHome: false);
    expect(route.returnHome, isTrue);
    expect(route.revision, greaterThan(initial));
    route.leave();
    route.edit('late');
    expect(route.location.hash, '#/library');
    expect(route.returnHome, isFalse);
  });
  test('search above a browsed library preserves its grid', () {
    final route = SearchRoute()
      ..visitLibrary()
      ..enter('', fromHome: false);
    expect(route.keepGrid, isTrue);
    expect(route.returnHome, isFalse);
    expect(route.location.hash, '#/search');
  });
}
