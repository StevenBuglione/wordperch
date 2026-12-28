import 'dart:convert';
import 'dart:math' as math;

import 'package:crypto/crypto.dart';
import 'package:http/http.dart' as http;

import '../data/api.dart';
import '../data/request_watch.dart';
import '../domain/reading_pace.dart';
import '../domain/store_build.dart';
import 'book_lists.dart';
import 'catalogue.dart';
import 'conversations.dart';
import 'covers.dart';
import 'display_link.dart';
import 'fixture.dart';
import 'music/replies.dart';
import 'notebook.dart';
import 'owner.dart';
import 'printed.dart';
import 'reading_actions.dart';
import 'sample_accounts.dart';
import 'sample_activity.dart';
import 'sample_books.dart';
import 'sample_chapter.dart';
import 'sample_devices.dart';
import 'sample_diagnostics.dart';
import 'sample_glance.dart';
import 'sample_helpers.dart';
import 'sample_novel.dart';
import 'sample_pages.dart';
import 'sample_return.dart';
import 'sample_talk.dart';
import 'study.dart';

http.Response jsonReply(Object data, [int status = 200]) => http.Response.bytes(
  utf8.encode(jsonEncode(data)),
  status,
  headers: {'content-type': 'application/json'},
);

const _recovery = 'Studio-only-recovery-code-do-not-use-000000';

class StudioLibrary {
  StudioLibrary(
    this.state, {
    this.layout,
    this.focusPractice = false,
    this.antigravity = false,
    bool signedOut = false,
    bool paired = false,
    this.music,
    SampleNovel? novel,
    SampleReturn? returns,
  }) : returns = returns ?? (state == 'returning' ? SampleReturn() : null),
       _given = novel,
       _signedOut = signedOut,
       _display = SampleDisplay(paired);
  final SampleDisplay _display;
  final SampleMusic? music;
  final SampleReturn? returns;
  final SampleNovel? _given;
  late final novel = _given ?? returns?.novel;
  final String? layout;
  final bool focusPractice, antigravity;
  final printed = PrintedSamples();
  final String state;
  final covers = Covers();
  late final notes = SampleNotebook(
    state == 'empty' || state == 'unshared',
    carried: state == 'edition',
  );
  late final pages = SamplePages(notes.empty, notes.kept);
  late final chats = SampleChats(connected: state != 'noAccount');
  final _reading = SampleReadingActions();
  final _owner = SampleOwner();
  final _diagnostics = SampleDiagnostics();
  late final _devices = SampleDevices(state);
  late final _activity = SampleActivity();
  final study = SampleStudy();
  late final helpers = SampleHelpers(books, helped: state == 'helped');
  bool _signedOut;
  Json? _kavita;
  late bool _administers = state == 'owner' || (music?.owner ?? false);
  int _pairing = 0, talksReadied = 0;
  bool _inboxRead = false;
  Json _preferences = {'defaultModel': 'source'};
  int _revision = 0;
  late Json _goals = state == 'empty'
      ? {}
      : {'minutesPerDay': 15, 'booksPerYear': 12, 'revision': 1};

  late final _places = <String, Json>{
    if (const {'edition', 'editionTwo', 'editionChapter'}.contains(state))
      'test': {'href': 'b', 'offset': 0, 'revision': 1},
    'test': ?novel?.place,
  };
  late final _talk = SampleTalk(ownersVoice: antigravity);
  late final _agreement = SampleAgreement(signedIn: antigravity);
  late final _organize = SampleBookLists(books, _places);
  var _failed = false;
  late String _libraryLink = state == 'reconnect'
      ? 'needs_relink'
      : 'not_linked';
  static const _progress = [24, 37, 50, 63, 18, 83, 45, 9];
  late final catalogue = SampleCatalogue(books);
  static const chapters = ['The crossing', 'The map room', 'The last ferry'];
  String _line(int index) {
    final line = sampleBooks[index].line;
    return focusPractice && index == 0 ? '$line $focusPassage' : line;
  }

