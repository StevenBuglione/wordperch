import 'dart:convert';

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;

import '../test/support/phone_pages.dart';
import '../test/support/phone_tour.dart';
import '../test/support/server_inventory.dart';

const _screen = Size(402, 2600);
const _long = 40, _ofAKind = 6;

const _empty = 'waits for the empty fields above it';
const _unchanged = 'waits for a change above it';
const _alreadyChosen = 'is the choice already made';

const _quiet = {
  'Company sign-in': {'Save groups': _unchanged},
  'Where copies go': {'Check and save': _empty},
  'Backup copies set up again': {'Check and save': _empty},
  'Restore from storage': {'Find copies': _empty},
  'Confirm the recovery key': {'Confirm': _empty},
  'A person’s permissions': {'Save permissions': _unchanged},
  'API keys': {'Continue': _empty},
  'Add a library': {'Add library': _empty},
  'Invite someone': {'Create invitation': _empty},
  'Type in the film of a book': {'Film': _alreadyChosen},
  'Tidy up: which name': {
    'Mae Linden, 5 books, such as The Far Bank, Low Water, Night Boats':
        _alreadyChosen,
  },
};

const _links = MethodChannel('plugins.flutter.io/url_launcher');

typedef _Reply = Future<http.Response?> Function(http.BaseRequest request);
typedef _Button = ({String name, Rect place, bool reacts, bool typed});

final _pages = [
  ...phonePages.where((page) => page.admin),
  for (final one in serverScenarios)
    PhonePage(
      'Your server, ${one.name}',
      (tour) async {
        await tour.visit(one.path);
        await tour.steps(one.inside);
      },
      state: one.state,
      replies: one.replies,
      admin: true,
    ),
];

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('every admin page is here once', () {
    final names = [for (final page in _pages) page.name];
    expect(names.toSet(), hasLength(names.length));
    expect(names, containsAll(_quiet.keys));
    expect(names.length, greaterThan(90));
  });

  for (final page in _pages) {
    testWidgets(
      'every button does something: ${page.name}',
      (tester) => _Presses(tester, page).check(),
      timeout: const Timeout(Duration(minutes: 5)),
    );
  }
}

class _Presses {
  _Presses(this.tester, this.page);
  final WidgetTester tester;
  final PhonePage page;
  final _asked = <String>[], _left = <String>[];

  Future<void> check() async {
    var all = <_Button>[];
    await _open((_) async => all = _buttons());
    expect(all, isNotEmpty, reason: 'No button was found on this page.');
    final quiet = <String>{}, dead = <String>[];
    for (final (at, button) in _worthPressing(all)) {
      final problem = button.reacts
          ? await _press(at, button)
          : 'can’t be pressed';
      if (problem == null) continue;
      if (_quiet[page.name]?.containsKey(button.name) ?? false) {
        quiet.add(button.name);
      } else {
        dead.add('“${button.name}” $problem');
      }
    }
    expect(dead, isEmpty, reason: dead.join('\n'));
    expect(quiet, {
      ...?_quiet[page.name]?.keys,
    }, reason: 'A button listed as quiet does something now, or is gone.');
  }

  Iterable<(int, _Button)> _worthPressing(List<_Button> all) sync* {
    final kinds = <(int, int), int>{};
    for (final (at, button) in all.indexed) {
      if (button.typed) continue;
      final kind = (button.place.left.round(), button.place.width.round());
      final nth = kinds.update(kind, (n) => n + 1, ifAbsent: () => 1);
      if (all.length <= _long || nth <= _ofAKind) yield (at, button);
    }
  }

  Future<String?> _press(int at, _Button button) async {
    String? problem;
    await _open((tour) async {
      final here = _buttons();
      if (at >= here.length || _still(here[at]) != _still(button)) {
        problem = 'isn’t there when the page opens again';
        return;
      }
      final middle = here[at].place.center;
      if (!(Offset.zero & _screen).contains(middle)) {
        problem = 'lies outside the screen';
        return;
      }
      final before = _seen();
      _asked.clear();
      _left.clear();
      await tester.tapAt(middle);
      await tour.settle();
      if (_asked.isEmpty && _left.isEmpty && _seen() == before) {
        problem = 'does nothing';
      }
    });
    return problem;
  }

  static String _still(_Button button) =>
      button.name.replaceAll(RegExp(r'\d'), '');

  Future<void> _open(Future<void> Function(PhoneTour tour) body) async {
    await PhoneTour.run(
      tester,
      (tour) async {
        final semantics = tester.ensureSemantics();
        _listen();
        try {
          await page.open(tour);
          await tour.settle();
          await body(tour);
        } finally {
          semantics.dispose();
        }
      },
      screen: _screen,
      state: page.state,
      path: page.path,
      layout: page.layout,
      music: page.sampleMusic,
      replies: {
        '*': _told(null),
        for (final MapEntry(:key, :value) in page.replies.entries)
          key: _told(value),
      },
    );
    await tester.pump(const Duration(minutes: 5));
  }

  void _listen() {
    final messenger = tester.binding.defaultBinaryMessenger
      ..setMockMethodCallHandler(_links, (call) async {
        _left.add(call.method);
        return true;
      })
      ..setMockMethodCallHandler(SystemChannels.platform, (call) async {
        if (call.method == 'Clipboard.setData') _left.add(call.method);
        return null;
      });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
  }

  _Reply _told(Object? reply) => (request) async {
    _asked.add('${request.method} ${request.url.path}');
    return switch (reply) {
      null => null,
      final http.Response? Function(http.BaseRequest) asked => asked(request),
      final http.Response? Function() now => now(),
      final Future<http.Response> Function() later => await later(),
      final _Reply later => await later(request),
      _ => http.Response.bytes(
        utf8.encode(jsonEncode(reply)),
        200,
        headers: {'content-type': 'application/json'},
      ),
    };
  };

  List<_Button> _buttons() {
    final found = <_Button>[];
    _walk((node, at) {
      final data = node.getSemanticsData();
      final flags = data.flagsCollection;
      final reacts = data.hasAction(SemanticsAction.tap);
      if (!reacts && !flags.isButton || flags.isHidden) return;
      found.add((
        name: [
          data.label,
          data.tooltip,
          data.value,
        ].where((part) => part.isNotEmpty).join(' / ').replaceAll('\n', ', '),
        place: MatrixUtils.transformRect(at, node.rect),
        reacts: reacts,
        typed: flags.isTextField,
      ));
    });
    return found;
  }

  String _seen() {
    final all = StringBuffer();
    _walk((node, at) {
      final data = node.getSemanticsData();
      final flags = data.flagsCollection;
      all.writeAll([
        data.label,
        data.value,
        data.tooltip,
        flags.isToggled,
        flags.isChecked,
        flags.isSelected,
        flags.isExpanded,
        flags.isEnabled,
        node.rect.size,
        '\n',
      ], '|');
    });
    return '$all';
  }

  void _walk(void Function(SemanticsNode node, Matrix4 at) meet) {
    void visit(SemanticsNode node, Matrix4 above) {
      final at = above.clone();
      if (node.transform case final own?) at.multiply(own);
      if (!node.isInvisible) meet(node, at);
      node.visitChildren((child) {
        visit(child, at);
        return true;
      });
    }

    final owner = tester.binding.renderViews.first.owner!.semanticsOwner!;
    visit(owner.rootSemanticsNode!, Matrix4.identity());
  }
}
