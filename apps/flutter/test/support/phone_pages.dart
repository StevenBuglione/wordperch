import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/adding/queue.dart';
import 'package:wordperch_playground/data/adding/shown.dart';
import 'package:wordperch_playground/data/api/models.g.dart' show AgentRequest;
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/remote.dart';
import 'package:wordperch_playground/domain/home_shape.dart';
import 'package:wordperch_playground/domain/notebook_visuals/note_sheet.dart';
import 'package:wordperch_playground/reader/account_enrollment.dart';
import 'package:wordperch_playground/reader/account_preferences.dart';
import 'package:wordperch_playground/reader/activity_page.dart';
import 'package:wordperch_playground/reader/adding/batch.dart';
import 'package:wordperch_playground/reader/admin/agent_access.dart';
import 'package:wordperch_playground/reader/admin/household_devices.dart';
import 'package:wordperch_playground/reader/admin/permissions.dart';
import 'package:wordperch_playground/reader/admin/provider_review.dart';
import 'package:wordperch_playground/reader/admin/trusted_devices.dart';
import 'package:wordperch_playground/reader/chat/phone_passage.dart';
import 'package:wordperch_playground/reader/chat/phone_sheet.dart';
import 'package:wordperch_playground/reader/chat/pick_book.dart';
import 'package:wordperch_playground/reader/chats/rooms.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/collections/arrange.dart';
import 'package:wordperch_playground/reader/collections/membership.dart';
import 'package:wordperch_playground/reader/collections/rule_pages.dart';
import 'package:wordperch_playground/reader/collections/shelf_editor.dart';
import 'package:wordperch_playground/reader/collections/shelf_words.dart';
import 'package:wordperch_playground/reader/composer/hub.dart';
import 'package:wordperch_playground/reader/connections/library.dart';
import 'package:wordperch_playground/reader/cover_grid.dart';
import 'package:wordperch_playground/reader/debrief.dart';
import 'package:wordperch_playground/reader/devices/tv_question.dart';
import 'package:wordperch_playground/reader/forget_book.dart';
import 'package:wordperch_playground/reader/home_outline.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/inbox.dart';
import 'package:wordperch_playground/reader/lock/app_lock_page.dart';
import 'package:wordperch_playground/reader/lock/lock_screen.dart';
import 'package:wordperch_playground/reader/lock/password_pages.dart';
import 'package:wordperch_playground/reader/music/picker.dart';
import 'package:wordperch_playground/reader/note_comparison.dart';
import 'package:wordperch_playground/reader/notebook.dart';
import 'package:wordperch_playground/reader/notes/passage_picker.dart';
import 'package:wordperch_playground/reader/passkey_settings.dart';
import 'package:wordperch_playground/reader/past_chapter.dart';
import 'package:wordperch_playground/reader/test_me/page.dart';
import 'package:wordperch_playground/studio/music/replies.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

import 'adding_door.dart';
import 'address_pages.dart';
import 'author_sources.dart';
import 'backup_pages.dart';
import 'chapter_desk.dart';
import 'film_pages.dart';
import 'front_library.dart';
import 'helper_pages.dart';
import 'kavita_move.dart';
import 'lock.dart';
import 'music.dart';
import 'page_measure.dart';
import 'phone_tour.dart';
import 'plugin_pages.dart';
import 'server_libraries.dart';
import 'test_rounds.dart';
import 'tidy_up.dart';
import 'update_pages.dart';

class PhonePage {
  const PhonePage(
    this.name,
    this.open, {
    this.state = 'owner',
    this.signedOut = false,
    this.welcomed = true,
    this.path = const [],
    this.layout,
    this.replies = const {},
    this.flows = true,
    this.music = false,
    this.level = false,
    this.admin = false,
  });
  final String name, state;
  final bool signedOut, welcomed, flows, music, level, admin;
  SampleMusic? get sampleMusic => music ? RecordedMusic(owner: true) : null;
  final List<String> path;
  final String? layout;
  final Map<String, Object> replies;
  final Future<void> Function(PhoneTour tour) open;
}

Future<void> reachFocusChapterEnd(PhoneTour tour) async {
  await tour.visit(['reader', 'test']);
  await tour.steps(['Reading mode', 'Focus']);
  final r = tour.focused;
  r.seek(r.text.trimRight().lastIndexOf(' ') + 1);
  r.start();
  for (var i = 0; i < 40 && !r.turns.active; i++) {
    await tour.tester.pump(const Duration(milliseconds: 100));
  }
  await tour.tester.pump();
}