  late final titles = music?.chapters ?? novel?.titles ?? chapters;
  String _text(String title, int index) => index == 0 && novel != null
      ? novel!.text(title)
      : sampleChapter(title, _line(index));
  static final _refs = [
    ...'abcdefghij'.split(''),
    for (var i = 10; i < 200; i++) 'c$i',
  ];
  final _wordCounts = <(int, bool, int), List<int>>{};
  List<int> _chapterWords(int index) => _wordCounts.putIfAbsent(
    (index, focusPractice && index == 0, titles.length),
    () => [
      for (final title in titles)
        RegExp(r'\S+').allMatches(_text(title, index)).length,
    ],
  );
  static String id(int i) => i == 0 ? 'test' : 'v$i';
  static int index(String id) =>
      id == 'test' ? 0 : int.tryParse(id.replaceFirst('v', '')) ?? -1;
  late final books = <Json>[
    if (state != 'empty' && state != 'unshared')
      for (
        var i = 0;
        i < (state == 'catalogue' ? sampleBooks.length : fixtureBooks.length);
        i++
      )
        _book(i),
  ];
  Json _book(int i) {
    final b = sampleBooks[i];
    final words = _chapterWords(i).reduce((a, b) => a + b);
    final progress = i < _progress.length
        ? _progress[i]
        : switch ((b.series, b.volume)) {
            ('The North Line', 1 || 2) => 100,
            ('The North Line', 3) => 46,
            _ => 0,
          };
    final left = (words * (100 - progress) / 100).round();
    return {
      'id': id(i),
      'title': i == 0 && state == 'long'
          ? 'The River Gate and the Unexpected Return of the Mapmaker’s Daughter to the Islands Beyond the Last Harbour'
          : b.title,
      'author': b.author,
      'year': b.year,
      'series': ?b.series,
      'number': ?b.volume,
      if (b.series case final name?) 'seriesId': SampleCatalogue.seriesId(name),
      'library': 'Stories',
      'coverPath': 'books/${id(i)}/cover',
      'editionId': id(i),
      'sectionHref': 'a',
      'chapter': 1,
      'chapters': 3,
      'words': words,
      'wordsLeft': left,
      'minutes': const ReadingPace().minutes(words, null),
      'minutesLeft': const ReadingPace().minutes(left, null),
      'progressPercent': progress,
      'status': progress == 100
          ? 'finished'
          : progress > 0
          ? 'reading'
          : 'unread',
    };
  }

  Api open({
    required bool tv,
    http.Client Function(http.Client)? wrap,
    bool store = storeBuild,
    RequestWatch? watch,
  }) => fixture(
    watch: watch,
    store: store,
    wrap: wrap,
    tv: tv,
    strict: false,
    intercept: handle,
    ask: state != 'restricted',
    helped: true,
  );

