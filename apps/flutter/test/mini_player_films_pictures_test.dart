@Tags(['impeller'])
library;

import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/shelf_player.dart';
import 'package:wordperch_playground/reader/shelves.dart';
import 'package:wordperch_playground/reader/watch/phone_player.dart';
import 'package:wordperch_playground/ui/glass_layer.dart';

import 'support/films.dart';
import 'support/phone_tour.dart';

final _out = Platform.environment['MINI_FILM_PICTURES'];
final _art = Platform.environment['WATCH_ART'];

void _again(RenderObject object) {
  object
    ..markNeedsPaint()
    ..visitChildren(_again);
}

typedef Set = ({PhoneTour tour, FilmServer server, List<PretendPlayer> plays});

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);
  final folder = _out;
  if (folder == null) return;

  Future<void> save(WidgetTester tester, String name) async {
    final view = tester.binding.renderViews.first;
    final layer = view.debugLayer! as OffsetLayer;
    await tester.runAsync(() async {
      final picture = await layer.toImage(
        Offset.zero & tester.view.physicalSize,
      );
      final data = await picture.toByteData(format: ui.ImageByteFormat.png);
      File('$folder/$name.png')
        ..parent.createSync(recursive: true)
        ..writeAsBytesSync(data!.buffer.asUint8List());
      picture.dispose();
    });
  }

  void shoot(
    String name,
    Future<void> Function(Set set) body, {
    Size screen = const Size(402, 874),
    double textScale = 1,
    String appearance = 'DARK',
    String? film = 'lamp',
  }) => testWidgets(name, (tester) async {
    final server = FilmServer(art: _art)..remembers = true;
    if (film != null) {
      server
        ..lastWatched = DateTime.now().millisecondsSinceEpoch ~/ 1000
        ..places.removeWhere((work, _) => work != film);
    }
    await PhoneTour.run(
      tester,
      (tour) async {
        final plays = <PretendPlayer>[];
        tester
            .widget<DiscoveryView>(
              find.byType(DiscoveryView, skipOffstage: false),
            )
            .session
            .films
            .player = () {
          plays.add(PretendPlayer());
          return plays.last;
        };
        await tester.runAsync(() async {
          GlassBend.ready.value ??= await ui.FragmentProgram.fromAsset(
            'shaders/glass.frag',
          );
        });
        final edges = screen.width < 600
            ? const FakeViewPadding(top: 118, bottom: 68)
            : FakeViewPadding.zero;
        tester.view
          ..devicePixelRatio = 2
          ..physicalSize = screen * 2
          ..padding = edges
          ..viewPadding = edges;
        debugDisableShadows = false;
        _again(tester.binding.renderViews.first);
        await tour.settle();
        await tour.tap('Library');
        await tour.loadPictures();
        await body((tour: tour, server: server, plays: plays));
        await tour.loadPictures();
        await save(tester, name);
        debugDisableShadows = true;
        _again(tester.binding.renderViews.first);
        await tour.settle(1);
      },
      screen: screen,
      textScale: textScale,
      appearance: appearance,
      replies: server.replies,
    );
  }, timeout: const Timeout(Duration(minutes: 5)));

  Future<void> fold(Set set) async {
    final tester = set.tour.tester;
    await tester.drag(
      find
          .byWidgetPredicate(
            (one) =>
                one is Scrollable && one.axisDirection == AxisDirection.down,
          )
          .hitTestable()
          .first,
      const Offset(0, -260),
    );
    await set.tour.settle();
  }

  Finder bar() =>
      find.byWidgetPredicate((one) => one is ShelfPlayer).hitTestable();

  Future<void> hold(Set set) async {
    await set.tour.tester.longPressAt(
      set.tour.tester.getCenter(bar().first).translate(-20, 0),
    );
    await set.tour.settle();
  }

  for (final (tone, appearance) in const [
    ('dark', 'DARK'),
    ('light', 'PAPER'),
  ]) {
    for (final (what, film) in const [
      ('film', 'lamp'),
      ('episode', 'brass-3'),
      ('book', null),
    ]) {
      shoot('$what-$tone', appearance: appearance, film: film, (_) async {});
      shoot('$what-$tone-folded', appearance: appearance, film: film, fold);
      if (what != 'episode') {
        shoot('$what-$tone-held', appearance: appearance, film: film, hold);
      }
    }
  }
  shoot('film-large-text', textScale: 2, (_) async {});
  shoot('film-large-text-held', textScale: 2, hold);
  shoot('film-wide', screen: const Size(1179, 820), (_) async {});
  shoot('film-wide-held', screen: const Size(1179, 820), hold);

  shoot('film-opening', (set) async {
    final tester = set.tour.tester;
    await tester.tap(bar().first);
    await tester.pump();
    await save(tester, 'opening/00');
    await tester.pump();
    await save(tester, 'opening/01');
    for (var i = 2; i <= 12; i++) {
      await tester.pump(const Duration(milliseconds: 40));
      await save(tester, 'opening/${'$i'.padLeft(2, '0')}');
    }
    expect(find.byType(PhonePlayer), findsOneWidget);
    set.plays.last.becomes(FilmState.playing, at: const Duration(minutes: 70));
    await set.tour.settle(2);
    await tester.tap(
      find
          .byWidgetPredicate(
            (one) => one is Semantics && one.properties.label == 'Close',
          )
          .hitTestable(),
    );
    await tester.pump();
    for (var i = 1; i <= 12; i++) {
      await tester.pump(const Duration(milliseconds: 40));
      await save(tester, 'closing/${'$i'.padLeft(2, '0')}');
    }
  });

  for (final (name, screen, scale, appearance, keys) in const [
    ('402', Size(402, 874), 1.0, 'DARK', 0.0),
    ('402-light', Size(402, 874), 1.0, 'PAPER', 0.0),
    ('402-large', Size(402, 874), 1.9, 'DARK', 0.0),
    ('402-keyboard', Size(402, 874), 1.0, 'DARK', 336.0),
    ('402-keyboard-large', Size(402, 874), 1.9, 'DARK', 336.0),
    ('874', Size(874, 402), 1.0, 'DARK', 0.0),
    ('834', Size(834, 1194), 1.0, 'DARK', 0.0),
    ('834-keyboard', Size(834, 1194), 1.0, 'PAPER', 380.0),
    ('1280', Size(1280, 800), 1.0, 'DARK', 0.0),
  ]) {
    shoot(
      'chats/$name',
      screen: screen,
      textScale: scale,
      appearance: appearance,
      (set) async {
        final tester = set.tour.tester;
        await tester.tap(bar().first);
        await set.tour.settle();
        set.plays.last.becomes(
          FilmState.playing,
          at: const Duration(minutes: 70),
        );
        await set.tour.settle(2);
        await set.tour.tap('Minimize');
        await set.tour.tap('Chats');
        await set.tour.settle();
        if (find.byType(Composer).hitTestable().evaluate().isEmpty) {
          await save(tester, 'chats/$name-list');
          await set.tour.tap('New chat');
        }
        await tester.enterText(
          find.descendant(
            of: find.byType(Composer),
            matching: find.byType(TextField),
          ),
          'Who has the second key?',
        );
        await set.tour.settle(4);
        await set.tour.tap('Send');
        await set.tour.settle(40);
        tester.view.viewInsets = FakeViewPadding(bottom: keys * 2);
        await set.tour.settle();
      },
    );
  }
}
