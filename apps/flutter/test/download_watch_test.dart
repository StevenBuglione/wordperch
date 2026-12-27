import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/offline/download_sign.dart';
import 'package:wordperch_playground/reader/download_watch.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

import 'support/audiobook.dart';
import 'support/kept_sound.dart';

class _Sign implements DownloadSign {
  final shown = <DownloadSaid>[];
  bool up = false, refuses = false;
  int raised = 0;
  void Function(String id)? stop;
  void Function()? paused;

  @override
  Future<bool> show(DownloadSaid said) async {
    raised++;
    if (refuses) return false;
    shown.add(said);
    return up = true;
  }

  @override
  Future<void> hide() async => up = false;

  @override
  void listen({
    required void Function(String id) stop,
    required void Function() paused,
  }) {
    this.stop = stop;
    this.paused = paused;
  }

  @override
  void leave() => stop = paused = null;
}

void main() {
  void watched(
    String what,
    Future<void> Function(WidgetTester, AudiobookServer, ListeningPhone, _Sign)
    look, {
    String language = 'en',
  }) => testWidgets(what, (tester) async {
    final server = AudiobookServer(), sign = _Sign();
    final phone = ListeningPhone(server);
    final watch = DownloadWatch.of(
      phone.keeper,
      () => ReaderStrings(language),
      sign: sign,
    )!;
    await look(tester, server, phone, sign);
    watch.dispose();
    phone.downloads.dispose();
    expect(sign.up, isFalse);
    expect(sign.stop, isNull);
    await tester.pump(const Duration(seconds: 5));
  });

  Future<void> settle(WidgetTester tester) async {
    for (var i = 0; i < 40; i++) {
      await tester.pump(const Duration(milliseconds: 1));
    }
  }

  void visit(WidgetTester tester) {
    for (final state in [
      AppLifecycleState.inactive,
      AppLifecycleState.hidden,
      AppLifecycleState.inactive,
      AppLifecycleState.resumed,
    ]) {
      tester.binding.handleAppLifecycleStateChanged(state);
    }
  }

  watched('nothing is shown until a recording is being saved', (
    tester,
    server,
    phone,
    sign,
  ) async {
    await settle(tester);
    expect(sign.raised, 0);
  });

  watched('it shows the title and how far it is, and goes when done', (
    tester,
    server,
    phone,
    sign,
  ) async {
    await phone.keep();
    await settle(tester);
    expect(sign.shown.first.title, 'The Night Ferry');
    expect(sign.shown.first.stop, 'Stop');
    expect(sign.shown.map((said) => said.percent), contains(33));
    expect(sign.shown.map((said) => said.text), contains('Saving… 33%'));
    expect(sign.up, isFalse);
    expect(await phone.keeper.kept.whole('night-ferry'), isNotNull);
  });

  watched('it speaks the language of the app', (
    tester,
    server,
    phone,
    sign,
  ) async {
    await phone.keep();
    await settle(tester);
    expect(sign.shown.first.stop, 'Detener');
  }, language: 'es');

  watched('Stop ends the download and removes what was saved', (
    tester,
    server,
    phone,
    sign,
  ) async {
    server.breaksAfter = 3;
    await phone.keep();
    await settle(tester);
    expect(sign.up, isTrue);
    sign.stop!('night-ferry');
    await settle(tester);
    expect(sign.up, isFalse);
    expect((phone.sounds as MemorySounds).kept, isEmpty);
    expect(await phone.keeper.kept.all(), isEmpty);
  });

  watched('nothing is shown while it waits for Wi-Fi', (
    tester,
    server,
    phone,
    sign,
  ) async {
    phone.network.free = false;
    await phone.keep();
    await settle(tester);
    expect(phone.keeper.progress('night-ferry'), 0);
    expect(sign.raised, 0);
  });

  watched('after the time limit it comes back when the app is opened', (
    tester,
    server,
    phone,
    sign,
  ) async {
    server.breaksAfter = 3;
    await phone.keep();
    await settle(tester);
    sign.paused!();
    await settle(tester);
    final before = sign.raised;
    expect(sign.up, isFalse);
    await tester.pump(const Duration(seconds: 1));
    await settle(tester);
    expect(sign.raised, before);
    expect(phone.keeper.progress('night-ferry'), isNotNull);
    visit(tester);
    await settle(tester);
    expect(sign.up, isTrue);
    server.breaksAfter = -1;
    await tester.pump(const Duration(seconds: 1));
    await settle(tester);
    expect(await phone.keeper.kept.whole('night-ferry'), isNotNull);
    expect(sign.up, isFalse);
  });

  watched('a server that stays away for five minutes ends it', (
    tester,
    server,
    phone,
    sign,
  ) async {
    server.breaksAfter = 3;
    await phone.keep();
    await settle(tester);
    expect(sign.shown.last.text, 'Waiting for your server. 33% is saved.');
    expect(sign.up, isTrue);
    await tester.pump(const Duration(minutes: 5));
    await settle(tester);
    expect(sign.up, isFalse);
    expect(phone.keeper.progress('night-ferry'), isNotNull);
    final before = sign.shown.length;
    server.breaksAfter = -1;
    await tester.pump(const Duration(seconds: 1));
    await settle(tester);
    expect(sign.shown.skip(before).first.text, startsWith('Saving… '));
    expect(sign.up, isFalse);
  });

  watched('a phone that refuses is asked again only when the app is opened', (
    tester,
    server,
    phone,
    sign,
  ) async {
    sign.refuses = true;
    server.breaksAfter = 3;
    await phone.keep();
    await settle(tester);
    expect(sign.raised, lessThan(3));
    final before = sign.raised;
    await tester.pump(const Duration(seconds: 1));
    await settle(tester);
    expect(sign.raised, before);
    sign.refuses = false;
    visit(tester);
    await settle(tester);
    expect(sign.up, isTrue);
  });
}
