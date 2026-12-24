import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/access_page.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/signed_in_check.dart';
import 'package:wordperch_playground/reader/workspace.dart';

import 'support/phone_tour.dart';

const _iphone = TargetPlatformVariant({TargetPlatform.iOS});
const _addOns = 'GET plugin-views';
const _me = 'GET me';
final _workspace = find.byType(Workspace, skipOffstage: false);
final _bookPage = find.byType(BookDetails, skipOffstage: false);

http.Response _refused() => http.Response('{"code":"sign_in_required"}', 401);

ReaderIdentity _reader(String id) =>
    ReaderIdentity.fromJson({'id': id, 'name': 'Reader', 'role': 'reader'});

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> openBook(WidgetTester tester, PhoneTour tour) async {
    await tester.tap(find.byType(SeatedCover).hitTestable().first);
    await tour.settle(20);
  }

  void visit(
    String name,
    Future<void> Function(WidgetTester tester, PhoneTour tour, _Server server)
    body,
  ) => testWidgets(name, (tester) async {
    final server = _Server();
    await PhoneTour.run(
      tester,
      (tour) => body(tester, tour, server),
      screen: const Size(402, 874),
      replies: server.replies,
    );
  }, variant: _iphone);

  visit('a refused add-on leaves the book page open', (
    tester,
    tour,
    server,
  ) async {
    final workspace = tester.state(_workspace);
    final before = server.asked;
    server.refusing = true;
    await openBook(tester, tour);
    expect(server.refusals, isPositive);
    expect(server.asked - before, 1);
    expect(find.byType(BookDetails), findsOneWidget);
    expect(tour.labels, contains('Chapters'));
    expect(tester.state(_workspace), same(workspace));
  });

  visit('repeated refusals ask who is signed in once', (
    tester,
    tour,
    server,
  ) async {
    final before = server.asked;
    server.refusing = true;
    await openBook(tester, tour);
    for (var i = 0; i < 10; i++) {
      await expectLater(
        tour.api.get(Operation.pluginViews, query: {'slot': 'home'}),
        throwsA(isA<ApiFailure>()),
      );
      await tour.settle(2);
    }
    expect(server.asked - before, 1);
    expect(find.byType(BookDetails), findsOneWidget);
  });

  visit('a reader who was signed out goes to the sign-in page', (
    tester,
    tour,
    server,
  ) async {
    await openBook(tester, tour);
    await tour.api.call(Operation.signOut);
    server.refusing = true;
    await expectLater(
      tour.api.get(Operation.pluginViews, query: {'slot': 'home'}),
      throwsA(isA<ApiFailure>()),
    );
    await tour.settle();
    expect(_bookPage, findsNothing);
    expect(_workspace, findsNothing);
    expect(find.byType(AccessPage), findsOneWidget);
  });

  visit('a different reader starts a new workspace', (
    tester,
    tour,
    server,
  ) async {
    final workspace = tester.state(_workspace);
    server
      ..refusing = true
      ..me = {'id': 'someone-else', 'name': 'Robin', 'role': 'reader'};
    await openBook(tester, tour);
    expect(_bookPage, findsNothing);
    expect(tester.state(_workspace), isNot(same(workspace)));
    expect(tour.session.reader.id, 'someone-else');
  });

  group('the check', () {
    late int asked;
    late List<ReaderIdentity?> left;
    late Future<ReaderIdentity?> Function() answer;
    late SignedInCheck check;

    setUp(() {
      asked = 0;
      left = [];
      answer = () async => _reader('a');
      check = SignedInCheck(
        _reader('a'),
        ask: () {
          asked++;
          return answer();
        },
        left: left.add,
      );
    });
    tearDown(() => check.close());

    testWidgets('looks again later when refusals go on', (tester) async {
      check
        ..refused()
        ..refused();
      await tester.pump();
      expect(asked, 1);
      check
        ..refused()
        ..refused();
      await tester.pump(const Duration(seconds: 29));
      expect(asked, 1);
      answer = () async => null;
      await tester.pump(const Duration(seconds: 1));
      expect(asked, 2);
      expect(left, [null]);
      check.refused();
      expect(asked, 2);
    });

    testWidgets('stays quiet once refusals stop', (tester) async {
      check.refused();
      await tester.pump(const Duration(minutes: 5));
      expect(asked, 1);
      expect(left, isEmpty);
    });

    testWidgets('keeps the reader when nobody answers', (tester) async {
      answer = () async => throw const ApiFailure(0, 'network');
      check.refused();
      await tester.pump(const Duration(seconds: 31));
      expect(left, isEmpty);
      answer = () async => _reader('b');
      check.refused();
      await tester.pump();
      expect(left.single?.id, 'b');
    });

    testWidgets('says nothing after it is closed', (tester) async {
      final held = Completer<ReaderIdentity?>();
      answer = () => held.future;
      check
        ..refused()
        ..close();
      held.complete(null);
      await tester.pump();
      expect(left, isEmpty);
    });
  });
}

class _Server {
  bool refusing = false;
  int refusals = 0, asked = 0;
  Json? me;

  late final replies = <String, Object>{_addOns: _addOnReply, _me: _meReply};

  http.Response? _addOnReply() {
    if (!refusing) return null;
    refusals++;
    return _refused();
  }

  http.Response? _meReply() {
    asked++;
    return me == null
        ? null
        : http.Response(
            jsonEncode(me),
            200,
            headers: {'content-type': 'application/json'},
          );
  }
}
