import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listen_controller.dart';
import 'package:wordperch_playground/reader/listening_dock.dart';
import 'package:wordperch_playground/reader/music/reading_music.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/shelves.dart';
import 'package:wordperch_playground/studio/library.dart' show jsonReply;
import 'package:wordperch_playground/ui/couch/film_window.dart';

import 'support/couch.dart';
import 'support/recording.dart';

class _Host {
  _Host(this.tester) {
    _bind(_answer);
    addTearDown(() => _bind(null));
  }
  static const channel = MethodChannel('wordperch/film');
  final WidgetTester tester;
  final asked = <String>[];
  final opened = <String>[];
  bool ready = true, shows = true;
  bool through = false;
  int _turn = 0;

  void _bind(Future<Object?>? Function(MethodCall)? answer) => tester
      .binding
      .defaultBinaryMessenger
      .setMockMethodCallHandler(channel, answer);

  Future<Object?> _answer(MethodCall call) async {
    asked.add(call.method);
    switch (call.method) {
      case 'seeThrough':
        through = call.arguments as bool;
      case 'ready':
        return ready;
      case 'open':
        final given = call.arguments as Map;
        opened.add(given['address'] as String);
        _turn = given['turn'] as int;
        if (shows) await tell('shown');
    }
    return null;
  }

  int count(String name) => asked.where((one) => one == name).length;
  bool get playing => count('open') > count('close');

  Future<void> tell(String moment) =>
      tester.binding.defaultBinaryMessenger.handlePlatformMessage(
        channel.name,
        channel.codec.encodeMethodCall(MethodCall(moment, _turn)),
        (_) {},
      );
}

