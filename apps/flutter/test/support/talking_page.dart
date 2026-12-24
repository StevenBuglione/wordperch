import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/notebook/page_desk.dart';
import 'package:wordperch_playground/data/notebook/page_store.dart';
import 'package:wordperch_playground/data/notebook/page_writer.dart';
import 'package:wordperch_playground/reader/composer/desk.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/live/talk.dart';
import 'package:wordperch_playground/reader/notebook/doors.dart';
import 'package:wordperch_playground/reader/notebook/page/view.dart';
import 'package:wordperch_playground/reader/voice/open_note.dart';

import '../queue_fixture.dart';
import 'fake_pages.dart';

class _Talk extends LiveTalk {
  _Talk(super.desk, this.pages);
  final PageDesk pages;
  @override
  OpenNote get note => _note;
  late final _note = OpenNote(pages.reach);
  @override
  bool get reachable => true;
  @override
  void getReady() {}
}

class TalkingPage {
  TalkingPage._(this._t, this.pages, this.writer, this._live, this._desk);

  final WidgetTester _t;
  final PageDesk pages;
  final PageWriter writer;
  final LiveTalk _live;
  final ChatDesk _desk;

  OpenNote get note => _live.note;

  static Future<TalkingPage> open(
    WidgetTester t,
    FakePages remote,
    MemoryStore kept, {
    String page = 'p',
  }) async {
    final pages = PageDesk(remote, PageStore(kept, 'r'), calm: Duration.zero);
    final session = LibrarySession(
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
        'permissions': {'intelligence': false},
      }),
    );
    final desk = ChatDesk(
      session,
      consent: () async => true,
      connect: () async {},
      phrase: (action) => action.name,
      store: MemoryStore(),
    );
    final live = _Talk(desk, pages);
    final writer = pages.open(page);
    await t.pumpWidget(
      MaterialApp(
        locale: const Locale('en'),
        supportedLocales: [const Locale('en')],
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: NotePageView(
          NotesDoors(
            session: session,
            visit: (_, _, _) {},
            ask: null,
            library: () {},
            live: live,
          ),
          writer,
        ),
      ),
    );
    await t.pump(const Duration(seconds: 1));
    return TalkingPage._(t, pages, writer, live, desk);
  }

  Future<void> close() async {
    await _t.pumpWidget(const SizedBox());
    pages.close(writer);
    _live.dispose();
    _desk.dispose();
    pages.dispose();
    await _t.pump(const Duration(seconds: 10));
  }
}