Future<void> finishFocusChapter(PhoneTour tour) async {
  await reachFocusChapterEnd(tour);
  await tour.tester.pump(const Duration(milliseconds: 2100));
  await tour.tester.pump(const Duration(milliseconds: 50));
}

PhonePage _link(
  String name,
  List<String> path, {
  String state = 'owner',
  List<String> then = const [],
  Map<String, Object> replies = const {},
}) => PhonePage(
  name,
  (tour) async {
    await tour.visit(path);
    await tour.steps(then);
  },
  state: state,
  replies: replies,
);

PhonePage _server(
  String name,
  String path, [
  List<String> then = const [],
  Map<String, Object> replies = const {},
]) => PhonePage(
  name,
  (tour) async {
    await tour.visit(['admin', path]);
    await tour.steps(then);
  },
  replies: replies,
  admin: true,
);

PhonePage _settings(
  String name,
  List<String> steps, [
  Map<String, Object> replies = const {},
]) => PhonePage(name, (tour) async {
  await tour.visit(['settings']);
  await tour.steps(steps);
}, replies: replies);

Future<void> _enterCode(PhoneTour t) async {
  await t.visit(['settings']);
  await t.tap('I run this server');
  await t.tester.enterText(find.byType(TextField).first, 'c' * 43);
  await t.tap('Sign in as owner');
}

PhonePage _music(
  String name,
  Future<void> Function(PhoneTour tour) open, {
  bool admin = false,
}) => PhonePage(name, open, music: true, admin: admin);

Future<void> _chooseMusic(PhoneTour tour) async {
  final choices = tour.session.music.choices('test');
  tour.start(openMusic(tour.context, tour.session, choices));
  await tour.settle(20);
}

PhonePage _tabs(
  String name,
  List<String> steps, {
  String state = 'owner',
  Map<String, Object> replies = const {},
}) => PhonePage(
  name,
  (tour) => tour.steps(steps),
  state: state,
  replies: replies,
);

const _older = 'All highlights and notes';

PhonePage _adding(
  String name,
  List<String> files,
  List<Type> cards, [
  List<String> then = const [],
]) => PhonePage(name, (tour) async {
  final paper = PaperFiles();
  tour.session.takeBooks(
    AddingQueue(
      AddingStandIn(),
      paper,
      ShownArrivals(null, 'ada'),
      arrived: tour.session.refresh,
    ),
  );
  await tour.settle();
  await tour.tap('Library');
  paper.next = [for (final file in files) PaperFile(file)];
  await tour.tap('Add books');
  await tour.tester.pump(const Duration(seconds: 2));
  await tour.settle();
  for (final card in cards) {
    await tour.tester.tap(find.byType(card));
    await tour.settle();
  }
  await tour.steps(then);
});

PhonePage _page(String name, {String? line, List<String> then = const []}) =>
    PhonePage(name, (tour) async {
      await tour.visit(['notebook']);
      await tour.tap('Why Mara trusts the map');
      if (line != null) {
        final found = find.textContaining(line, findRichText: true);
        final position = PageMeasure(tour.tester).position;
        while (found.hitTestable().evaluate().isEmpty &&
            position != null &&
            position.pixels < position.maxScrollExtent) {
          position.jumpTo(
            (position.pixels + 300).clamp(0, position.maxScrollExtent),
          );
          await tour.settle(3);
        }
        final words = found.first;
        await tour.tester.tapAt(
          tour.tester.getTopLeft(words) + const Offset(20, 10),
        );
        await tour.settle();
      }
      await tour.steps(then);
    }, level: true);

PhonePage _notes(String name, String tool) => PhonePage(name, (tour) async {
  await tour.visit(['notebook']);
  await tour.tap(_older);
  tour.start(
    tour.tester.state<NotebookPageState>(find.byType(NotebookPage)).tool(tool),
  );
  await tour.settle();
});

const _shelf = <String, Object>{
  'me/shelves/sample': {
    'id': 'sample',
    'name': 'Winter reading',
    'kind': 'collection',
    'mine': true,
    'books': 12,
    'description': 'For long evenings.',
  },
  'me/lists/sample': {
    'id': 'sample',
    'title': 'Book club',
    'books': <Object>[],
  },
};

const _grant = {
  'id': 'one',
  'label': 'Kitchen tablet',
  'login': 'reader-1',
  'hint': '8f2c',
  'scopes': ['library:read', 'notes:read'],
  'createdAt': 1766000000,
};