  Future<http.Response?> handle(http.Request r) async {
    final path = r.url.path
        .substring('/api/v2/'.length)
        .replaceFirst(RegExp('^display/'), '');
    final query = r.url.queryParameters;
    final tv = r.url.path.contains('/display/');
    if (await music?.reply(path, r) case final answer?) return answer;
    if (path == 'display' && r.method == 'DELETE') {
      _signedOut = true;
      return http.Response('', 204);
    }
    if (_signedOut && path == 'display') return http.Response('{}', 401);
    if (_signedOut && path == 'pairings' && r.method == 'POST') {
      _pairing++;
      return jsonReply({
        'id': 'sample-$_pairing',
        'code': 'DEMO${(_pairing % 10000).toString().padLeft(4, '0')}',
        'proof': 'synthetic',
      });
    }
    if (_signedOut && path == 'pairings/sample-$_pairing/exchange') {
      return http.Response('{}', 409);
    }
    if (_signedOut && path == 'pairings/sample-$_pairing/cancel') {
      return http.Response('', 204);
    }
    if (!_signedOut &&
        !tv &&
        (path == 'me/libraries' || path == 'me/libraries/test')) {
      if (path.endsWith('/test')) {
        if (r.method == 'PUT') _libraryLink = 'linked';
        if (r.method == 'DELETE') _libraryLink = 'not_linked';
      }
      return jsonReply({
        'libraries': [
          if (state != 'independent')
            {
              'id': 'test',
              'name': 'Stories',
              'credential': 'library/test',
              'state': _libraryLink,
              if (_libraryLink == 'linked') 'account': 'Alex',
            },
        ],
      });
    }
    if (state == 'reconnect' &&
        _libraryLink == 'needs_relink' &&
        (path == 'home' || path == 'books')) {
      return jsonReply({'code': 'upstream_key_rejected'}, 401);
    }
    if (state == 'independent' && !tv) {
      if (path == 'auth/methods') {
        return jsonReply({'wordPerch': true, 'kavita': false});
      }
      if (path == 'capabilities') {
        return jsonReply({
          'apiMajor': 2,
          'displayMajor': 2,
          'libraryConfigured': false,
        });
      }
      if (path == 'auth/enroll' || path == 'auth/recover') {
        _signedOut = path == 'auth/recover';
        return jsonReply({'recoveryCode': _recovery});
      }
      if (path == 'auth/wordperch') _signedOut = false;
      if (!_signedOut && (path == 'auth/wordperch' || path == 'me')) {
        return jsonReply({
          'id': 'sample',
          'name': 'Alex',
          'role': 'reader',
          'wordPerchAccount': true,
          'username': 'alex',
          'libraryAvailable': false,
        });
      }
    }
    if (path == 'me' && !_signedOut && _devices.username != null) {
      return jsonReply({
        'id': 'u',
        'name': 'Reader',
        'role': 'reader',
        'wordPerchAccount': true,
        'username': _devices.username,
      });
    }
    if (path == 'auth/logout' || path == 'auth/logout-all') {
      _signedOut = true;
      return http.Response('', 204);
    }
    if (path == 'auth/wordperch') {
      if ((jsonDecode(r.body) as Json)['password'] == '') {
        return http.Response('{}', 401);
      }
      _signedOut = false;
      return jsonReply({
        'id': 'u',
        'name': 'Reader',
        'role': 'reader',
        'wordPerchAccount': true,
      });
    }
    if (path == 'me' && _signedOut) return http.Response('{}', 401);
    if (path == 'auth/enroll' || path == 'auth/recover') {
      _signedOut = false;
      return jsonReply({'recoveryCode': _recovery});
    }
    if (path == 'me/account' && !tv && !_signedOut) {
      _devices.username = (jsonDecode(r.body) as Json)['username'] as String?;
      return jsonReply({'recoveryCode': _recovery});
    }
    if (path == 'me' && !tv && state == 'unfinished') {
      return jsonReply({
        'id': 'u',
        'name': 'Alex Reader',
        'role': 'reader',
        'finishAccount': true,
        'permissions': {'intelligence': true},
      });
    }
    if (path == 'setup/claim' && !tv) {
      final code = (jsonDecode(r.body) as Json)['code'] as String;
      if (code.startsWith('wrong')) {
        return http.Response('{"code":"claim_invalid_or_expired"}', 401);
      }
      _administers = true;
      _devices
        ..open = true
        ..redeemed = true;
      return http.Response('{"state":"owner_ready"}', 201);
    }
    if (path == 'setup/status') return jsonReply({'state': 'owner_ready'});
    if (path == 'capabilities') {
      return jsonReply({
        'apiMajor': 2,
        'displayMajor': 2,
        'libraryConfigured': true,
      });
    }
    if (path == 'auth/methods') {
      return jsonReply({
        'kavita': false,
        'wordPerch': true,
        if (state == 'provider') 'oidc': {'name': 'Google'},
      });
    }
    if (path == 'auth/session') {
      return jsonReply({'state': _signedOut ? 'signed_out' : 'signed_in'});
    }
    if (!tv && !_signedOut && path == 'me/devices' && r.method == 'GET') {
      return jsonReply({
        'devices': _devices.list(
          paired: _display.paired,
          reading: sampleBooks.first.title,
        ),
        'passwordToSignOutOthers': !_devices.trusted,
      });
    }
    if (!tv && !_signedOut && path.startsWith('me/plugins')) {
      final reply = _owner.plugins.forReader(
        r.method,
        path,
        r.body.isEmpty ? <String, dynamic>{} : jsonDecode(r.body) as Json,
      );
      return reply == null ? http.Response('{}', 404) : jsonReply(reply);
    }
    if (!tv && !_signedOut && path == 'me/devices/sample-tv') {
      return _display.reply(r.method, 'devices/sample-tv', const {}) == true
          ? http.Response('', 204)
          : http.Response('{}', 404);
    }
    if (!tv &&
        !_signedOut &&
        (path.startsWith('me/devices/') ||
            path.startsWith('me/admin') ||
            path == 'me/password' ||
            _administers &&
                (path == 'admin/link' ||
                    path.startsWith('admin/trusted-devices') ||
                    RegExp(r'^admin/readers/[^/]+/devices$').hasMatch(path)))) {
      final result = _devices.reply(
        r.method,
        path,
        r.body.isEmpty ? <String, dynamic>{} : jsonDecode(r.body) as Json,
      );
      if (result == null) {
        return http.Response(
          path == 'me/admin/open' || path == 'me/password'
              ? '{"code":"admin_proof_rejected"}'
              : '{"code":"admin_device_not_trusted"}',
          403,
        );
      }
      if (path == 'me/admin/open') _administers = true;
      return result == true ? http.Response('', 204) : jsonReply(result);
    }
    if (!tv && !_signedOut && path.startsWith('me/diagnostics')) {
      return _diagnostics.mine(r.method, path);
    }
    if (_administers &&
        !tv &&
        !_signedOut &&
        path.startsWith('admin/diagnostics')) {
      return _diagnostics.server(r.method, path, r.body);
    }
    if (path.startsWith('admin/') || path.startsWith('metadata/')) {
      if (!_administers || tv || _signedOut) {
        return http.Response('{"code":"owner_required"}', 403);
      }
      if (path == 'admin/glance') {
        return sampleGlance(
          (part) async => (await handle(
            http.Request('GET', r.url.replace(path: '/api/v2/$part')),
          ))!,
        );
      }
      if (path == 'admin/video') return jsonReply({'sources': <Object>[]});
      if (path == 'admin/plugins' && r.method == 'POST') {
        return _owner.plugins.upload(r.bodyBytes)
            ? jsonReply({})
            : http.Response('{"code":"invalid_plugin"}', 422);
      }
      if (path == 'admin/libraries/inbox' && r.method == 'POST') {
        return jsonReply(
          _owner.folders.upload(
            r.url.queryParameters['name'] ?? 'Sample.epub',
            r.bodyBytes.length,
          ),
        );
      }
      if (path == 'admin/helpers') {
        return jsonReply(
          helpers.reply(
            r.method,
            path,
            r.body.isEmpty ? <String, dynamic>{} : jsonDecode(r.body) as Json,
          )!,
        );
      }
      final result = _owner.reply(
        r.method,
        path,
        r.body.isEmpty ? <String, dynamic>{} : jsonDecode(r.body),
      );
      return result == null ? http.Response('{}', 405) : jsonReply(result);
    }
    if (!tv &&
        !_signedOut &&
        (path.startsWith('devices') || path.startsWith('pairings/'))) {
      final result = _display.reply(
        r.method,
        path,
        r.body.isEmpty ? <String, dynamic>{} : jsonDecode(r.body) as Json,
      );
      if (result == null) return http.Response('{}', 404);
      return result == true ? http.Response('', 204) : jsonReply(result);
    }
    if (path == 'me/inbox/seen' && !tv && !_signedOut && r.method == 'POST') {
      _inboxRead = true;
      return http.Response('', 204);
    }
    if (path == 'me/inbox' && !tv && !_signedOut && r.method == 'GET') {
      final items = [
        if (state == 'trustedPhone') SampleDevices.notice,
        if (state == 'helped') helpers.message,
        if (books.isNotEmpty) ...[
          {
            'id': 'library',
            'kind': 'book',
            'at': 3,
            'title': '${books[1]['title']} is in your library',
            'body': 'Added to your server.',
            'bookId': id(1),
            'unread': !_inboxRead,
          },
          {
            'id': 'reply',
            'kind': 'reply',
            'at': 2,
            'title': 'A reply waits for Chapter 3',
            'body':
                'It talks about this book up to Chapter 3, so it opens when you get there.',
            'waitsFor': 3,
            'unread': !_inboxRead,
          },
          {
            'id': 'guide',
            'kind': 'xray',
            'at': 1,
            'title': 'X-Ray is ready',
            'body': books.first['title'],
            'bookId': id(0),
            'unread': false,
          },
        ],
      ];
      return jsonReply({
        'unread': items.where((item) => item['unread'] == true).length,
        'items': items,
      });
    }
    if (path == 'me/stats/goals' && !tv && !_signedOut && r.method == 'PUT') {
      final edit = jsonDecode(r.body) as Json;
      final revision = _goals['revision'] as int? ?? 0;
      if (edit['revision'] != revision) return http.Response('{}', 409);
      _goals = {
        'revision': revision + 1,
        'minutesPerDay': ?edit['minutesPerDay'],
        'booksPerYear': ?edit['booksPerYear'],
      };
      return jsonReply(_goals);
    }
    if (path == 'me/stats' && !_signedOut && r.method == 'GET') {
      const minutes = [0, 13, 26, 0, 22, 15, 7, 0, 0, 14, 9, 12, 7, 18];
      return jsonReply({
        'today': 20220,
        'goals': _goals,
        'zone': 'UTC',
        'minutesToday': minutes.last,
        'week': {'minutes': 60, 'activeDays': 5, 'booksFinished': 0},
        'month': {'minutes': 143, 'activeDays': 10, 'booksFinished': 1},
        'year': {'minutes': 1127, 'activeDays': 56, 'booksFinished': 4},
        'days': [
          for (final (i, value) in minutes.indexed)
            {'day': 20220 - 13 + i, 'minutes': value},
        ],
        'streak': {'days': 5},
        'books': [
          if (books.isNotEmpty)
            {'bookId': 'test', 'title': books.first['title'], 'minutes': 18},
        ],
      });
    }
    if (path == 'me/credentials' && !tv && !_signedOut && r.method == 'GET') {
      return jsonReply({
        'slots': [
          if (state != 'independent' && state != 'reconnect')
            {
              'kind': 'library',
              'provider': 'kavita',
              'method': 'api_key',
              'title': 'Kavita',
            },
        ],
        'credentials': [?_kavita],
      });
    }
    if (path == 'me/credentials/library/kavita' && !tv && r.method == 'PUT') {
      final secret = (jsonDecode(r.body) as Json)['secret'] as String;
      if (secret.startsWith('wrong')) {
        return jsonReply({'code': 'invalid_credential'}, 422);
      }
      return jsonReply(
        _kavita = {
          'handle': 'library-kavita',
          'kind': 'library',
          'provider': 'kavita',
          'title': 'Kavita',
          'method': 'api_key',
          'state': 'linked',
          'createdAt': 1789000000,
          'updatedAt': 1789000000,
        },
      );
    }
    if (path == 'me/ai') {
      if (state == 'restricted') return http.Response('{}', 403);
      return jsonReply({'signInHere': !tv, 'connections': _agreement.accounts});
    }
    if (path == 'me/ai/sample-antigravity/agreement' && !tv) {
      return _agreement.agree();
    }
    if (path == 'me/ai/sample-antigravity/answer' && !tv) {
      final choice = (jsonDecode(r.body) as Json)['choice'] == true;
      return _agreement.answer(choice: choice);
    }
    if (!tv) {
      if (_agreement.signIn(r.method, path) case final reply?) return reply;
    }
    if (path.startsWith('me/ai/') && path.contains('/sign-in') && !tv) {
      return sampleSignIn(r.method, path);
    }
    if (path == 'me/preferences' && r.method == 'PUT') {
      final values = (jsonDecode(r.body) as Json)['values'] as Json;
      _talk.off = (values['voice.talk'] ?? _talk.switched) == 'off';
    }
    if (path.startsWith('admin/voice/owner/') && _administers && !tv) {
      _talk.ownerVoice.turn(on: (jsonDecode(r.body) as Json)['on'] == true);
    }
    if ((path.startsWith('me/voice/agents') ||
            path.startsWith('me/voice/actions')) &&
        !tv) {
      return _talk.reply(path, r.method, r.body, state);
    }
    if (path == 'me/ai/ready') return http.Response('', 204);
    if (path == 'me/voice/ready') {
      talksReadied++;
      return http.Response('', 204);
    }
    if (path == 'me/voice') {
      return jsonReply({
        'account': 'Studio · simulated audio',
        'available': !tv && state != 'restricted',
        if (!tv && query['book'] != null) ...{
          'purposes': ['catchUp', 'remember'],
          'speaksFirst': true,
        },
      });
    }
    final body = r.body.isNotEmpty && r.body.startsWith('{')
        ? jsonDecode(r.body) as Json
        : <String, dynamic>{};
    if (_organize.reply(
          r.method,
          path,
          body,
          query['book'],
          display: tv,
          signedOut: _signedOut,
        )
        case (final code, final data)) {
      return data == null ? http.Response('', code) : jsonReply(data, code);
    }
    if (path == 'me/feedback' && !tv && !_signedOut && r.method == 'POST') {
      return jsonReply({
        'id': 'sample',
        'reader': 'Reader',
        'kind': body['kind'],
        'bookId': ?body['bookId'],
        'body': body['body'],
        'state': 'new',
        'createdAt': 1,
      });
    }
    if (!_signedOut && path.startsWith('me/helpers')) {
      return switch (helpers.reply(r.method, path, body)) {
        null => http.Response('{"code":"helper_not_found"}', 404),
        true => http.Response('', 204),
        final data => jsonReply(data),
      };
    }
    if (path == 'highlights' && r.method == 'GET') {
      return jsonReply(notes.highlights(query, display: tv));
    }
    if (path.startsWith('bookmarks/') && r.method == 'DELETE') {
      if (_signedOut) return http.Response('{}', 401);
      return http.Response(
        '',
        _reading.remove(path.substring('bookmarks/'.length)) ? 204 : 404,
      );
    }
    if (path.startsWith('me/books/') &&
        path.endsWith('/intelligence') &&
        r.method == 'PUT') {
      if (tv || _signedOut || state == 'restricted') {
        return http.Response('{}', 403);
      }
      final book = path.split('/')[2];
      if (!books.any((b) => b['id'] == book)) return http.Response('{}', 404);
      final result = _reading.change(book, body);
      return result == null ? http.Response('{}', 409) : jsonReply(result);
    }
    if (path == 'me/intelligence/usage' && r.method == 'GET') {
      if (tv || _signedOut) return http.Response('{}', 403);
      return jsonReply(switch (state) {
        'activity' => SampleActivity.receipts,
        'restricted' => SampleActivity.readings,
        _ => <Json>[],
      });
    }
    if (path == 'me/intelligence') {
      if (state == 'restricted' || _signedOut) return http.Response('{}', 403);
      if (r.method == 'PATCH') {
        if (tv) return http.Response('{}', 403);
        if (body['revision'] != _revision) return http.Response('{}', 409);
        _preferences = body['settings'] as Json;
        _revision++;
      }
      return jsonReply({
        if (tv ? null : query['book'] case final String book) ...{
          'bookPrivate': _reading.privacy(book)['private'],
          'bookRevision': _reading.privacy(book)['revision'],
        },
        'settings': _preferences,
        'revision': _revision,
        'models': <Json>[
          if (state == 'owner' || (returns?.writes ?? false))
            for (final name in ['Claude Opus', 'Claude Haiku'])
              {
                'id': 'account:sample-${name.split(' ').last.toLowerCase()}',
                'label': name,
                'service': 'Claude',
                'destination': 'anthropic',
                'billing': 'claude-plan',
                'status': 'ready',
                'tasks': ['explain', 'ask', 'recap', 'quiz', 'xray', 'word'],
              },
        ],
      });
    }
    if (state == 'activity' && !tv && path.startsWith('me/ai/tasks')) {
      if (path == 'me/ai/tasks') return jsonReply(_activity.list);
      if (path == 'me/ai/tasks/events') return http.Response('', 200);
      if (r.method == 'POST') {
        return jsonReply(_activity.stop(path.split('/')[3]));
      }
    }
    if (path.startsWith('me/ai/')) {
      if (state == 'restricted') return http.Response('{}', 403);
      if (_signedOut) return http.Response('{}', 401);
      final answer = chats.reply(r.method, path, body, books);
      if (answer != null) return jsonReply(answer);
    }
    if (path.startsWith('me/notebook')) {
      if (state == 'offline') return jsonReply({'error': 'unavailable'}, 503);
      final answer = pages.reply(r.method, path, body, query, books);
      if (answer != null) return jsonReply(answer.body, answer.status);
    }
    if (path.contains('note')) {
      final result = notes.reply(r.method, path, body, books);
      if (result != null) {
        return jsonReply(result, r.method == 'POST' ? 201 : 200);
      }
    }

    if (['me', 'display'].contains(path) && state == 'loading') {
      await Future<void>.delayed(const Duration(seconds: 8));
    }
    if ((path == 'home' || path == 'books') && state == 'error' && !_failed) {
      _failed = true;
      return jsonReply({'error': 'unavailable'}, 503);
    }
    if (path == 'home') {
      final visible = books.where(_organize.visible).toList();
      return jsonReply({
        'readerName': 'Lee',
        'canRead': true,
        'notes': <Json>[],
        'books': visible,
        'upNext': visible.where(_organize.queued).toList(),
        'reading': visible.where((b) => b['status'] == 'reading').toList(),
        if (visible.firstOrNull case final first?)
          'featured': {...first, 'returning': ?returns?.home},
        if (books.isNotEmpty) 'helpers': tv ? helpers.tv() : helpers.home,
        if (visible.firstOrNull?['id'] == 'test')
          'passage': {'text': stoppedPassage, 'chapter': 1},
        if (state == 'offline') 'libraryOffline': true,
        if (state == 'unshared') 'noLibrary': true,
      });
    }
    final q = (query['query'] ?? '').toLowerCase();
    bool matches(String s) => s.toLowerCase().contains(q);
    if (path == 'books') {
      final list = books
          .where(
            (b) =>
                _organize.includes(query['shelf'], b) &&
                (matches(b['title'] as String) ||
                    matches(b['author'] as String)) &&
                (query['status'] == null || query['status'] == b['status']) &&
                (query['series'] == null ||
                    b['seriesId']?.toString() == query['series']) &&
                (query['author'] == null ||
                    b['author'] == catalogue.authors[query['author']]?['name']),
          )
          .toList();
      if (query['sort'] == 'title') {
        list.sort(
          (a, b) => (a['title'] as String).compareTo(b['title'] as String),
        );
      }
      return jsonReply({
        'books': list,
        'libraries': ['Stories'],
        'total': list.length,
      });
    }
    final parts = path.split('/');
    if (parts.length == 2 &&
        (parts.first == 'authors' || parts.first == 'series')) {
      final groups = parts.first == 'authors'
          ? catalogue.authors
          : catalogue.series;
      final group = groups[parts.last];
      return group == null ? http.Response('', 404) : jsonReply(group);
    }
    if (['search', 'authors', 'series'].contains(path)) {
      return jsonReply({
        'query': q,
        if (path == 'search')
          'books': [
            for (final book in books)
              if (matches(book['title'] as String) ||
                  matches(book['author'] as String))
                book,
          ],
        'authors': catalogue.summaries(catalogue.authors, matches),
        'series': catalogue.summaries(catalogue.series, matches),
        'people': [
          if (books.isNotEmpty && matches('Mara'))
            {
              'bookId': 'test',
              'name': 'Mara',
              'kind': 'person',
              'mentions': 4,
              'total': 8,
              'firstChapter': 1,
              'bookTitle': 'The River Gate',
            },
        ],
      });
    }
    if (parts.length >= 2 &&
        {'books', 'editions', 'covers'}.contains(parts.first)) {
      final i = index(parts[1]);
      if (i < 0 || i >= books.length) return http.Response('', 404);
      final book = books[i], b = sampleBooks[i];
      if (path == 'books/test/chapter-people' && returns != null) {
        return jsonReply(returns!.people);
      }
      if (path == 'books/test/catch-up' && returns != null) {
        return returns!.reply(r.method, body);
      }
      if (path.contains('/intelligence/') ||
          path.endsWith('/study') ||
          path.endsWith('/recap-scopes')) {
        if (state == 'restricted') return http.Response('{}', 403);
        final value = study.reply(path, body, i);
        if (value != null) return jsonReply(value);
      }
      if (layout != null && path.contains('/pages')) {
        return printed.reply(path, layout!);
      }
      if (path.endsWith('/cover') || parts.first == 'covers') {
        return state == 'missing'
            ? http.Response('', 404)
            : http.Response.bytes(await covers.get(i), 200);
      }
      if (parts.first == 'books' && parts.length == 2) return jsonReply(book);
      if (parts.first == 'books' &&
          parts.length == 3 &&
          parts.last == 'bookmarks') {
        if (_signedOut) return http.Response('{}', 401);
        return switch (r.method) {
          'GET' => jsonReply({'bookmarks': _reading.bookmarks(parts[1])}),
          'POST' => jsonReply(_reading.add(parts[1], body), 201),
          _ => http.Response('{}', 405),
        };
      }
      if (parts.first == 'books' &&
          parts.length == 3 &&
          parts.last == 'ask' &&
          r.method == 'POST') {
        if (_signedOut || state == 'restricted') {
          return http.Response('{}', 403);
        }
        return jsonReply(
          _reading.answer(
            i,
            body['question'] as String,
            tv ? [] : notes.sources(parts[1]),
          ),
        );
      }
      if (path.endsWith('/debrief')) {
        final chapter = int.parse(r.url.queryParameters['chapter'] ?? '1');
        final title = titles[chapter - 1], words = _text(title, i);
        final parts = words.split('\n\n');
        final part = parts[math.min(chapter, parts.length - 1)];
        final quote = chapter == 1 && words.contains(b.line)
            ? b.line
            : RegExp(r'^.+?[.?!”](?=\s|$)').stringMatch(part) ?? part;
        final start = words.indexOf(quote);
        final names = i == 0 ? ['Mara', 'Jory'] : <String>[];
        return jsonReply({
          'met': names,
          'moments': [
            {
              'title': title,
              'kind': 'passage',
              'quote': quote,
              'href': _refs[chapter - 1],
              'start': start,
              'end': start + quote.length,
              'names': names,
            },
          ],
        });
      }
      if (path.endsWith('/detail')) {
        return jsonReply({
          'book': book,
          'about': {
            'summary': b.summary,
            'writers': [b.author],
            'genres': [b.genre],
            'year': b.year,
            'language': 'English',
          },
          'canRead': true,
          'notes': tv || _signedOut || state == 'restricted'
              ? <Json>[]
              : notes.forBook(id(i)),
          'enrichments': <Json>[],
          if (b.series != null)
            'series': {
              ...catalogue.series[book['seriesId'].toString()]!,
              'number': b.volume,
            },
          'sections': [
            for (final (j, title) in titles.indexed)
              {
                'href': _refs[j],
                'chapter': j + 1,
                'index': j,
                'title': title,
                'depth': ?novel?.depth(title),
                'words': _chapterWords(i)[j],
                'minutes': const ReadingPace().minutes(
                  _chapterWords(i)[j],
                  null,
                ),
              },
          ],
        });
      }
      if (path.endsWith('/xray/person')) {
        final name = query['name'] ?? 'Mara';
        final place = name == 'The far bank';
        final total = place
            ? 1
            : name == 'Jory'
            ? 3
            : 8;
        final focus = name == 'Jory' ? ferryLine : b.line;
        return jsonReply({
          'name': name,
          'kind': place ? 'place' : 'person',
          'total': total,
          'firstChapter': 1,
          'chapters': [total],
          'connections': [
            if (!place && i == 0)
              {'name': name == 'Mara' ? 'Jory' : 'Mara', 'together': 2},
          ],
          if (i == 0 && !place) 'moments': [samplePassage(b.line, focus)],
        });
      }
      if (path.endsWith('/xray')) {
        return jsonReply({
          'scope': query['scope'] ?? 'book',
          'upTo': 1,
          'entries': [
            {
              'name': 'Mara',
              'kind': 'person',
              'mentions': 4,
              'total': 8,
              'firstChapter': 1,
              'summary': 'A mapmaker’s daughter.',
            },
            if (i == 0) ...[
              {
                'name': 'Jory',
                'kind': 'person',
                'mentions': 2,
                'total': 3,
                'firstChapter': 1,
              },
              {
                'name': 'The far bank',
                'kind': 'place',
                'mentions': 1,
                'total': 1,
                'firstChapter': 1,
              },
            ],
          ],
        });
      }
      if (path.endsWith('/progress')) {
        final key = id(i);
        if (r.method == 'PUT') {
          final place = jsonDecode(r.body) as Json;
          final next = _places[key] = {
            'href': place['href'],
            'offset': place['offset'],
            'revision': ((_places[key]?['revision'] as int?) ?? 0) + 1,
          };
          return jsonReply(
            r.url.path.contains('/display/')
                ? {'saved': true, 'checkpoint': next}
                : next,
          );
        }
        return _places[key] == null
            ? http.Response('', 204)
            : jsonReply(_places[key]!);
      }
      if (parts.first == 'editions' ||
          path.endsWith('/open') ||
          path.endsWith('/prepare')) {
        return _edition(i, path, r);
      }
    }
    return null;
  }

