import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/couch/book.dart';
import 'package:wordperch_playground/reader/front/series_order.dart';
import 'package:wordperch_playground/reader/library_session.dart';

import 'support/couch.dart';
import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _phone = Size(402, 874), _window = Size(1440, 900);
const _told = 'The boat comes back, and so does its owner.';
const _show = 'Show description';

List<Map<String, Object?>> _volumes({int finished = 1}) => [
  for (var id = 1; id < 4; id++)
    {
      ...FrontServer.book(id, status: id <= finished ? 'finished' : 'unread'),
      'number': id,
    },
];

Map<String, Object?> _detail(int id, {int finished = 1}) {
  final books = _volumes(finished: finished);
  return {
    'canRead': true,
    'book': books[id - 1],
    'about': {'summary': _told},
    'series': {
      'id': 'The Harbour',
      'name': 'The Harbour',
      'number': id,
      'books': books,
    },
    'sections': <Object>[],
    'notes': <Object>[],
    'contents': <Object>[],
  };
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('only a volume after the next one can give something away', () {
    String? before(int id, {int finished = 1}) =>
        SeriesOrder.before(Details.fromJson(_detail(id, finished: finished)));
    expect(before(1), isNull);
    expect(before(2), isNull);
    expect(before(3), 'Tide 2');
    expect(before(3, finished: 0), 'Tide 1');
    expect(before(3, finished: 2), isNull);
    final begun = _detail(3);
    begun['book'] = {
      ...begun['book']! as Map<String, Object?>,
      'status': 'reading',
    };
    expect(SeriesOrder.before(Details.fromJson(begun)), isNull);
    final alone = _detail(3)..remove('series');
    expect(SeriesOrder.before(Details.fromJson(alone)), isNull);
  });

  for (final (size, id, hidden) in [
    (_phone, 3, true),
    (_phone, 2, false),
    (_window, 3, true),
    (_window, 2, false),
  ]) {
    testWidgets(
      'About in the hold menu ${hidden ? 'asks before it tells' : 'tells'} '
      'on ${size.width.toInt()} points',
      variant: const TargetPlatformVariant({TargetPlatform.iOS}),
      (tester) async {
        final server = FrontServer(_volumes());
        await PhoneTour.run(
          tester,
          screen: size,
          replies: {
            '*': server.call,
            'books/$id/detail': _detail(id),
            'me/books/$id/marks': const <String, Object?>{},
          },
          (tour) async {
            await tour.visit(['library']);
            await tour.settle(20);
            final cover = find.byWidgetPredicate(
              (widget) => widget is CoverPress && widget.book.id == '$id',
            );
            if (size == _phone) {
              final finger = await tester.startGesture(
                tester.getCenter(cover.hitTestable().first),
              );
              for (var i = 0; i < 60; i++) {
                await tester.pump(const Duration(milliseconds: 16));
              }
              await finger.up();
              await tour.settle();
              await tour.tap('About the book');
            } else {
              await tester.tap(cover.hitTestable().first);
            }
            await tour.settle(30);
            expect(find.byType(BookDetails), findsOneWidget);
            expect(
              find.textContaining(_told, findRichText: true),
              hidden ? findsNothing : findsOneWidget,
            );
            expect(find.text(_show), hidden ? findsOneWidget : findsNothing);
            if (!hidden) return;
            await tour.tap(_show);
            await tour.settle(20);
            expect(
              find.text('This can give away what happens in Tide 2.'),
              findsOneWidget,
            );
            expect(find.text(_told), findsNothing);
            await tester.tap(find.text(_show).hitTestable());
            await tour.settle(20);
            expect(find.text(_told), findsOneWidget);
          },
        );
      },
    );
  }

  testWidgets('a TV asks before it tells', (tester) async {
    final details = Details.fromJson(_detail(3));
    final couch = await Couch.page(
      tester,
      CouchBook(
        LibrarySession(
          Access(
            Api(
              Uri.parse('http://localhost'),
              client: MockClient((_) async => http.Response('{}', 404)),
            ),
            browser: false,
          ),
          ReaderIdentity.fromJson({
            'id': 'r',
            'name': 'Reader',
            'role': 'reader',
          }),
        ),
        details.book,
        Future<Details>.value(details),
        read: (_) {},
        listen: (_) {},
        section: (_) {},
        more: (_, _) {},
        open: (CatalogBook _) {},
        retry: () {},
      ),
    );
    expect(find.text(_told), findsNothing);
    for (var i = 0; i < 6 && couch.focused != 'About this book'; i++) {
      await couch.press(Remote.arrowRight);
    }
    expect(couch.focused, 'About this book');
    await couch.press(Remote.select);
    await couch.settle();
    expect(find.text(_told), findsNothing);
    expect(
      find.text('This can give away what happens in Tide 2.'),
      findsOneWidget,
    );
    expect(couch.focused, _show);
    await couch.press(Remote.select);
    await couch.settle();
    expect(find.text(_told), findsOneWidget);
  });
}
