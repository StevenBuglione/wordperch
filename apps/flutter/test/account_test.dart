import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import 'package:wordperch_playground/experiments/app/destination.dart';
import 'package:wordperch_playground/experiments/app/navigation.dart';
import 'package:wordperch_playground/experiments/features/accounts/account_routes.dart';
import 'package:wordperch_playground/experiments/features/accounts/profile.dart';
import 'package:wordperch_playground/experiments/features/library/library_tools.dart';
import 'package:wordperch_playground/experiments/features/reader/reading_controller.dart';
import 'package:wordperch_playground/experiments/presets.dart';

import 'library_test.dart' show visit, click;
import 'review_test.dart' show button, start;

void main() {
  testWidgets('landscape account list scrolls independently of its heading', (
    t,
  ) async {
    await visit(t, Display.landscape, Destination.accounts);
    final header = find.text('Your AI accounts');
    final origin = t.getTopLeft(header);
    final first = button('ChatGPT');
    expect(first.hitTestable(), findsOneWidget);
    expect(button('Approve once').hitTestable(), findsNothing);
    await t.drag(first, const Offset(0, -490));
    await t.pumpAndSettle();
    expect(button('Approve once').hitTestable(), findsOneWidget);
    expect(t.getTopLeft(header), origin);
    expect(button('Back').hitTestable(), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('TV autofocus and D-pad scrolling reach the private handoff', (
    t,
  ) async {
    await visit(t, Display.tv, Destination.accounts);
    final heading = find.text('Your AI accounts');
    final before = t.getTopLeft(heading);
    final first = button('ChatGPT');
    final scale = find
        .descendant(of: first, matching: find.byType(AnimatedScale))
        .first;
    expect(t.widget<AnimatedScale>(scale).scale, 1);
    for (var i = 0; i < 7; i++) {
      await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
      await t.pumpAndSettle();
    }
    expect(t.getTopLeft(heading), before);
    expect(button('Approve once').hitTestable(), findsOneWidget);
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();
    expect(find.byType(PrivateHandoff), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  for (final d in Display.values) {
    for (final area in {...accountAreas, Area.catalog, Area.browse}) {
      testWidgets('${d.name} ${area.name} routes and privacy', (t) async {
        for (final page in {
          ...accountRoutes,
          ...libraryTools,
        }.where((p) => p.area == area)) {
          await visit(t, d, page);
          expect(t.takeException(), isNull, reason: page.name);
          if (d.couch && page.personal) {
            expect(
              find.byType(PrivateHandoff),
              findsOneWidget,
              reason: page.name,
            );
            expect(find.byType(TextField), findsNothing);
            expect(
              find.byType(
                libraryTools.contains(page) ? LibraryTools : AccountScreen,
              ),
              findsNothing,
            );
          } else {
            expect(
              find.byType(
                libraryTools.contains(page) ? LibraryTools : AccountScreen,
              ),
              findsOneWidget,
              reason: page.name,
            );
          }
        }
      });
    }
  }
  testWidgets(
    'admin opens from profile, confirmation can cancel, confirm and undo',
    (t) async {
      await start(t, Display.web, Scene.home, still: true);
      for (final label in [
        'Reading profile',
        'Settings',
        'Admin',
        'API keys',
        'Create app key',
        'Cancel',
        'Create app key',
        'Confirm',
        'Sample key created',
      ]) {
        await click(t, label);
      }
      expect(button('Create app key'), findsOneWidget);
      await click(t, 'Background jobs');
      await click(t, 'Retry scan');
      await click(t, 'Overview');
      expect(find.text('Completed'), findsOneWidget);
    },
  );
  testWidgets(
    'switching clears history and checks permission on direct navigation',
    (t) async {
      await visit(t, Display.phone, Destination.profile);
      await click(t, 'Switch profile');
      await click(t, 'Robin');
      await click(t, 'Reading profile');
      await click(t, 'Settings');
      expect(button('Admin'), findsNothing);
      final context = t.element(find.byType(AccountScreen));
      context.read<AppNavigation>().go(Destination.keys);
      await t.pumpAndSettle();
      expect(find.text('Administrator access required'), findsOneWidget);
      expect(button('Create app key'), findsNothing);
    },
  );
  testWidgets(
    'sample connector has distinct pending removal and retry states',
    (t) async {
      await visit(t, Display.phone, Destination.accounts);
      for (final label in [
        'Claude',
        'Preview connection',
        'Claude',
        'Disconnect',
      ]) {
        await click(t, label);
      }
      expect(find.text('Provider confirmation pending'), findsOneWidget);
      final p = t.element(find.byType(AccountScreen)).read<Profile>();
      expect(p.state(Connector.claude), LinkState.removalPending);
      await click(t, 'Retry in preview');
      expect(p.state(Connector.claude), LinkState.disconnected);
      expect(p.state(Connector.chatGPT), LinkState.linked);
    },
  );
  testWidgets('reading preferences apply to actual page text', (t) async {
    await visit(t, Display.web, Destination.settings);
    await click(t, 'Text size');
    await click(t, 'More line spacing');
    final context = t.element(find.byType(AccountScreen));
    final r = context.read<ReaderPreferences>();
    expect(r.font, 1);
    expect(r.space, isTrue);
    context.read<AppNavigation>().go(Destination.page);
    await t.pumpAndSettle();
    expect(
      t
          .widget<Text>(find.text('Jory held the key up to the light.'))
          .style!
          .height,
      1.84,
    );
  });
  test('profiles retain separate drafts, positions and account links', () {
    final home = Household();
    final a = home.active;
    a.library.create('One');
    a.library.word = 5;
    a.disconnect();
    home.switchTo(home.members.last);
    expect(home.active.library.notes.first.title.text, isNot('One'));
    expect(home.active.library.word, 0);
    expect(home.active.state(Connector.chatGPT), LinkState.linked);
    home.switchTo(a);
    expect(home.active.library.word, 5);
    home.dispose();
  });
}
