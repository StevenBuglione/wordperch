import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';

import 'support/phone_tour.dart';
import 'support/server_inventory.dart';
import 'support/server_places.dart';

const _reworded = {
  'Everything’s running': 'Everything’s fine',
  'Couldn’t check your server. Try again.': 'Couldn’t check your server',
  'WordPerch 0.2.0 is available': 'A new version is here',
  'Readers can carry on as they are. Update when it suits you.':
      'WordPerch 0.2.0. Your server is fine as it is, so there’s no hurry.',
  'Connect your first library': 'Add your books',
  'Invite your first reader.': 'Invite someone',
  'Invite a reader': 'Invite someone',
  'See how': 'Open Updates',
  'Invited · No WordPerch account yet · Identity provider':
      'No WordPerch account yet',
  'Signed in · 12 requests in 30 days': 'AI: 12 requests in 30 days',
};

const _rewordedHere = {
  'Backups: the last one failed': {
    'Last backup': 'Your last good one: a date and time',
  },
};

const _everyNight =
    'Your server backs itself up every night. It keeps a week of nightly '
    'backups and one from each of the four weeks before. Backups you make '
    'stay until you delete them.';

const _everyNightInShort =
    'Your server backs up every night. It keeps the last week, and one from '
    'each of the four weeks before.';

const _noNights = 'Nightly backups are turned off on this server.';

const _elsewhere = 'Keep a copy elsewhere too.';

const _copiedElsewhere = {
  'Backups: Backup copies',
  'Backups: Backup copies that fail',
};

const _saidByTheHour = {'Last backup': 'Backed up last night'};

const _alsoSaid = {
  'Invited · No WordPerch account yet · Identity provider': [
    'Signed out',
    'Uses the company sign-in',
  ],
  'Signed in · 12 requests in 30 days': ['Signed in'],
};

const _shownByThePictureAndPlace = {'Needs you'};

const _renamedActions = {
  'Finish setting up your server': 'Continue setup',
  'See how': 'Open Updates',
  'Connect your first library': 'Add your books',
  'Invite your first reader.': 'Invite someone',
  'Invite a reader': 'Invite someone',
};

const _movedTo = {
  'AI': 'Theo',
  'Invite a reader': 'Invite someone',
  'See how': 'Updates',
  'Updates': 'Updates',
};

PageInventory _before(String name) => PageInventory.fromJson(
  (jsonDecode(File('test/fixtures/server_page_before.json').readAsStringSync())
          as Json)[name]
      as Json,
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> compare(WidgetTester tester, ServerScenario scenario) async {
    final semantics = tester.ensureSemantics();
    final before = _before(scenario.name);
    final now = await scenario.read(
      tester,
      only: {
        for (final name in before.actions.keys) _renamedActions[name] ?? name,
      },
    );
    final reworded = {
      ..._reworded,
      for (final MapEntry(:key, :value) in _saidByTheHour.entries)
        if (now.facts.contains(value)) key: value,
      for (final (note, short) in const [
        (_everyNight, _everyNightInShort),
        (_noNights, _noNights),
      ])
        note: _copiedElsewhere.contains(scenario.name)
            ? short
            : '$short $_elsewhere',
      ...?_rewordedHere[scenario.name],
    };
    expect(
      now.facts,
      containsAll([
        for (final fact in before.facts.difference(
          _shownByThePictureAndPlace,
        )) ...[reworded[fact] ?? fact, ...?_alsoSaid[fact]],
      ]),
    );
    for (final MapEntry(key: name, value: did) in before.actions.entries) {
      final after = now.actions[_renamedActions[name] ?? name];
      expect(after?.calls, did.calls, reason: name);
      expect(after?.opens, _movedTo[name] ?? did.opens, reason: name);
    }
    semantics.dispose();
  }

  for (final scenario in [calmServer, ...serverScenarios]) {
    testWidgets(
      'Your server keeps what it said and did: ${scenario.name}',
      (tester) => compare(tester, scenario),
    );
  }

  testWidgets('People keeps what it said and did', (tester) async {
    await compare(
      tester,
      peopleScenario.within(const ['Nora', 'Theo', 'Imani']),
    );
  });

  for (final scenario in [
    ...backupScenarios,
    ...pluginScenarios,
    ...updateScenarios,
  ]) {
    testWidgets(
      'A page of the server keeps what it said and did: ${scenario.name}',
      (tester) => compare(tester, scenario),
    );
  }
}
