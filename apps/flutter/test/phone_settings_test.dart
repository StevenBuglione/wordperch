import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/home_rows.dart';
import 'package:wordperch_playground/domain/owner_place.dart';
import 'package:wordperch_playground/domain/settings_map.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/settings/phone_settings.dart';

import 'support/sources.dart';

const settings = 'lib/reader/settings';
const admin = 'lib/reader/admin';
const market = 'lib/reader/market';

const pageFiles = {
  SettingsRow.account: [
    '$settings/phone_account_page.dart',
    '$settings/phone_data.dart',
    'lib/reader/account_advanced.dart',
  ],
  SettingsRow.theme: ['$settings/phone_theme.dart'],
  SettingsRow.intelligence: ['$settings/phone_ai.dart'],
  SettingsRow.notifications: ['$settings/phone_notifications.dart'],
  SettingsRow.library: ['$settings/phone_library.dart'],
  SettingsRow.help: ['$settings/phone_help.dart', '$settings/diagnostics.dart'],
};

const wide = 'lib/reader/wide';
const wideFiles = {
  SettingsRow.account: ['$wide/settings_account.dart'],
  SettingsRow.theme: ['$wide/settings_theme.dart'],
};
const searchFile = '$wide/settings_find.dart';

const placeFiles = {
  OwnerPlace.overview: [
    '$admin/server_home.dart',
    '$admin/server_card.dart',
    '$admin/server_name.dart',
    '$admin/server_update.dart',
    '$admin/server_watch.dart',
    '$admin/server_words.dart',
  ],
  OwnerPlace.readers: [
    '$admin/server_people.dart',
    '$admin/person_page.dart',
    '$admin/person_ai.dart',
    '$admin/person_role.dart',
    '$admin/readers.dart',
    '$admin/trusted_devices.dart',
  ],
  OwnerPlace.helpers: ['$admin/helpers.dart'],
  OwnerPlace.feedback: ['$admin/feedback.dart'],
  OwnerPlace.libraries: [
    '$admin/server_libraries.dart',
    '$admin/lending.dart',
    '$admin/author_sources.dart',
    '$admin/tidy_up.dart',
  ],
  OwnerPlace.music: ['$admin/music.dart'],
  OwnerPlace.specialDays: ['$admin/special_days.dart'],
  OwnerPlace.video: ['$admin/video.dart'],
  OwnerPlace.plugins: [
    '$market/plugins_page.dart',
    '$market/item_page.dart',
    '$market/updates_page.dart',
    '$market/parts.dart',
    '$market/progress.dart',
  ],
  OwnerPlace.backups: ['$admin/backups.dart'],
  OwnerPlace.problems: ['$admin/problems.dart'],
  OwnerPlace.address: ['$admin/server_address.dart'],
  OwnerPlace.updates: [
    '$admin/server_updates.dart',
    '$admin/update_page.dart',
    '$admin/update_progress.dart',
    '$admin/update_words.dart',
  ],
  OwnerPlace.advanced: ['$admin/advanced.dart'],
  OwnerPlace.identity: ['$admin/identity.dart'],
  OwnerPlace.keys: ['$admin/keys.dart'],
  OwnerPlace.intelligence: ['$admin/intelligence.dart'],
  OwnerPlace.customPlugins: [
    '$market/custom_plugins_page.dart',
    '$admin/plugins.dart',
  ],
  OwnerPlace.jobs: ['$admin/jobs.dart'],
  OwnerPlace.settings: ['$admin/details.dart', '$admin/update_steps.dart'],
};

const advancedFiles = [
  '$admin/agent_downloads.dart',
  '$admin/agent_program.dart',
  '$admin/plugin_registry.dart',
  '$admin/runtime.dart',
  'lib/reader/connections/activity.dart',
  'lib/reader/connections/destinations.dart',
];

const commandsToType = '$admin/code_commands.dart';

const onlyForScriptsUnderAdvanced = 'settingsApiAddressNote';

final jargon = RegExp(
  r'registr(?:y|ies)\b|recipe|receta|harness|container|contenedor|'
  r'docker|podman|\bnix\b|'
  r'operator|operador|opencode|kavita key|clave de kavita|oidc|webhook|'
  r'metadata|metadatos|sandbox|rootless|webassembly|bearer',
  caseSensitive: false,
);

Iterable<String> readerSources() => Directory('lib/reader')
    .listSync(recursive: true)
    .whereType<File>()
    .map((file) => file.path)
    .where((path) => path.endsWith('.dart'));