  Json get _lastElsewhere => {
    if (state.startsWith('edition')) 'placeNotice': 'another_edition',
    if (state == 'editionTwo') 'placeElsewhere': {'href': 'c', 'offset': 0},
    if (state == 'editionChapter')
      'placeElsewhere': {'href': 'b', 'offset': 60},
  };

  http.Response? _edition(int i, String path, http.Request request) {
    final copy = {
      'title': books[i]['title'],
      'editionId': id(i),
      'layout': ?layout,
      'sourceSha256': 'sample-$i',
      'textVersion': '1',
    };
    if (path.endsWith('/prepare')) {
      return jsonReply({...copy, ..._lastElsewhere});
    }
    if (path.endsWith('/markup')) {
      final href = request.url.queryParameters['href'];
      final section = href == null ? -1 : _refs.indexOf(href);
      return jsonReply({
        'href': href,
        'marks': [
          if (section >= 0 && layout == null && novel != null)
            ...novel!.marks(titles[section])
          else if (section >= 0 && layout == null)
            {
              'kind': 'heading',
              'level': 1,
              'start': 0,
              'end': titles[section].length,
            },
        ],
      });
    }
    if (path.endsWith('/chapters')) return jsonReply({'chapters': <Json>[]});
    if (path.endsWith('/writer')) {
      return jsonReply({
        'epoch': 'sample',
        'offset': (jsonDecode(request.body) as Json)['offset'],
        'expiresAt': 4102444800,
      });
    }
    if (path.endsWith('/sample')) return jsonReply(<Json>[]);
    if (path.endsWith('/read-ranges')) {
      return jsonReply({
        ...jsonDecode(request.body) as Json,
        'expiresAt': 4102444800,
      });
    }
    final texts = [for (final chapter in titles) _text(chapter, i)];
    if (path.endsWith('/read-ranges/reach')) {
      return jsonReply({
        'href': 'a',
        'offset': texts.first.length,
        'done': false,
      });
    }
    final blocks = [
      for (final (j, t) in texts.indexed)
        {
          'href': _refs[j],
          'spineIndex': j,
          'id': 'block$j',
          'start': 0,
          'end': t.length,
          'sha256': sha256.convert(utf8.encode(t)).toString(),
        },
    ];
    if (path.endsWith('/manifest')) {
      return jsonReply({...copy, 'blocks': blocks});
    }
    final block = blocks
        .where((v) => v['id'] == path.split('/').last)
        .firstOrNull;
    if (block != null) {
      return jsonReply({
        'descriptor': block,
        'text': texts[block['spineIndex']! as int],
      });
    }
    if (path.endsWith('/open') || path.endsWith('/section')) {
      final href =
          request.url.queryParameters['href'] ??
          _places[id(i)]?['href'] as String? ??
          'a';
      final at = _refs.indexOf(href).clamp(0, titles.length - 1);
      return jsonReply({
        ...copy,
        if (path.endsWith('/open')) ..._lastElsewhere,
        'href': _refs[at],
        'sections': [
          for (final (j, t) in texts.indexed)
            {
              'href': _refs[j],
              'title': titles[j],
              'depth': ?novel?.depth(titles[j]),
              'chapter': j + 1,
              'index': j,
              'words': _chapterWords(i)[j],
              'length': t.length,
            },
        ],
        'text': texts[at],
        'sha256': blocks[at]['sha256'],
      });
    }
    return null;
  }
}
