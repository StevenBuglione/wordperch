import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import 'support/first_start.dart';
import 'support/phone_tour.dart';

final _pictures = Platform.environment['PAGE_PICTURES'];
const _code = 'q7Vd2_LmXr9TzKe4Wb-HsN8uYc3PfJ6gAo1RtEi5SxU';
const _invitation = 'wp-Zk4nR8vTqLm2XeYb7Wc-Ju9HsGd3PfA6oKi1Nr5SxVt';
const _recovery = 'wp-Hn6cV3wJxTq9LdRm2Kb-Ys8ZeGf4PuA7oMi1Bt5RxEk';

const _library = {
  'id': 'novels',
  'name': 'Novels',
  'kind': 'folder',
  'accounts': false,
  'readerAccounts': false,
  'state': 'connected',
  'first': true,
  'books': 48,
  'location': 'Novels',
};
final _titles = [
  'The River Gate',
  'A Quiet Harbour',
  'The Lantern Maker',
  'Salt and Paper',
  'North Room',
  for (var i = 6; i <= 48; i++) 'Volume $i',
];

Map<String, Object?> _entry(String title) => {
  'id': title,
  'path': '$title.epub',
  'digest': 'synthetic',
  'addedAt': 1,
  'changedAt': 1,
  'metadata': {
    'title': title,
    'authors': ['Evelyn West'],
    'words': 24000,
    'language': 'en',
  },
};

Map<String, Object?> _progress({
  String library = 'todo',
  String ai = 'todo',
  String invite = 'todo',
}) => {
  'steps': [
    {'id': 'owner', 'state': 'done'},
    {'id': 'library', 'state': library},
    {'id': 'preview', 'state': library},
    {'id': 'invite', 'state': invite},
    {'id': 'read', 'state': 'todo'},
  ],
  'ai': ai,
  'key': 'ready',
  'dismissed': false,
  'next': library == 'todo' ? 'library' : null,
};

class _Walk {
  _Walk(this.start, this.look);
  final FirstStart start;
  final String look;
  int _page = 0;

  WidgetTester get tester => start.tester;

  Future<void> photograph(String name) async {
    expect(tester.takeException(), isNull, reason: name);
    _page++;
    final folder = _pictures;
    if (folder == null) return;
    final view = tester.binding.renderViews.first;
    final layer = view.debugLayer! as OffsetLayer;
    await tester.runAsync(() async {
      final picture = await layer.toImage(
        Offset.zero & view.size,
        pixelRatio: 2,
      );
      final data = await picture.toByteData(format: ui.ImageByteFormat.png);
      File('$folder/setup-${'$_page'.padLeft(2, '0')}-$name-$look.png')
        ..parent.createSync(recursive: true)
        ..writeAsBytesSync(data!.buffer.asUint8List());
      picture.dispose();
    });
  }

  Future<void> tap(String name) async {
    final target = find.text(name);
    await tester.ensureVisible(target);
    await tester.tap(target);
    await start.frames(40);
  }

  Future<void> type(int field, String words) async {
    await tester.enterText(find.byType(TextField).at(field), words);
    await start.frames(4);
  }

  void done(Map<String, Object?> progress) =>
      start.replies['admin/setup'] = progress;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (look, mode) in const [('dark', 'DARK'), ('light', 'PAPER')]) {
    testWidgets('a new server is set up from its code to the end, $look', (
      tester,
    ) async {
      await FirstStart.run(tester, settings: {'mode': mode}, (start) async {
        final walk = _Walk(start, look);
        start.replies['setup/status'] = {'state': 'claim_required'};
        start.replies['admin/overview'] = {
          'version': '0.1',
          'books': 0,
          'readers': 0,
          'devices': 1,
        };
        walk.done(_progress());
        start.replies['admin/account-invitations'] = (http.Request request) => {
          'code': _invitation,
          'username': (jsonDecode(request.body) as Map)['username'],
          'expiresAt': 1798000000,
        };
        start.replies['admin/libraries/folders'] = [
          for (final name in ['Novels', 'Audiobooks', 'School'])
            {'directory': name, 'writable': false},
        ];
        var added = false;
        start.replies['admin/libraries'] = (http.Request request) {
          added = added || request.method == 'POST';
          return {
            'kinds': <Object>[],
            'libraries': added ? const [_library] : const <Object>[],
          };
        };
        start.replies['admin/libraries/novels/scan'] = {
          'found': 48,
          'indexed': 48,
          'unchanged': 0,
          'removed': 0,
          'remaining': 0,
          'refused': 0,
        };
        start.replies['admin/libraries/novels/entries'] = [
          for (final title in _titles) _entry(title),
        ];
        await start.frames(60);
        await walk.tap('Scan QR code');
        start.scanner.show(
          'https://books.example.com/reader/#/setup?code=$_code',
        );
        await start.frames(90);
        await walk.photograph('new-server');

        await walk.tap('Set up this server');
        await walk.photograph('code');
        start.replies['setup/status'] = {'state': 'owner_ready'};
        await walk.tap('Continue');

        expect(find.text('Create your account'), findsOne);
        await walk.type(0, 'ada');
        await walk.type(1, 'a quiet harbour at dawn');
        await walk.photograph('account');
        start.replies['auth/enroll'] = {'recoveryCode': _recovery};
        start.replies['me'] = {
          'id': 'ada',
          'name': 'ada',
          'role': 'admin',
          'permissions': {'intelligence': true},
        };
        await walk.tap('Continue');
        await walk.photograph('save-code');
        start.replies['admin/overview'] = {
          'version': '0.1',
          'books': 0,
          'readers': 1,
          'devices': 1,
        };
        await walk.tap('I’ve saved them');

        await walk.photograph('books');
        await walk.tap('Use a folder on the server');
        await walk.photograph('folder');
        await walk.tap('Novels');
        await walk.photograph('books-found');
        walk.done(_progress(library: 'done'));
        await walk.tap('Continue');

        await walk.photograph('ai');
        walk.done(_progress(library: 'done', ai: 'skipped'));
        await walk.tap('Continue');

        await walk.type(0, 'mae.linden');
        await walk.photograph('people');
        await walk.tap('Make an invitation');
        await walk.photograph('invitation');
        walk.done(_progress(library: 'done', ai: 'skipped', invite: 'done'));
        await walk.tap('Continue');

        await walk.photograph('ready');
        expect(find.text('Start reading'), findsOne);
      });
    });
  }
}
