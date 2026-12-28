import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/steady_place.dart';

import 'support/place_server.dart';

void main() {
  void phone(
    String name,
    Future<void> Function(WidgetTester, PlaceServer, ReadingSession) body, {
    bool downloaded = false,
  }) => testWidgets(
    name,
    (tester) => DeviceStorage({}).isolate(() async {
      final server = PlaceServer();
      final books = downloaded ? await server.kept() : null;
      ReadingSession? opened;
      unawaited(
        ReadingSession.open(
          server.api,
          'ann',
          'harbor',
          null,
          downloads: books == null
              ? null
              : Downloads(books, server.api, 'ann', allowed: true),
        ).then((r) => opened = r),
      );
      for (var i = 0; i < 50 && opened == null; i++) {
        await tester.pump(const Duration(milliseconds: 1));
      }
      final r = opened!;
      await body(tester, server, r);
      r.dispose();
      await tester.pump(const Duration(seconds: 1));
    }),
  );

  Future<void> wait(WidgetTester tester, Duration time) async {
    await tester.pump(time);
    for (var i = 0; i < 10; i++) {
      await tester.pump(const Duration(milliseconds: 1));
    }
    for (var i = 0; i < 10; i++) {
      await tester.pump(const Duration(milliseconds: 1));
    }
  }

  phone('a page turned inside a chapter is saved while the book is open', (
    tester,
    server,
    r,
  ) async {
    r.seek(500);
    await wait(tester, SteadyPlace.rest);
    expect(server.place, ('a', 500));
    await wait(tester, SteadyPlace.often * 3);
    expect(server.saves, 1, reason: 'a book lying open is not saved again');
  });

  phone('a paused book asks the server for nothing', (tester, server, r) async {
    r.speaking.value = true;
    r.spoken(700);
    await wait(tester, SteadyPlace.often);
    r.speaking.value = false;
    await wait(tester, SteadyPlace.rest);
    expect((server.place, server.saves), (('a', 700), 1));
    final asked = server.asked;
    await wait(tester, SteadyPlace.often * 6);
    expect(server.asked, asked, reason: 'a minute of pause');
    r.spoken(700);
    r.seek(700);
    await wait(tester, SteadyPlace.often * 3);
    expect(server.asked, asked, reason: 'the place was named but never moved');
    r.seek(900);
    r.seek(700);
    await wait(tester, SteadyPlace.often * 3);
    expect(server.asked, asked, reason: 'looked ahead and came back');
    r.seek(701);
    await wait(tester, SteadyPlace.rest);
    expect((server.place, server.asked), (('a', 701), asked + 1));
  });

  phone('listening for a minute saves once every ten seconds', (
    tester,
    server,
    r,
  ) async {
    r.speaking.value = true;
    final asked = server.asked;
    for (var at = 1; at <= 60; at++) {
      r.spoken(at * 10);
      await tester.pump(const Duration(seconds: 1));
    }
    expect(server.saves, inInclusiveRange(5, 6));
    expect(server.asked - asked, server.saves, reason: 'and nothing beside it');
    r.speaking.value = false;
    await wait(tester, SteadyPlace.rest);
  });

  phone('a page turned while a slow save runs is saved right after it', (
    tester,
    server,
    r,
  ) async {
    final slow = server.silence = Completer<void>();
    r.seek(500);
    await wait(tester, SteadyPlace.rest);
    r.seek(900);
    await wait(tester, SteadyPlace.rest);
    expect(server.saves, 0);
    server.silence = null;
    slow.complete();
    await wait(tester, const Duration(milliseconds: 1));
    expect(server.place, ('a', 900));
    await wait(tester, SteadyPlace.often * 3);
    expect(server.saves, 2);
  });

  phone('a place read without a network arrives when the network is back', (
    tester,
    server,
    r,
  ) async {
    server.away = true;
    r.seek(500);
    await wait(tester, SteadyPlace.rest);
    await wait(tester, SteadyPlace.often);
    expect(server.saves, 0);
    server.away = false;
    await wait(tester, SteadyPlace.often);
    expect(server.place, ('a', 500));
    await wait(tester, SteadyPlace.often * 3);
    expect(server.saves, 1);
  }, downloaded: true);

  phone('a book read aloud is saved every few seconds', (
    tester,
    server,
    r,
  ) async {
    r.speaking.value = true;
    r.spoken(700);
    await wait(tester, SteadyPlace.rest);
    expect(server.saves, 0);
    await wait(tester, SteadyPlace.often);
    expect(server.place, ('a', 700));
    r.spoken(760);
    r.speaking.value = false;
    await wait(tester, SteadyPlace.rest);
    expect(server.place, ('a', 760), reason: 'stopping saves at once');
  });

  phone('a place another device left further back asks nothing', (
    tester,
    server,
    r,
  ) async {
    r.seek(2000);
    server.tv(0, 40);
    await wait(tester, SteadyPlace.rest);
    expect(server.place, ('a', 2000));
    expect(r.journal.conflicted, isFalse);
    expect(r.stopped.further, isNull);
  });

  phone('a place further on is offered and never written over', (
    tester,
    server,
    r,
  ) async {
    r.seek(500);
    server.tv(2, 900);
    await wait(tester, SteadyPlace.rest);
    expect(server.place, ('c', 900));
    expect(r.stopped.further?.device, 'Living Room TV');
    unawaited(r.stopped.goFurther());
    await wait(tester, const Duration(milliseconds: 1));
    expect((r.href, r.offset), ('c', 900));
    r.seek(1200);
    await wait(tester, SteadyPlace.rest);
    expect(server.place, ('c', 1200));
  });
}
