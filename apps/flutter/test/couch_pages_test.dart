import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support/couch.dart';

final _hidden = find.text('Press OK to show them on this screen.');

Future<void> _to(Couch couch, String tab) async {
  await couch.press(Remote.arrowUp);
  await couch.along(Remote.arrowRight, tab);
  await couch.settle();
}

void main() {
  testWidgets('chats stay hidden until OK, and again after the screen slept', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _to(couch, 'Chats');
      expect(_hidden, findsOneWidget);
      await couch.walk(
        'Show my chats',
        [Remote.select],
        most: 1,
        to: 'Reading a map',
      );
      expect(_hidden, findsNothing);
      for (final state in [
        AppLifecycleState.inactive,
        AppLifecycleState.hidden,
        AppLifecycleState.inactive,
        AppLifecycleState.resumed,
      ]) {
        tester.binding.handleAppLifecycleStateChanged(state);
      }
      await couch.settle();
      expect(_hidden, findsOneWidget);
      await couch.press(Remote.arrowDown);
      expect(_hidden, findsNothing);
    });
  });

  testWidgets('the list and the conversation are one press apart', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _to(couch, 'Chats');
      await couch.press(Remote.select);
      await couch.press(Remote.arrowDown);
      final chat = couch.focused;
      expect(chat, startsWith('The missing bridge'));
      await couch.press(Remote.arrowRight);
      expect(couch.focused, isNot(chat));
      await couch.walk(
        'Back to the list',
        [Remote.arrowLeft],
        most: 1,
        to: chat,
      );
      await couch.press(Remote.arrowRight);
      await couch.walk('Back key', [Remote.goBack], most: 1, to: chat);
      await couch.walk('To the tabs', [Remote.goBack], most: 1, to: 'Chats');
    });
  });

  testWidgets('typing on the phone opens a field here, and Back closes it', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _to(couch, 'Chats');
      await couch.press(Remote.select);
      await couch.press(Remote.arrowDown);
      await couch.press(Remote.arrowRight);
      await couch.along(Remote.arrowDown, 'Type on your phone', most: 6);
      await couch.press(Remote.select);
      final field = find.byType(EditableText);
      expect(field, findsOneWidget);
      expect(tester.widget<EditableText>(field).focusNode.hasFocus, isTrue);
      expect(
        tester.widget<EditableText>(field).keyboardType,
        TextInputType.none,
      );
      await couch.walk(
        'Close the field',
        [Remote.goBack],
        most: 1,
        to: 'Type on your phone',
      );
      expect(field, findsNothing);
    });
  });

  testWidgets('a note opens in one press and Back returns to it', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _to(couch, 'Notebook');
      expect(_hidden, findsOneWidget);
      await couch.press(Remote.select);
      await couch.press(Remote.arrowDown);
      final book = couch.focused;
      await couch.press(Remote.arrowRight);
      final note = couch.focused;
      await couch.walk('Open', [Remote.select], most: 1, to: 'Open in book');
      await couch.walk('Back', [Remote.goBack], most: 1, to: note);
      await couch.walk('And back', [Remote.goBack], most: 1, to: book);
    });
  });

  testWidgets('a deleted note can be kept', (tester) async {
    await Couch.app(tester, (couch) async {
      await _to(couch, 'Notebook');
      await couch.press(Remote.select);
      await couch.press(Remote.arrowDown);
      await couch.press(Remote.arrowRight);
      final note = couch.focused;
      await couch.press(Remote.select);
      await couch.along(Remote.arrowRight, 'Delete', most: 4);
      await couch.press(Remote.select);
      await couch.settle();
      expect(couch.focused, contains('Undo'));
      await couch.press(Remote.select);
      expect(couch.focused, note);
    });
  });

  testWidgets('settings are ten rows, all whole, and Back keeps the row', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _to(couch, 'Account');
      await couch.walk(
        'To Settings',
        [Remote.select, Remote.arrowDown, Remote.select],
        most: 3,
        to: 'Page color, Perch',
      );
      final seen = {couch.focused};
      for (var i = 0; i < 14; i++) {
        await couch.press(Remote.arrowDown);
        seen.add(couch.focused);
        expect(couch.place.bottom, lessThan(540 - 24));
      }
      expect(seen, hasLength(10));
      await couch.press(Remote.arrowUp, 9);
      await couch.walk(
        'Another page color',
        [Remote.select, Remote.arrowDown, Remote.select, Remote.goBack],
        most: 4,
        to: 'Page color, Mist',
      );
    });
  });

  testWidgets('disconnecting asks first and stays by default', (tester) async {
    await Couch.app(tester, (couch) async {
      await _to(couch, 'Account');
      await couch.press(Remote.select);
      await couch.press(Remote.arrowDown, 2);
      expect(couch.focused, 'Disconnect TV');
      await couch.press(Remote.select);
      expect(couch.focused, 'Stay');
    });
  });
}
