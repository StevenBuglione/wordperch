import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/cover_size.dart';
import 'package:wordperch_playground/reader/held_covers.dart';

class _Server {
  _Server({this.sized = true});
  final bool sized;
  final asked = <String>[];
  final failing = <CoverSize>{};

  late final covers = HeldCovers(_fetch, sizes: true, most: 3);

  Future<SizedCover> _fetch(String id, CoverSize size) async {
    asked.add('$id ${size.name}');
    await Future<void>.delayed(Duration.zero);
    if (failing.contains(size)) throw StateError('away');
    final given = sized ? size : CoverSize.whole;
    return (bytes: Uint8List.fromList([given.index + 1]), size: given);
  }

  Future<int?> held(String id, int pixels) async =>
      (await covers.cover(id, pixels))?.bytes.single;
}

void main() {
  test('the smallest size that covers what is drawn', () {
    expect(CoverSize.atLeast(1), CoverSize.small);
    expect(CoverSize.atLeast(240), CoverSize.small);
    expect(CoverSize.atLeast(241), CoverSize.medium);
    expect(CoverSize.atLeast(540), CoverSize.medium);
    expect(CoverSize.atLeast(541), CoverSize.whole);
  });

  test('a page asking twice at once loads the larger one only', () async {
    final server = _Server();
    final both = await Future.wait([
      server.held('a', CoverSize.tint),
      server.held('a', 312),
    ]);
    expect(both, [2, 2]);
    expect(server.asked, ['a medium']);
  });

  test('a cover held in a bigger size is used again', () async {
    final server = _Server();
    await server.held('a', 900);
    expect(await server.held('a', 100), 3);
    expect(await server.held('a', 500), 3);
    expect(server.asked, ['a whole']);
  });

  test(
    'a bigger place loads the bigger size and small ones keep theirs',
    () async {
      final server = _Server();
      expect(await server.held('a', 100), 1);
      expect(await server.held('a', 900), 3);
      expect(await server.held('a', 100), 1);
      expect(server.asked, ['a small', 'a whole']);
    },
  );

  test('a server without sizes is asked once', () async {
    final server = _Server(sized: false);
    expect(await server.held('a', 100), 3);
    expect(await server.held('a', 900), 3);
    expect(server.asked, ['a small']);
  });

  test('the smaller cover stays when the bigger one can’t be had', () async {
    final server = _Server()..failing.add(CoverSize.whole);
    expect(await server.held('a', 100), 1);
    expect(await server.held('a', 900), 1);
    expect(await server.held('a', 900), 1);
    expect(server.asked, ['a small', 'a whole']);
  });

  test('two sizes that fail together never wait for each other', () async {
    final server = _Server()..failing.addAll(CoverSize.values);
    final small = server.held('a', 100);
    await Future<void>.delayed(Duration.zero);
    final both = await Future.wait([
      small,
      server.held('a', 900),
    ]).timeout(const Duration(seconds: 2));
    expect(both, [null, null]);
    expect(server.asked, ['a small', 'a whole']);
  });

  test('the cover seen longest ago makes room', () async {
    final server = _Server();
    for (final id in ['a', 'b', 'c', 'a', 'd', 'a', 'b']) {
      await server.held(id, 100);
    }
    expect(server.asked, [
      'a small',
      'b small',
      'c small',
      'd small',
      'b small',
    ]);
  });
}