void main() {
  List<String> rows(ServerStanding standing) => [
    for (final row in SettingsRow.visible(standing, helped: true)) row.name,
  ];
  const everyone = [
    'account',
    'inbox',
    'activity',
    'aiActivity',
    'helpers',
    'theme',
    'intelligence',
    'devices',
    'notifications',
    'library',
    'help',
  ];
  List<String> joined(String row) => [...everyone]..insert(10, row);

  test('Settings has twelve rows for an admin, eleven for everyone else', () {
    expect(rows(const ServerStanding(linked: true)), joined('server'));
    expect(rows(const ServerStanding()), everyone);
  });

  test('Settings lists only the rows the docs describe, in their order', () {
    final docs = File('../../docs/v2.0/platform/phone-settings.md');
    final table = docs.readAsStringSync().split('| Row | What it holds |')[1];
    final described = table
        .split('\n')
        .skip(2)
        .takeWhile((line) => line.startsWith('|'))
        .map((line) => line.split('|')[1].trim());
    const words = ReaderStrings('en');
    expect(described, [for (final row in SettingsRow.values) row.title(words)]);
  });

  test('AI activity is only for someone who can ask', () {
    const reader = ServerStanding();
    final rows = SettingsRow.visible(reader, asks: false, helped: true);
    expect(rows, isNot(contains(SettingsRow.aiActivity)));
    expect(rows, hasLength(everyone.length - 1));
  });

  test('Helpers is only for a server that has them, while online', () {
    final rows = SettingsRow.visible(const ServerStanding());
    expect(rows, isNot(contains(SettingsRow.helpers)));
    expect(rows, hasLength(everyone.length - 1));
  });

  test('Your server stays while the account is the admin or it is open', () {
    for (final standing in const [
      ServerStanding(open: true),
      ServerStanding(linked: true),
      ServerStanding(open: true, linked: true),
      ServerStanding(open: true, unclaimed: true),
    ]) {
      expect(rows(standing), joined('server'));
      expect(standing.asksInHelp, isFalse);
    }
  });

  test('the way in is plain without an admin and quiet with one', () {
    const nobody = ServerStanding(unclaimed: true);
    expect(rows(nobody), joined('claim'));
    expect(nobody.asksInHelp, isFalse);
    const taken = ServerStanding();
    expect(rows(taken), isNot(contains('claim')));
    expect(taken.asksInHelp, isTrue);
  });

  test('a phone chosen on the server computer finishes its account first', () {
    const chosen = ServerStanding(unclaimed: true, appointed: true);
    expect(chosen.finishes, isTrue);
    expect(rows(chosen), everyone);
    expect(chosen.asksInHelp, isFalse);
    expect(
      const ServerStanding(linked: true, appointed: true).finishes,
      isFalse,
    );
  });

  test('every setting is mounted once, on the page of its own row', () {
    final mounted = <String, Set<String>>{};
    for (final path in readerSources()) {
      if (path == searchFile) continue;
      for (final use in RegExp(
        r'PhoneSetting\.(\w+)',
      ).allMatches(source(path))) {
        (mounted[use[1]!] ??= {}).add(path);
      }
    }
    for (final setting in PhoneSetting.values) {
      final (large, places) = (
        mounted[setting.name]?.where((path) => path.startsWith(wide)) ??
            const <String>[],
        mounted[setting.name]?.where((path) => !path.startsWith(wide)) ??
            const <String>[],
      );
      expect(places, hasLength(1), reason: setting.name);
      expect(pageFiles[setting.row], contains(places.single));
      for (final path in large) {
        expect(wideFiles[setting.row], contains(path), reason: setting.name);
      }
    }
  });

  test('no saved value is written by two phone pages', () {
    final files = [
      for (final group in pageFiles.values) ...group,
      '$settings/ask_history.dart',
      '$settings/series_visibility.dart',
    ];
    for (final key in [
      "'textScale'",
      "'font'",
      "'solid'",
      "'detail'",
      "'notify.newBooks'",
      "'notify.xray'",
      "'notify.admin'",
      "'notify.reminder'",
      "'notify.quiet'",
      "'ask.keepDays'",
      "'library.missingVolumes'",
      'chooseAppearance',
    ]) {
      final writers = files.where((path) => source(path).contains(key));
      expect(writers, hasLength(1), reason: key);
    }
  });

  test('settings taken off the phone are not on any phone page', () {
    for (final path in pageFiles.values.expand((files) => files)) {
      final code = source(path);
      for (final gone in [
        'setHomeRows',
        'setChrome',
        "'spacing'",
        "'margins'",
        "'justify'",
        'notify.whileReading',
        'offlineCacheGb',
        'byFeature',
        'setRate',
      ]) {
        expect(code, isNot(contains(gone)), reason: path);
      }
    }
    expect(source('$admin/details.dart'), isNot(contains('offlineCacheGb')));
  });

  test('old and new links open the row that has the setting now', () {
    for (final row in SettingsRow.values) {
      expect(settingsLinks[row.name], row);
    }
    expect(settingsLinks['reading'], SettingsRow.theme);
    expect(settingsLinks['personalize'], SettingsRow.theme);
    expect(settingsLinks['accessibility'], SettingsRow.theme);
    expect(settingsLinks['voice'], SettingsRow.intelligence);
    expect(settingsLinks['xray'], SettingsRow.intelligence);
    expect(settingsLinks['connections'], SettingsRow.library);
    expect(settingsLinks['about'], SettingsRow.help);
    expect(settingsLinks['admin'], SettingsRow.server);
    for (final link in dataLinks) {
      expect(settingsLinks[link], SettingsRow.account);
    }
  });

  test('old administration links open a page that is still on the phone', () {
    for (final (path, place) in [
      ('sign-in', OwnerPlace.identity),
      ('ai', OwnerPlace.intelligence),
      ('intelligence', OwnerPlace.intelligence),
      ('jobs', OwnerPlace.jobs),
      ('home', OwnerPlace.specialDays),
      ('settings', OwnerPlace.settings),
      ('feedback', OwnerPlace.feedback),
      ('nothing-here', OwnerPlace.overview),
    ]) {
      expect(OwnerPlace.fromPath(path), place, reason: path);
    }
    final reachable = {
      OwnerPlace.overview,
      ...OwnerPlace.server,
      ...OwnerPlace.inAdvanced,
      ...OwnerPlace.inPeople,
    };
    for (final place in OwnerPlace.values) {
      expect(reachable, contains(place), reason: place.name);
    }
  });

  test('every admin task has a page on the phone that performs it', () {
    bool within(String path) =>
        path.startsWith('$admin/') && !path.endsWith('/slots.dart') ||
        path.startsWith('$market/') ||
        path.startsWith('lib/data/') && !path.startsWith('lib/data/api');
    for (final task in AdminTask.values) {
      final code = [
        for (final entry in placeFiles[task.place]!)
          for (final path in reach(entry, into: within)) source(path),
      ].join();
      for (final operation in task.operations) {
        expect(
          Operation.values.map((o) => o.name),
          contains(operation),
          reason: task.name,
        );
        final camel = RegExp('\\.$operation\\b');
        expect(camel.hasMatch(code), isTrue, reason: '$task $operation');
      }
    }
  });

  test('an admin request without a phone task is noticed', () {
    final covered = {
      for (final task in AdminTask.values) ...task.operations,
      ...replacedByPlugins.keys,
    };
    final adminOnly = {
      for (final operation in Operation.values)
        if (operation.path.startsWith('/api/v2/admin/')) operation.name,
    };
    final used = {
      for (final path in reach(
        'lib/reader/owner_page.dart',
        into: (path) =>
            path.startsWith('$admin/') ||
            path.startsWith('$market/') ||
            path.startsWith('lib/data/') && !path.startsWith('lib/data/api'),
      ))
        for (final use in RegExp(r'\.(\w+)').allMatches(source(path)))
          if (adminOnly.contains(use[1])) use[1]!,
    };
    expect(used.length, greaterThan(60));
    expect(used.difference(covered), isEmpty);
    final underPlugins = {
      for (final task in AdminTask.values)
        if (task.place == OwnerPlace.plugins) ...task.operations,
    };
    expect(underPlugins, containsAll(replacedByPlugins.values));
  });

  test('technical words stay inside Advanced', () {
    final inside = {
      ...advancedFiles,
      commandsToType,
      for (final entry in placeFiles.entries)
        if (entry.key.technical) ...entry.value,
    };
    final files = {
      for (final path in readerSources())
        if (!inside.contains(path) && !path.startsWith('lib/reader/i18n/'))
          path,
    };
    final found = [
      for (final path in files)
        for (final text in shownText(path).entries)
          if (jargon.hasMatch(text.value) &&
              text.key != onlyForScriptsUnderAdvanced)
            '$path: ${text.key}',
    ];
    expect(found, isEmpty);
    for (final technical in ['plugin_registry', 'update_steps']) {
      expect(
        shownText('$admin/$technical.dart').values.any(jargon.hasMatch),
        isTrue,
        reason: technical,
      );
    }
    expect(
      shownText('$settings/phone_ai.dart').keys,
      containsAll(['phoneAiVoice', 'phoneSpoilersNote']),
    );
  });

  test('a text that points into Settings names a page that is there', () {
    final way = {
      'en': RegExp(r'\bin Settings, (?:under|open) ([^.,]+)'),
      'es': RegExp(r'\ben Ajustes, (?:en|abre) (?!tu )([^.,]+)'),
    };
    for (final MapEntry(key: language, value: pointing) in way.entries) {
      final words = ReaderStrings(language);
      final pages = {
        for (final row in SettingsRow.values) row.title(words),
        words.phoneAiAccounts,
      };
      final named = {
        for (final path in readerSources())
          for (final said in shownText(path).values)
            for (final way in pointing.allMatches(said)) way[1]!,
      };
      expect(named, contains(words.phoneAiAccounts));
      expect(named.difference(pages), isEmpty, reason: language);
    }
  });

  test('a hidden layout choice still applies until it is put back', () async {
    final stored = <String, String>{
      'home.rows': HomeRows.read(null).show('recent', false).stored,
      'appearance.v1':
          '{"start":"library","labels":false,"noteOrder":["a","b"]}',
      'reader.way': 'focus',
      'reader.textScale': '1.2',
    };
    Future<ReadingSettings> open() => ReadingSettings.open(
      null,
      read: (keys) async => {for (final key in keys) key: ?stored[key]},
      write: (changes) async => changes.forEach((key, value) {
        if (value == null) {
          stored.remove(key);
        } else {
          stored[key] = value;
        }
      }),
    );
    final kept = await open();
    expect(kept.homeRows.visible['recent'], isFalse);
    expect(kept.chrome.start, 'library');
    expect(kept.way, ReadingWay.focus);
    expect(kept.rearranged, isTrue);
    kept.useUsualLayout();
    await kept.flush();
    final usual = await open();
    expect(usual.rearranged, isFalse);
    expect(usual.chrome.start, 'home');
    expect(usual.way, ReadingWay.page);
    expect(usual.chrome.noteOrder, ['a', 'b']);
    expect(usual.scale, 1.2);
  });

  test('a reader who changed nothing is not offered a way back', () async {
    final look = await ReadingSettings.open(
      null,
      read: (_) async => {},
      write: (_) async {},
    );
    expect(look.rearranged, isFalse);
    look.setChrome(look.chrome.change('labels', false));
    expect(look.rearranged, isTrue);
    look.setChrome(look.chrome.change('labels', true));
    expect(look.rearranged, isFalse);
  });

  test('a notification switch keeps the choices it can show', () {
    expect(['phone', 'every'].every(alerts), isTrue);
    expect([null, 'inbox', 'off'].any(alerts), isFalse);
    expect(alertRoute(on: true), 'every');
    expect(alertRoute(on: false), 'inbox');
    expect(alerts('phone', phone: false), isFalse);
    expect(alerts('every', phone: false), isTrue);
    expect(reminds('21:00'), isTrue);
    expect(reminds('off'), isFalse);
    expect(reminds(null), isFalse);
    expect(reminderTime(on: true), '20:00');
    expect([null, 'off', '22-7'].any(keptQuietHours), isFalse);
    expect(['21-7', '23-8'].every(keptQuietHours), isTrue);
  });

  test('Your server asks for what setup left, and nothing otherwise', () {
    Map<String, dynamic> progress(Map<String, String> steps, {String? ai}) => {
      'steps': [
        for (final step in steps.entries) {'id': step.key, 'state': step.value},
      ],
      'ai': ?ai,
    };
    final fresh = progress({
      'owner': 'done',
      'library': 'todo',
      'invite': 'todo',
    }, ai: 'todo');
    final done = progress({
      'owner': 'done',
      'library': 'done',
      'invite': 'done',
    }, ai: 'done');
    final kavita = {'kavitaOrigin': 'https://books.example.test', 'readers': 2};
    final folders = {'kavitaOrigin': null, 'readers': 2};
    expect(setupLeft(fresh), [SetupPart.books, SetupPart.ai, SetupPart.people]);
    expect(serverNeeds(folders, fresh), [ServerNeed.setup]);
    expect(serverNeeds(kavita, done), isEmpty);
    expect(serverNeeds(folders, done), isEmpty);
    expect(serverNeeds(folders, {...fresh, 'dismissed': true}), [
      ServerNeed.library,
    ]);
    expect(
      serverNeeds({...kavita, 'readers': 0}, {...done, 'finished': true}),
      [ServerNeed.people],
    );
    expect(serverNeeds(kavita, null), isEmpty);
    expect(serverNeeds(folders, null), isEmpty);
  });
}
