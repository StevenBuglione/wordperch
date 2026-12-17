import 'dart:async';
import 'dart:convert';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/personal.dart';
import 'package:wordperch_playground/reader/intelligence/device_controller.dart';

void main() {
  const chat = PersonalProvider.chatgpt;
  const router = PersonalProvider.openrouter;
  final menuToken = 'z' * 43;
  test('rejected device actions never reach the desktop', () async {
    final target = PersonalAccounts((_, _) async => fail('Unexpected command'));
    for (final r in [
      target.command('', chat, PersonalAction.status),
      target.command('r', chat, PersonalAction.connect, slot: 3),
      target.command('r', router, PersonalAction.status, slot: 1),
      target.command('r', chat, PersonalAction.preferModel),
      target.command('r', chat, PersonalAction.listModels, choice: menuToken),
      target.command('r', chat, PersonalAction.preferModel, choice: 'Sample A'),
      target.command('r', router, PersonalAction.clearModel),
      PersonalAccounts(
        (_, _) async => fail('Sample command'),
        sampleOnly: true,
      ).command('r', chat, PersonalAction.listModels),
    ]) {
      expect(await r, DeviceAccount.failed);
    }
  });

  test('menu choices are unique, bounded and safe to display', () {
    Map<String, Object> row(
      String title, {
      String? key,
      bool selected = false,
    }) => {'title': title, 'choice': key ?? menuToken, 'selected': selected};
    final first = row('Sample A');
    for (final rows in [
      [first, row('Sample B')],
      [first, row('sample a', key: 'b' * 43)],
      [
        row('Sample A', selected: true),
        row('Other', key: 'b' * 43, selected: true),
      ],
      [row('reader@host.invalid')],
      [row('example/unsafe')],
      [row('bad\u202eformat')],
      [row(' spaced')],
      [row('x' * 141)],
      [row('a', key: 'wrong')],
      List.generate(
        65,
        (i) => row('model $i', key: i.toString().padLeft(43, '0')),
      ),
    ]) {
      expect(
        DeviceAccount.fromJson({
          'state': 'PLAN',
          'models': {'rows': rows},
        }),
        DeviceAccount.failed,
      );
    }
    expect(
      DeviceAccount.fromJson({'state': 'KEY', 'preferredModel': 'X'}),
      DeviceAccount.failed,
    );
    expect(
      DeviceAccount.fromJson({
        'state': 'PLAN',
        'models': {
          'rows': [first],
        },
      }).models!.single.title,
      'Sample A',
    );
  });

  test(
    'closing during sign-in cancels that slot once and ignores late completion',
    () async {
      final started = Completer<String>();
      final requests = <Map<String, Object>>[];
      final controller = DeviceController(
        PersonalAccounts((_, payload) async {
          requests.add(payload);
          if (payload['action'] == 'CONNECT') return started.future;
          return '{"state":"SIGNED_OUT","notice":"CANCELLED"}';
        }),
        'reader',
        chat,
        2,
      );
      final opened = controller.run(PersonalAction.connect);
      controller.chooseSlot(1);
      await controller.run(PersonalAction.connect);
      await controller.cancel();
      controller.dispose();
      started.complete('{"state":"PLAN"}');
      await opened;
      expect(controller.value, isNull);
      expect(requests.map((r) => r['action']), ['CONNECT', 'CANCEL']);
      expect(requests.every((r) => r['slot'] == 2), isTrue);
    },
  );

  test('revocation warnings take priority over another connected slot', () {
    final overview = summarize(const [
      DeviceAccount('PLAN', preferred: 'Sample A'),
      DeviceAccount('EXPIRED', notice: 'CHECK_CHATGPT'),
      DeviceAccount('PLAN'),
    ]);
    expect(overview.slot, 1);
    expect(overview.label, 'Finish sign-out');
    expect(overview.preferred, isNull);
    expect(
      summarize(const [
        DeviceAccount('PLAN', preferred: 'Sample A'),
        DeviceAccount('PLAN'),
      ]).label,
      '2 connected',
    );
  });

  test('model choice disappears after leaving a slot', () async {
    final log = <String>[];
    final manager = PersonalAccounts((path, r) async {
      expect(path, 'account');
      log.add(r['action']! as String);
      return jsonEncode({
        'state': 'PLAN',
        if (r['action'] == 'LIST_MODELS')
          'models': {
            'rows': [
              {'title': 'Sample', 'choice': menuToken},
            ],
          },
      });
    });
    final c = DeviceController(manager, 'reader', chat, 0);
    await c.run(PersonalAction.status);
    await c.run(PersonalAction.listModels);
    expect(c.value!.models!.single.title, 'Sample');
    c.chooseSlot(1);
    await Future<void>.delayed(Duration.zero);
    await c.run(PersonalAction.preferModel, choice: menuToken);
    expect(log, ['STATUS', 'LIST_MODELS', 'STATUS']);
    c.dispose();
  });
}