final _connections = <String, Object>{
  'me/reading-apps': {
    'passwords': [_grant],
  },
  'me/keys': {
    'keys': [_grant],
    'libraries': <Object>[],
  },
  'me/agents': {
    'tokens': [_grant],
  },
  'me/automations': {
    'targets': [
      {'target': 'webhook', 'label': 'Webhook', 'available': true},
      {'target': 'readwise', 'label': 'Readwise', 'available': true},
    ],
    'automations': [
      {
        'id': 'one',
        'label': 'Highlights to my notes',
        'target': 'webhook',
        'events': ['highlight.created'],
        'paused': false,
      },
    ],
  },
  'me/fonts': {
    'fonts': [
      for (final (id, family) in [('a', 'Literata'), ('b', 'Atkinson')])
        {
          'id': id,
          'family': family,
          'style': 'Regular',
          'weight': 400,
          'format': 'ttf',
          'fileName': '$family.ttf',
          'size': 180000,
          'sha256': 'sample',
          'createdAt': 1766000000,
        },
    ],
    'maxFileBytes': 10485760,
    'maxFonts': 20,
    'maxTotalBytes': 52428800,
  },
};

final _pluginViews = <String, Object>{
  'plugin-views': {
    'views': [
      {
        'plugin': 'palette',
        'view': 'colors',
        'pluginName': 'Cover colors',
        'node': {
          'type': 'section',
          'title': 'Cover colors',
          'children': [
            {'type': 'text', 'text': 'Colors taken from the cover.'},
            for (final name in _colors)
              {'type': 'row', 'label': name, 'value': 'On'},
          ],
        },
      },
    ],
  },
};
const _colors = [
  'Amber',
  'Birch',
  'Cobalt',
  'Dune',
  'Ember',
  'Fern',
  'Garnet',
  'Heather',
  'Indigo',
  'Jade',
];

const _remote = <String, Object>{
  'devices/sample-tv/now': {
    'deviceId': 'sample-tv',
    'device': 'Living room',
    'live': true,
    'mode': 'listen',
    'playing': true,
    'bookId': 'test',
    'title': 'The River Gate',
    'chapter': 'The crossing',
    'href': 'a',
    'passage': 'Mara traced the tide lines on the map.',
    'passageStart': 0,
    'passageEnd': 38,
  },
};

const _loan = <String, Object>{
  'books/test/loans': {
    'enabled': true,
    'lent': <Object>[],
    'candidates': [
      {'id': 'kim', 'name': 'Kim'},
      {'id': 'sam', 'name': 'Sam'},
    ],
  },
};