class _Music extends ChangeNotifier implements ReadingMusic {
  bool _playing = false;
  @override
  bool get playing => _playing;
  void turn({required bool on}) {
    _playing = on;
    notifyListeners();
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => null;
}

class _Reading extends ChangeNotifier implements ReadingSession {
  @override
  final speaking = ValueNotifier(false);
  @override
  final _Music music = _Music();
  @override
  dynamic noSuchMethod(Invocation invocation) => null;
}

class _Player extends ChangeNotifier implements ListenController {
  @override
  final _Reading r = _Reading();
  @override
  dynamic noSuchMethod(Invocation invocation) => null;
}

Map<String, Object> _book(int id, String title, {int percent = 0}) => {
  'id': '$id',
  'title': title,
  'author': 'Arden Vale',
  'library': 'Stories',
  'progressPercent': percent,
  'percent': percent,
  'status': percent > 0 ? 'reading' : 'unread',
  'coverPath': '',
};

const _titles = ['The Lamp', 'Over the Marsh', 'A Winter Atlas', 'Nine Doors'];
const _trailers = 'display/me/video/trailers';

Map<String, Object> _replies({
  int percent = 0,
  Object? trailers,
  List<String> films = const ['1', '2'],
}) {
  final book = _book(1, 'Salt Roads', percent: percent);
  return {
    'display/home': {
      'readerName': 'Reader',
      'notes': <Object>[],
      'canRead': true,
      'reading': [if (percent > 0) book],
      'books': [
        book,
        for (final (i, title) in _titles.indexed) _book(i + 2, title),
      ],
      'featured': book,
    },
    _trailers:
        trailers ??
        {
          'books': [
            for (final id in films) {'book': id, 'work': 'film-$id'},
          ],
        },
    for (final id in films)
      'POST display/me/video/works/film-$id/play': {
        'play': 'play-$id',
        'address': 'api/v2/play/main?ticket=t$id',
        'mediaType': 'video/mp4',
        'startMs': 0,
        'reportEverySeconds': 10,
        'marks': <Object>[],
      },
  };
}

void main() {
  late _Host host;

  void sofa(
    String name,
    Future<void> Function(Couch couch) body, {
    Map<String, Object>? replies,
    Map<String, String> settings = const {},
    void Function(_Host host)? before,
  }) => testWidgets(name, (tester) async {
    host = _Host(tester);
    before?.call(host);
    await Couch.app(
      tester,
      body,
      replies: replies ?? _replies(),
      settings: settings,
    );
    expect(host.playing, isFalse);
  });

  double share(Couch couch) => couch.tester
      .widgetList<CustomPaint>(find.byType(CustomPaint))
      .map((one) => one.painter)
      .whereType<FilmOpening>()
      .fold(0, (_, one) => one.share);

  Future<void> rested(Couch couch) async {
    await couch.settle(30);
    expect(host.playing, isTrue);
    expect(share(couch), 1);
  }

  Future<void> still(Couch couch, [Object? why]) async {
    await couch.settle(40);
    expect(host.opened, isEmpty, reason: '$why');
    expect(share(couch), 0, reason: '$why');
  }

  LibrarySession session(Couch couch) => couch.tester
      .widget<DiscoveryView>(find.byType(DiscoveryView, skipOffstage: false))
      .session;

  sofa('the trailer starts after a rest and fades in once', (couch) async {
    expect(host.opened, isEmpty);
    await rested(couch);
    expect(host.opened.single, endsWith('/api/v2/play/main?ticket=t1'));
    expect(host.through, isTrue);
    await host.tell('ended');
    await couch.settle();
    expect(host.playing, isFalse);
    expect(share(couch), 0);
    await couch.settle(40);
    expect(host.opened, hasLength(1));
  });

  sofa('moving the light stops it and gives the decoder back', (couch) async {
    await rested(couch);
    await couch.press(Remote.arrowDown);
    await couch.settle();
    expect(host.playing, isFalse);
    expect(share(couch), 0);
  });

  sofa('the next card starts its own', (couch) async {
    await rested(couch);
    for (var i = 0; i < 6 && host.playing; i++) {
      await couch.press(Remote.arrowRight);
    }
    for (var i = 0; i < 6; i++) {
      if (find.text('The Lamp').evaluate().length > 1) break;
      await couch.press(Remote.arrowRight);
    }
    await couch.settle(40);
    expect(host.opened.last, endsWith('ticket=t2'));
    expect(share(couch), 1);
  });

  sofa(
    'the next card plays the film they share',
    (couch) async {
      await rested(couch);
      for (var i = 0; i < 12; i++) {
        if (find.text('The Lamp').evaluate().length > 1) break;
        await couch.press(Remote.arrowRight);
      }
      await couch.settle(40);
      expect(host.opened, hasLength(2));
      expect(share(couch), 1);
    },
    replies: {
      ..._replies(),
      _trailers: {
        'books': [
          for (final id in ['1', '2']) {'book': id, 'work': 'film-1'},
        ],
      },
    },
  );

  sofa('opening the book stops it', (couch) async {
    await rested(couch);
    await couch.press(Remote.select);
    await couch.settle();
    expect(host.playing, isFalse);
    expect(share(couch), 0);
    await couch.settle(40);
    expect(host.opened, hasLength(1));
  });

  sofa('another tab stops it, and Home begins again', (couch) async {
    await rested(couch);
    await couch.menu('Library');
    expect(host.playing, isFalse);
    await couch.settle(40);
    expect(host.opened, hasLength(1));
    await couch.menu('Home');
    await rested(couch);
    expect(host.opened, hasLength(2));
  });

  sofa('only Home has the see-through window', (couch) async {
    await rested(couch);
    expect(host.through, isTrue);
    final pages = ['Library', 'Chats', 'Notebook', 'Search', 'Settings'];
    for (final page in pages) {
      await couch.menu(page);
      await couch.settle(40);
      expect(host.through, isFalse, reason: page);
      if (page == 'Settings') await couch.back();
      await couch.menu('Home');
      await couch.settle(40);
      expect(host.through, isTrue, reason: 'back from $page');
    }
  });

  sofa('a book over Home gives the see-through window back', (couch) async {
    await rested(couch);
    await couch.press(Remote.select);
    await couch.settle(40);
    expect(host.through, isFalse);
    await couch.tester.binding.handlePopRoute();
    for (var i = 0; i < 4; i++) {
      await couch.tester.pump(const Duration(milliseconds: 100));
      expect(host.through, isFalse, reason: 'not while the page still moves');
    }
    await couch.settle(40);
    expect(host.through, isTrue);
  });

  test('nothing but Home asks for the see-through window', () {
    List<String> naming(String root, Pattern words) => [
      for (final file in Directory(root).listSync(recursive: true))
        if (file is File && RegExp(r'\.(dart|kt|java)$').hasMatch(file.path))
          if (file.readAsStringSync().contains(words)) file.path,
    ]..sort();
    expect(naming('lib', RegExp(r'HomeWindow\(\n')), [
      'lib/reader/front/couch/shell.dart',
    ]);
    expect(naming('lib', '.homeShows('), [
      'lib/reader/front/couch/home_window.dart',
    ]);
    expect(naming('lib', '.seeThrough('), ['lib/data/book_trailers.dart']);
    expect(naming('lib', 'wordperch/film'), ['lib/data/film_screen.dart']);
    const host = 'android/app/src/main';
    const bridge = '$host/kotlin/com/wordperch/app/FilmBridge.kt';
    expect(
      naming(host, RegExp('setZOrderOnTop|TransparencyMode|TRANSPARENT')),
      [bridge],
    );
    expect(naming(host, '.lend('), [
      '$host/kotlin/com/wordperch/app/WatchBridge.kt',
    ]);
  });

  sofa('leaving the app stops it', (couch) async {
    await rested(couch);
    final binding = couch.tester.binding
      ..handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    await couch.tester.pump();
    expect(host.playing, isFalse);
    expect(share(couch), 0);
    binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await couch.tester.pump();
  });

  for (final (name, turn) in <(String, void Function(_Player, _Calling))>[
    ('reading aloud', (player, _) => player.r.speaking.value = true),
    ('music', (player, _) => player.r.music.turn(on: true)),
    ('a call', (_, calling) => calling.value = true),
  ]) {
    for (final first in [true, false]) {
      sofa('$name ${first ? 'keeps it away' : 'stops it'}', (couch) async {
        final dock = ListeningDock();
        final calling = _Calling();
        final player = _Player();
        session(couch).sounding
          ..leave()
          ..follow(dock, calling);
        dock.park((
          book: CatalogBook.fromJson(_book(9, 'Aloud')),
          player: player,
        ));
        if (first) {
          turn(player, calling);
          await still(couch, name);
        } else {
          await rested(couch);
          turn(player, calling);
          await couch.settle();
          expect(host.playing, isFalse);
          expect(share(couch), 0);
          await couch.settle(40);
          expect(host.opened, hasLength(1));
        }
        dock.take();
      });
    }
  }

  sofa('an audiobook stops it, and a paused one lets it run', (couch) async {
    final dock = ListeningDock(), recording = Recording();
    session(couch).sounding
      ..leave()
      ..follow(dock, _Calling());
    dock.park((
      book: CatalogBook.fromJson(_book(9, 'Aloud')),
      player: recording,
    ));
    await rested(couch);
    recording.toggle();
    await couch.settle();
    expect(session(couch).sounding.on, isTrue);
    expect(host.playing, isFalse);
    expect(share(couch), 0);
    recording.pause();
    expect(session(couch).sounding.on, isFalse);
    dock.take();
  });

  sofa('reduced motion shows no trailer', (couch) async {
    await still(couch);
  }, settings: {'a11y.motion': 'on'});

  sofa('a book being read shows none by itself', (couch) async {
    await still(couch);
  }, replies: _replies(percent: 41));

  sofa('the switch turns it off and asks for no window', (couch) async {
    await still(couch);
    expect(host.through, isFalse);
    expect(host.asked, isNot(contains('seeThrough')));
  }, settings: {'appearance.v1': '{"trailers":false}'});

  sofa('a metered connection or a solid app window shows none', (couch) async {
    await still(couch);
    expect(host.asked, contains('ready'));
  }, before: (host) => host.ready = false);

  sofa('a server without films asks for no window', (couch) async {
    await still(couch);
    expect(host.through, isFalse);
    expect(host.asked, isNot(contains('seeThrough')));
  }, replies: _replies(films: const []));

  sofa('Home stands while the films are slow', (couch) async {
    expect(find.text('Salt Roads'), findsWidgets);
    await still(couch);
    expect(host.asked, isNot(contains('seeThrough')));
  }, replies: _replies(trailers: () => Completer<http.Response>().future));

  sofa('Home stands when the films fail', (couch) async {
    expect(find.text('Salt Roads'), findsWidgets);
    await still(couch);
  }, replies: _replies(trailers: () => jsonReply({'message': 'Gone'}, 503)));

  sofa('a film that never shows is closed and left alone', (couch) async {
    await couch.settle(30);
    expect(host.playing, isTrue);
    expect(share(couch), 0);
    await couch.settle(110);
    expect(host.playing, isFalse);
    await couch.settle(40);
    expect(host.opened, hasLength(1));
  }, before: (host) => host.shows = false);
}

class _Calling extends ValueNotifier<bool> {
  _Calling() : super(false);
}