final phonePages = <PhonePage>[
  _tabs('Home', []),
  PhonePage(
    'Home while it loads',
    (t) => t.show(const Scaffold(body: HomeOutline(HomeShape()))),
  ),
  _tabs('Library', ['Library']),
  _tabs(
    'A full Library',
    ['Library'],
    replies: {'*': FrontServer(FrontServer.shelf(1200)).call},
  ),
  _tabs(
    'A small Library',
    ['Library'],
    replies: {'*': FrontServer(FrontServer.shelf(4)).call},
  ),
  _tabs(
    'An empty Library',
    ['Library'],
    replies: {'*': FrontServer(const []).call},
  ),
  PhonePage('Books', (t) => t.allBooks()),
  _tabs('Search', ['Search']),
  _adding('Books being added', ['a.epub', 'b.epub'], [BatchCard]),
  _adding('Details of an added book', ['a.epub'], [], ['More', 'Book details']),
  _link('Search results', ['search', 'river']),
  _link('Authors', ['authors']),
  _link('Series', ['series']),
  _link('An author', ['shelf', 'author', '003', 'Mae Linden']),
  _link('A series', ['shelf', 'series', '12', 'The Harbour novels']),
  _link('Up next', ['shelf', 'upnext']),
  _link('A shelf', ['shelf', 'shelf', 'sample', 'Shelf'], replies: _shelf),
  _link('A reading list', [
    'shelf',
    'list',
    'sample',
    'Reading list',
  ], replies: _shelf),
  PhonePage('A new shelf', (t) => t.show(ShelfEditor(t.session, false))),
  PhonePage('A new smart shelf', (t) => t.show(ShelfEditor(t.session, true))),
  PhonePage(
    'The ratings of a smart shelf',
    (t) => t.prefer(
      RuleChoices('Your rating', shelfChoices(t.context.words, 'ratings'), {
        'loved',
      }, () {}),
    ),
  ),
  PhonePage(
    'The authors of a smart shelf',
    (t) => t.prefer(
      RuleNames(
        'Authors',
        'Find an author',
        () async => {for (var i = 0; i < 60; i++) '$i': 'Author number $i'},
        {'3'},
        () {},
      ),
    ),
  ),
  PhonePage(
    'The genres of a smart shelf',
    (t) => t.prefer(RuleGenres({'Mystery', 'Historical fiction'}, () {})),
  ),
  _link('Book details', ['book', 'test']),
  _link('About a book', ['book', 'test'], then: ['Details']),
  _link('Notes in a book', ['book', 'test'], then: ['Notes']),
  _link(
    'Lend a book',
    ['book', 'test'],
    then: ['Book actions', 'Lend'],
    replies: _loan,
  ),
  _link(
    'Add to a collection',
    ['book', 'test'],
    then: ['Book actions', 'Add', 'Add to collection'],
  ),
  _link('Book actions', ['book', 'test'], then: ['Book actions']),
  _tabs('A book’s recap', ['Chats', '?All chats', 'A World of Tides', 'Recap']),
  _tabs('Who’s who', ['Chats', '?All chats', 'A World of Tides', 'Who’s who']),
  _tabs('A quiz', ['Chats', '?All chats', 'A World of Tides', 'Quiz']),
  _tabs('Settings from your picture', ['Account']),
  _tabs('A chat’s models', ['Chats', 'Opus 5.6']),
  _link(
    'A note’s explanation',
    ['notebook'],
    then: [_older, 'The missing bridge', 'Explain'],
  ),
  _link(
    'A note’s practice',
    ['notebook'],
    then: [_older, 'The missing bridge', 'Practice'],
  ),
  PhonePage('Reading goals', (t) async {
    await t.show(ActivityPage(t.session, (_) {}));
    await t.tap('Reading goals');
  }),
  PhonePage(
    'Shelves for a book',
    (t) => t.show(Membership(t.session, 'test', lists: false)),
  ),
  PhonePage(
    'Lists for a book',
    (t) => t.show(Membership(t.session, 'test', lists: true)),
  ),
  PhonePage('Arrange', (t) => t.show(Arrange(t.session))),
  PhonePage('Every cover', (t) async {
    t.start(
      showBookGrid(
        t.context,
        (w) => w.libraryRecentlyAdded,
        CoverGrid(t.session, [
          for (final book in t.library.books) CatalogBook.fromJson(book),
        ], (_) {}),
      ),
    );
    await t.settle();
  }),
  PhonePage('Passkeys', (t) => t.panel(PasskeySettings(t.api))),
  _link(
    'Models and privacy',
    ['notebook'],
    then: [
      _older,
      'The missing bridge',
      'Explain',
      'Sources only',
      'Models and privacy',
    ],
  ),
  _link('Finished book', ['finished', 'test']),
  PhonePage(
    'Chapter recap',
    (t) => t.show(
      Debrief(t.session, t.book, const PastChapter(1, number: 1), (_, _) {}),
    ),
  ),
  PhonePage(
    'Test me',
    (t) => t.show(
      TestPage(t.session, t.book, SampleRounds(), sampleRound(), reads: true),
    ),
  ),
  _link('Notebook', ['notebook']),
  _link('All highlights and notes', ['notebook'], then: [_older]),
  _link(
    'A journal',
    ['notebook'],
    then: ['The River Gate, journal|The River Gate'],
  ),
  PhonePage('A finished book on one page', (t) async {
    await t.visit(['notebook']);
    if (displayOf(t.context).roomy) await t.tap('A World of Tides');
    await t.tap('This book on one page');
  }),
  _link(
    'How your notes are kept',
    ['notebook'],
    then: ['How your notes are kept'],
  ),
  PhonePage('Searching the notebook', (t) async {
    await t.visit(['notebook']);
    if (t.labels.contains('Search your notebook')) {
      return t.tap('Search your notebook');
    }
    await t.tester.showKeyboard(find.byType(TextField).first);
    await t.settle();
  }),
  _link('A new page', ['notebook'], then: ['New page']),
  _page('A page'),
  PhonePage('A page shown as questions', (tour) async {
    await tour.session.pages.remote.chooseLayout(SheetLayout.questions);
    await tour.visit(['notebook']);
    await tour.tap('Why Mara trusts the map');
  }),
  _page('A page, edited', line: 'The map is the only'),
  _page(
    'Moving a line',
    line: 'The map is the only',
    then: ['Move or change this line'],
  ),
  _page(
    'Linking to a page',
    line: 'The map is the only',
    then: ['Move or change this line', 'Link to a page'],
  ),
  _page(
    'A line from the book',
    line: 'The map is the only',
    then: ['Add a line from the book'],
  ),
  _page('Answering a question', then: ['Write an answer']),
  _link('A note', ['notebook'], then: [_older, 'The missing bridge']),
  _link(
    'A note, edited',
    ['notebook'],
    then: [_older, 'The missing bridge', 'Edit note'],
  ),
  _link('A new note', ['notebook'], then: [_older, 'New note']),
  _notes('Drafts', 'drafts'),
  _notes('Practice notes', 'practice'),
  _notes('Review cards', 'review'),
  _notes('Suggestions from Notebook', 'suggestions'),
  _notes('Export notes', 'export'),
  _link(
    'Searching notes',
    ['notebook'],
    then: [_older, 'Search notes, books or #tags'],
  ),
  PhonePage('Suggested changes to notes', (t) async {
    await t.visit(['notebook']);
    await t.tap(_older);
    final notebook = t.tester.state<NotebookPageState>(
      find.byType(NotebookPage),
    );
    notebook.chosen = {'n'};
    t.start(notebook.suggest());
    await t.settle();
  }),
  PhonePage(
    'Two versions of a note',
    (t) => t.show(
      NoteComparison(t.session.notes, const {
        'id': 'n',
        'bookId': 'test',
        'body': 'A map can be precise and still be out of date.',
      }),
    ),
  ),
  _link('Highlights', ['highlights']),
  _link('Note suggestions', ['note-suggestions']),
  _link('Review passages', ['place-notes', 'test']),
  _link('Finish a draft', ['finish-note', 'desk']),
  _link('Note history', ['note-history', 'n']),
  PhonePage(
    'Choose a passage',
    (t) => t.show(PassagePicker(t.api, book: 'test', quote: 'the river')),
  ),
  PhonePage('Choose a paragraph', (t) async {
    await t.show(PassagePicker(t.api, book: 'test', quote: 'the river'));
    await t.tap('The map room');
  }),
  _tabs('Chats', ['Chats']),
  _tabs('A new chat', ['Chats', '?All chats', 'New chat']),
  _link('All chats', ['chats']),
  PhonePage('A new chat on a page', (t) => t.show(ChatRoute(t.session))),
  PhonePage('Choose a book', (t) async {
    final session = t.session;
    t.start(
      showChatSheet<ChatChoice>(
        t.context,
        (w) => w.notesChooseBook,
        (scroll) => ChatBookPicker(session, scroll: scroll),
      ),
    );
    await t.settle();
  }),
  _tabs('A chat', [
    'Chats',
    '?All chats',
    'The Last Light',
    'Is the keeper telling the truth',
  ]),
  _tabs('A book in Chats', ['Chats', '?All chats', 'A World of Tides']),
  _tabs('A book with no picture in Chats', [
    'Chats',
    '?All chats',
    'A World of Tides',
  ], state: 'missing'),
  PhonePage('What it knows', (t) async {
    await t.visit(['chats']);
    t.tester
        .state<ChatStageState>(find.byType(ChatStage))
        .enter(const BookRoom('test', 'The River Gate'));
    await t.settle();
    await t.tapStarting('The old map shows a bridge');
  }),
  PhonePage('The page', (t) => t.visit(['reader', 'test'])),
  _link('Page contents', ['reader', 'test'], then: ['More', 'Contents']),
  _link(
    'Themes & Settings',
    ['reader', 'test'],
    then: ['More', 'Themes & Settings'],
  ),
  _link('X-Ray', ['reader', 'test'], then: ['More', 'X-Ray']),
  _link(
    'Customize',
    ['reader', 'test'],
    then: ['More', 'Themes & Settings', 'Customize'],
  ),
  _link('Listening', ['reader', 'test'], then: ['Reading mode', 'Listen']),
  _link(
    'Listening guide',
    ['reader', 'test'],
    then: ['Reading mode', 'Listen', 'More', 'X-Ray'],
  ),
  _link('Focus', ['reader', 'test'], then: ['Reading mode', 'Focus']),
  PhonePage('End of a chapter in Focus', (t) async {
    await finishFocusChapter(t);
    await t.tester.tapAt(const Offset(200, 300));
    await t.settle();
  }),
  PhonePage('A passage', (t) async {
    showPhonePassage(
      t.context,
      label: 'Chapter 1',
      quote: 'Mara traced the tide lines on the map.',
      canAnnotate: true,
    ).ignore();
    await t.settle();
  }),
  PhonePage('Terms to review', (t) async {
    reviewProvider(t.context, (_) => 'Sample provider', [
      'It receives the passage you choose.',
      'It keeps nothing.',
    ], (_) => 'Agree').ignore();
    await t.settle();
  }),
  _link('Inbox', ['inbox']),
  PhonePage('Your reading', (t) => t.show(ActivityPage(t.session, (_) {}))),
  _link('Remote', ['remote', 'sample-tv'], replies: _remote),
  _link('Export', ['export']),
  _settings('Settings', []),
  _settings('Inbox in Settings', ['Inbox']),
  _settings('Reading activity in Settings', ['Reading activity']),
  PhonePage('I run this server', (t) async {
    await t.visit(['settings']);
    await t.tap('I run this server');
  }, state: 'newOwner'),
  const PhonePage(
    'New account after the server code',
    _enterCode,
    state: 'newOwner',
  ),
  const PhonePage(
    'New admin after the server code',
    _enterCode,
    state: 'newOwner',
    replies: {
      'auth/methods': {'kavita': true},
    },
  ),
  PhonePage('Finish your WordPerch account', (t) async {
    await t.visit(['settings']);
    await t.tap('Finish your WordPerch account');
  }, state: 'appointed'),
  PhonePage('Save the recovery code', (t) async {
    await t.visit(['settings']);
    await t.tap('Finish your WordPerch account');
    await t.tester.enterText(find.byType(TextField).last, 'river lamp barge 9');
    await t.tester.pump();
    await t.tap('Create account');
  }, state: 'appointed'),
  _settings('Account', ['Account']),
  PhonePage('A new password with Face ID', (t) async {
    await t.visit(['settings']);
    await t.steps(['Account', 'Password']);
  }, state: 'facePhone'),
  PhonePage('Save the new password', (t) async {
    await t.visit(['settings']);
    await t.steps(['Account', 'Password']);
    await t.tester.enterText(find.byType(TextField).last, 'river lamp barge 9');
    await t.tester.pump();
    await t.tap('Continue with your face');
  }, state: 'facePhone'),
  PhonePage('A new password with the current one', (t) async {
    await t.visit(['settings']);
    await t.steps(['Account', 'Password']);
  }, state: 'trustedPhone'),
  PhonePage('A forgotten password', (t) async {
    await t.visit(['settings']);
    await t.steps(['Account', 'Password', 'Forgot your password?']);
  }, state: 'account'),
  _settings('Your data', ['Account', 'Your data']),
  _settings('Account, Advanced', ['Account', 'Advanced']),
  _settings('Automations', [
    'Account',
    'Advanced',
    'Automations',
  ], _connections),
  _settings('Your scripts', [
    'Account',
    'Advanced',
    'Your scripts',
  ], _connections),
  _settings('Theme and text', ['Theme & text']),
  _settings('Your fonts', ['Theme & text', 'Your fonts'], _connections),
  _settings('AI and voice', ['AI & voice']),
  _settings('AI accounts', ['AI & voice', 'AI accounts']),
  _settings('What AI has read', ['AI & voice', 'What AI has read']),
  _settings('AI apps', ['AI & voice', 'Other AI apps'], _connections),
  _settings('Devices', ['Devices']),
  _settings('Notifications', ['Notifications']),
  _settings('Library and downloads', ['Library & downloads']),
  _settings('Your libraries', ['Library & downloads', 'Your libraries']),
  _settings('Reading apps', [
    'Library & downloads',
    'Other reading apps',
  ], _connections),
  _settings('A font', ['Theme & text', 'Your fonts', 'Literata'], _connections),
  _settings('Plugin access', ['Library & downloads', 'Plugin access']),
  _settings('Plugin settings', [
    'Library & downloads',
    'Cover colors',
  ], _pluginViews),
  _settings('A device', ['Devices', 'Kitchen iPad']),
  _settings('Connect a TV', ['Devices', 'Connect TV']),
  _settings('Connect a phone', ['Devices', 'Connect a phone']),
  _settings('Voice choices', ['AI & voice', 'Voice']),
  _settings('Choose a model', ['AI & voice', 'Model']),
  _settings('An AI account', ['AI & voice', 'AI accounts', 'Claude']),
  _settings('Connect an AI account', [
    'AI & voice',
    'AI accounts',
    'Antigravity',
    'Connect',
  ]),
  _settings('Connect with a key', [
    'AI & voice',
    'AI accounts',
    'OpenRouter',
    'Connect',
  ]),
  _settings('AI activity', ['AI activity']),
  _settings('AI requests and costs', ['AI activity', 'Requests and costs']),
  _settings('Export from settings', [
    'Account',
    'Your data',
    'Export your data',
  ]),
  _settings('Forget a book from settings', [
    'Account',
    'Your data',
    'Forget a book',
  ]),
  _settings('Help', ['Help']),
  _settings('Contact the admin', ['Help', 'Contact your server’s admin']),
  _settings('Licences', ['Help', 'Licenses']),
  _settings('A licence', ['Help', 'Licenses', 'JetBrains Mono']),
  PhonePage('Forget a book', (t) => t.prefer(ForgetBook(t.session))),
  PhonePage('Reading log', (t) => t.prefer(ReadingLog(t.session.account))),
  PhonePage('Library accounts', (t) => t.prefer(LibraryConnections(t.session))),
  PhonePage(
    'Accept an invitation',
    (t) =>
        t.show(AccountEnrollment(t.session.access, EnrollmentKind.invitation)),
  ),
  PhonePage(
    'Use a code from the admin',
    (t) => t.show(AccountEnrollment(t.session.access, EnrollmentKind.code)),
  ),
  PhonePage(
    'Reset a password',
    (t) => t.show(AccountEnrollment(t.session.access, EnrollmentKind.recover)),
  ),
  PhonePage('Finish an account on opening', (_) async {}, state: 'unfinished'),
  _settings('Connect Kavita', [
    'Library & downloads',
    'Connect Kavita|Connect',
  ]),
  PhonePage(
    'Message about a book',
    (t) => t.prefer(FeedbackPage(t.session.account, book: 'test')),
  ),
  PhonePage(
    'App lock',
    (t) async => t.prefer(AppLockPage(await LockFixture().locked())),
  ),
  PhonePage(
    'Choose a lock password',
    (t) => t.prefer(ChoosePasswordPage((_) async {})),
  ),
  PhonePage(
    'Confirm the lock password',
    (t) async => t.prefer(ConfirmPasswordPage(await LockFixture().locked())),
  ),
  PhonePage(
    'Locked',
    (t) async => t.show(LockScreen(await LockFixture().locked(), () async {})),
  ),
  _server('Your server', ''),
  _server('People', 'readers'),
  _server('Libraries', 'libraries'),
  _server('Plugins', 'plugins'),
  _server('Plugin updates', 'plugins', ['Plugin updates|See updates']),
  _server('A plugin', 'plugins', ['Claude']),
  _server('An installed plugin', 'plugins', ['ChatGPT']),
  _server('Your own voice service', 'plugins', [
    'Your own voice service',
    'Install',
    'Connect a live voice service',
  ]),
  _server('Backups', '', ['Backups']),
  _server('Problems', 'problems'),
  _server('A problem', 'problems', ['The app closed unexpectedly']),
  _server('Server, Advanced', 'advanced'),
  _server('Company sign-in', 'sign-in'),
  _server('API keys', 'keys'),
  _server('AI programs and services', 'ai'),
  _server('Plugins from AI programs', 'ai', ['Add or remove an AI']),
  _server('Custom plugins', 'custom-plugins'),
  _server('Server activity', 'jobs'),
  _server('Server details', 'settings'),
  _server('Add a library', 'libraries', ['Your own files']),
  _server('One library', 'libraries', ['Family stories']),
  _server('Books of a library', 'libraries', [
    longLibrary,
    'Correct a book’s details',
  ], libraryPageReplies),
  _server('Books of an empty library', 'libraries', [
    'Attic',
    'Correct a book’s details',
  ], libraryPageReplies),
  _server('Files waiting', 'libraries', [
    'Files waiting to be added',
  ], libraryPageReplies),
  _server('A library for a waiting file', 'libraries', [
    'Files waiting to be added',
    'quay-0.epub',
  ], libraryPageReplies),
  _server('No files waiting', 'libraries', [
    'Files waiting to be added',
  ], nothingWaiting),
  PhonePage(
    'Moving to another Kavita',
    (tour) async {
      await tour.visit(['admin', 'libraries']);
      await tour.tap('Move to another Kavita');
      await reviewNewKavita(tour, 'Check the new Kavita');
    },
    replies: kavitaMoveReplies,
    admin: true,
  ),
  for (final one in [...authorScenarios, ...tidyScenarios])
    _server(one.name, 'libraries', one.inside, one.replies),
  _server('Invite someone', 'readers', ['Invite someone']),
  _server('One person', 'readers', ['Sam']),
  PhonePage('Things set aside', (tour) async {
    await tour.visit(['admin', '']);
    await tour.steps(['Not now', '1 thing set aside']);
    PageMeasure(tour.tester).position!.jumpTo(0);
    await tour.settle(3);
  }, admin: true),
  _server('Server name', '', ['Server name']),
  _server('A backup', 'backups', ['Nightly · 1.2 GB']),
  ...backupPages,
  ...addressPages,
  ...updatePages,
  ...helperPages,
  _server('Helpers on the server', 'helpers'),
  ...pluginPages,
  ...chapterPages,
  ...filmPages,
  _server('Messages', 'feedback'),
  _music(
    'Music on the server',
    (t) => t.visit(['admin', 'music']),
    admin: true,
  ),
  _music('Add a music folder', (t) async {
    await t.visit(['admin', 'music']);
    await t.tap('Add a folder');
  }, admin: true),
  _music('Music for a book', _chooseMusic),
  _music('An album', (t) async {
    await _chooseMusic(t);
    await t.tap('North Room');
  }),
  _music('Music for some chapters', (t) async {
    await _chooseMusic(t);
    await t.tap('Different music for some chapters');
  }),
  PhonePage(
    'A person’s devices',
    (t) => t.prefer(HouseholdDevicesPage(t.api, 'user', 'A reader')),
    admin: true,
  ),
  PhonePage(
    'Letting an agent in',
    (t) => t.prefer(
      AgentApprovalPage(
        t.api,
        const AgentRequest(
          id: 'agent-1',
          name_: 'Agent on study',
          expiresAt: 0,
        ),
        'BCDF2345',
      ),
    ),
    admin: true,
  ),
  PhonePage(
    'Is it you at the TV',
    (t) => t.show(
      TvTurnPage(
        t.session,
        RemoteNow(const {
          'deviceId': 'tv',
          'device': 'Living Room TV',
          'live': false,
          'asks': true,
          'can': <String>[],
          'updatedAt': 1,
        }),
        done: () {},
      ),
    ),
  ),
  PhonePage(
    'Trusted devices',
    (t) => t.prefer(TrustedDevicesPage(t.api)),
    admin: true,
  ),
  PhonePage(
    'A person’s permissions',
    (t) => t.panel(ReaderPermissions(t.api, 'user', 'A reader')),
    admin: true,
  ),
  PhonePage('Sign in', (_) async {}, signedOut: true),
  PhonePage('Help signing in', (t) => t.tap('Can’t sign in?'), signedOut: true),
  PhonePage('Setup', (_) async {}, signedOut: true, path: const ['setup']),
  PhonePage('Welcome', (_) async {}, welcomed: false),
  PhonePage('No library yet', (_) async {}, state: 'independent'),
  PhonePage('Empty library', (_) async {}, state: 'empty'),
  PhonePage(
    'Notebook without a library',
    (t) => t.tap('Open Notebook'),
    state: 'independent',
  ),
  PhonePage('Library key expired', (_) async {}, state: 'reconnect'),
];

const _wide = 'Only tablets, computers and TVs show it';
const _tv = 'Only a TV shows it. The couch tests open it';
const _device = 'Needs storage or accounts that only a real device has';

const unopened = <String, String>{
  'CouchActivity': _tv,
  'CouchNews': _tv,
  'CouchCards': _tv,
  'CouchFilm': _tv,
  'CouchPage': _tv,
  'CouchLibraryFind': _tv,
  'CouchSettings': _tv,
  'CouchSheet': _tv,
  'CouchTalkPage': _tv,
  'GroupPage': _tv,
  'GuestStage': _tv,
  'LongText': _tv,
  'PreviouslyPage': _tv,
  'AccessibilityPage': _wide,
  'ConnectedAccounts': _wide,
  'CustomPluginsPage': _wide,
  'HomeSettings': _wide,
  'PhonePlayer':
      'Fills the screen with the film and has no bars. watch_test.dart opens it',
  'PerchAddressHelp':
      'Shown before a server is chosen. perch_server_test.dart opens it',
  'ReadingSettingsPage': _wide,
  'SavedSettings': _device,
  '_Detail': _wide,
  'WideBook': _wide,
  'WideLibrary': _wide,
  'WideGroups': _wide,
  'WideChats': _wide,
  'WideNotebook': _wide,
  'FoundBeside': _wide,
  'WideNested': _wide,
  'SettingsFrame': _wide,
  'WideAccount': _wide,
  'WideTheme': _wide,
};
