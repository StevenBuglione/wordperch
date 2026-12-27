import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/chats/line.dart';
import 'package:wordperch_playground/reader/chats/project_sheet.dart';
import 'package:wordperch_playground/reader/chats/projects.dart';
import 'package:wordperch_playground/reader/chats/room_page.dart';
import 'package:wordperch_playground/reader/chats/rooms.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/studio/chat_preview/projects.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';

import 'support/phone_tour.dart';

const phone = Size(402, 874);

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> photograph(PhoneTour tour, String name) async {
    final folder = Platform.environment['PROJECT_PICTURES'];
    if (folder == null) return;
    await tour.loadPictures();
    await tour.photograph('$folder/$name.png');
  }

  ChatStage stage(PhoneTour tour) =>
      tour.tester.widget<ChatStage>(find.byType(ChatStage));

  Future<void> list(PhoneTour tour) async {
    await tour.tap('Chats');
    stage(tour).toggleHistory(true);
    await tour.settle();
  }

  Future<void> visit(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, ChatRooms rooms) body, {
    bool projects = true,
    String appearance = 'DARK',
    double textScale = 1,
    void Function(SampleProjects projects)? before,
  }) => PhoneTour.run(
    tester,
    screen: phone,
    appearance: appearance,
    textScale: textScale,
    chats: ChatPreviewState()..projects = projects,
    (tour) async {
      before?.call(tour.chats.projects);
      await list(tour);
      await body(tour, stage(tour).rooms);
    },
  );

  Future<void> open(PhoneTour tour) async {
    await tour.tester.tap(
      find.bySemanticsLabel(RegExp('^Books about water')).first,
    );
    await tour.settle(20);
    expect(find.byType(RoomPage), findsOneWidget);
  }

  Finder field(String hint) => find.byWidgetPredicate(
    (w) => w is TextField && w.decoration?.hintText == hint,
  );

  testWidgets('a project is made from a name and the books tapped', (
    tester,
  ) async {
    await visit(tester, (tour, rooms) async {
      await photograph(tour, 'chats');
      await tour.tester.tap(find.bySemanticsLabel('New project').first);
      await tour.settle(20);
      expect(find.byType(ProjectForm), findsOneWidget);
      await photograph(tour, 'new-empty');
      await tester.enterText(field('Name'), 'Endings by the sea');
      await tester.enterText(
        field('What do you want to find out?'),
        'Which ending is the kindest?',
      );
      tester.testTextInput.hide();
      await tour.settle();
      final form = tester.state<State<ProjectForm>>(find.byType(ProjectForm));
      expect(form.widget.fresh, isTrue);
      for (final book in ['The River Gate', 'A World of Tides']) {
        final cover = find.bySemanticsLabel(book).last;
        await tester.ensureVisible(cover);
        await tour.settle(4);
        await tester.tap(cover);
        await tour.settle();
      }
      await photograph(tour, 'new-filled');
      await tester.tap(find.bySemanticsLabel('Create').last);
      await tour.settle(24);
      final made = tour.chats.projects.rows.first;
      expect(made['name'], 'Endings by the sea');
      expect(made['goal'], 'Which ending is the kindest?');
      expect(made['books'], hasLength(2));
      expect(rooms.room, isA<ProjectRoom>());
      expect(rooms.room!.name, 'Endings by the sea');
      await photograph(tour, 'made');
    });
  });

  testWidgets(
    'a project’s page has its chats, what they settled and its books',
    (tester) async {
      await visit(tester, (tour, rooms) async {
        await open(tour);
        expect(find.text('Compare how each one uses the sea'), findsOneWidget);
        expect(find.text('The missing bridge'), findsWidgets);
        await photograph(tour, 'project');
        expect(
          rooms.memory.of(rooms.room!.place!)!.known.map((line) => line.id),
          ['sea', 'tide'],
        );
        tester.state<RoomPageState>(find.byType(RoomPage)).showWhatIsKnown();
        await tour.settle(20);
        expect(
          find.textContaining('someone waiting for the water'),
          findsWidgets,
        );
        await photograph(tour, 'known');
      });
    },
  );

  testWidgets('a book that is closed, private or behind is said in one line', (
    tester,
  ) async {
    await visit(
      tester,
      before: (projects) => projects
        ..closed.add('v1')
        ..laterChats[SampleProjects.water] = 1,
      (tour, rooms) async {
        await open(tour);
        expect(find.textContaining('can’t be opened now'), findsOneWidget);
        expect(find.textContaining('you went back in one'), findsOneWidget);
        await photograph(tour, 'hidden');
      },
    );
  });

  testWidgets('a chat moves into a project and back from its menu', (
    tester,
  ) async {
    await visit(tester, (tour, rooms) async {
      Finder row(String title) =>
          find.ancestor(of: find.text(title), matching: find.byType(ChatLine));
      Future<void> hold(String title) async {
        await Scrollable.ensureVisible(
          tester.element(row(title).first),
          alignment: .5,
        );
        await tour.settle(4);
        await tester.longPress(row(title).first);
        await tour.settle();
      }

      final chat = rooms.chats!.firstWhere((c) => c.id == 'ferry');
      await hold(chat.title);
      await photograph(tour, 'menu');
      await tester.tap(find.text('Move to project').last);
      await tour.settle(20);
      await photograph(tour, 'move');
      await tester.tap(find.bySemanticsLabel('Books about water').last);
      await tour.settle(20);
      expect(
        rooms.chats!.firstWhere((c) => c.id == 'ferry').project,
        SampleProjects.water,
      );
      final book = BookRoom(chat.books.first.id!, chat.books.first.title);
      expect(
        rooms.chats!.where(book.holds).map((c) => c.id),
        isNot(contains('ferry')),
      );
      tester.state<ChatStageState>(find.byType(ChatStage)).enter(book);
      await tour.settle(20);
      final moved = find.text('More chats in Books about water');
      await tester.dragUntilVisible(
        moved,
        find.byType(RoomPage),
        const Offset(0, -120),
      );
      await tour.settle(6);
      expect(moved, findsOneWidget);
      await photograph(tour, 'book');
      await tester.tap(moved);
      await tour.settle(20);
      expect(rooms.room, isA<ProjectRoom>());
      await hold(chat.title);
      await tester.tap(find.text('Move out of project').last);
      await tour.settle(20);
      expect(rooms.chats!.firstWhere((c) => c.id == 'ferry').project, isNull);
    });
  });

  testWidgets('a project is changed and deleted, with or without its chats', (
    tester,
  ) async {
    await visit(tester, (tour, rooms) async {
      await open(tour);
      await tester.tap(find.byType(ProjectMenu));
      await tour.settle();
      await tester.tap(find.text('Edit project').last);
      await tour.settle(20);
      await tester.enterText(field('Name'), 'Water');
      await tour.settle(2);
      await tester.tap(find.bySemanticsLabel('Save').last);
      await tour.settle(20);
      expect(rooms.room!.name, 'Water');
      await tester.tap(find.byType(ProjectMenu));
      await tour.settle();
      await tester.tap(find.text('Delete project').last);
      await tour.settle();
      await photograph(tour, 'delete');
      await tester.tap(find.text('Keep the chats'));
      await tour.settle(24);
      expect(rooms.room, isNull);
      expect(rooms.projects, isEmpty);
      expect(rooms.chats!.map((c) => c.id), contains('lamp'));
    });
  });

  testWidgets('a question asked on a project’s page starts a chat in it', (
    tester,
  ) async {
    await visit(tester, (tour, rooms) async {
      await open(tour);
      rooms.desk.write('Which sea is the calmest?');
      unawaited(rooms.desk.send());
      await tour.settle(30);
      final made = tour.chats.thread(rooms.desk.chat.thread!['id'] as String);
      expect(made!['project'], SampleProjects.water);
    });
  });

  testWidgets('the books of a project are opened, removed and added', (
    tester,
  ) async {
    await visit(tester, (tour, rooms) async {
      await open(tour);
      Finder shelf(String name) => find.descendant(
        of: find.byType(ProjectShelf),
        matching: find.bySemanticsLabel(name),
      );
      await tester.dragUntilVisible(
        find.byType(ProjectShelf),
        find.byType(RoomPage),
        const Offset(0, -160),
      );
      await tour.settle(6);
      await photograph(tour, 'books');
      await tester.longPress(shelf('The River Gate'));
      await tour.settle();
      await photograph(tour, 'book-menu');
      await tester.tap(find.text('Remove from project').last);
      await tour.settle(20);
      expect(rooms.room!.books.map((b) => b.title), [
        'The Last Light',
        'A World of Tides',
      ]);
      await tester.tap(shelf('Add or remove'));
      await tour.settle(20);
      expect(find.byType(ProjectForm), findsOneWidget);
      await tester.tap(find.bySemanticsLabel('Close').last);
      await tour.settle(20);
      await tester.tap(shelf('The Last Light'));
      await tour.settle(20);
      expect(find.byType(RoomPage), findsNothing);
      await photograph(tour, 'book-opened');
    });
  });

  testWidgets('an answer names the books it looked in and opens them', (
    tester,
  ) async {
    await visit(tester, (tour, rooms) async {
      await open(tour);
      await tester.tap(find.text('Is the keeper telling the truth').last);
      await tour.settle(24);
      await tester.tap(find.text('2 books'));
      await tour.settle(20);
      await photograph(tour, 'sources');
      expect(
        tester.widget<Text>(find.text('The River Gate').last).style!.fontFamily,
        startsWith('Inter'),
      );
      await tester.tap(find.text('The River Gate').last);
      await tour.settle(20);
      expect(find.text('2 books'), findsNothing);
      expect(find.text('The River Gate'), findsWidgets);
    });
  });

  testWidgets('a collection starts a project with its books', (tester) async {
    await PhoneTour.run(
      tester,
      screen: phone,
      chats: ChatPreviewState()..projects = true,
      (tour) async {
        final made = await tour.api.call(
          Operation.createReaderShelf,
          body: {'name': 'Winter reading', 'kind': 'collection'},
        );
        final shelf = made.object['id'] as String;
        await tour.api.call(
          Operation.changeReaderShelfBooks,
          path: {'id': shelf},
          body: {
            'add': [for (final book in tour.library.books.take(3)) book['id']],
          },
        );
        await tour.visit(['shelf', 'shelf', shelf, 'Winter reading']);
        await tour.settle(20);
        await photograph(tour, 'collection');
        await tester.tap(find.bySemanticsLabel('More').last);
        await tour.settle();
        await photograph(tour, 'collection-menu');
        await tester.tap(find.text('Start a project').last);
        await tour.settle(20);
        expect(
          tester.widget<ProjectForm>(find.byType(ProjectForm)).books,
          hasLength(3),
        );
        await photograph(tour, 'collection-new');
        await tester.tap(find.bySemanticsLabel('Create').last);
        await tour.settle(24);
        expect(find.byType(RoomPage), findsOneWidget);
        expect(stage(tour).rooms.room!.name, 'Winter reading');
        expect(
          stage(tour).rooms.projects!
              .firstWhere((project) => project.name == 'Winter reading')
              .books,
          hasLength(3),
        );
      },
    );
  });

  testWidgets('a server without projects shows nothing about them', (
    tester,
  ) async {
    await visit(tester, projects: false, (tour, rooms) async {
      expect(rooms.projects, isNull);
      expect(find.text('New project'), findsNothing);
      expect(find.text('Projects'), findsNothing);
    });
  });

  testWidgets('the pages hold with large text and on paper', (tester) async {
    for (final (appearance, scale) in [('PAPER', 1.0), ('DARK', 2.0)]) {
      await visit(tester, appearance: appearance, textScale: scale, (
        tour,
        rooms,
      ) async {
        final name = '${appearance.toLowerCase()}-$scale';
        await photograph(tour, 'chats-$name');
        await tour.tester.tap(find.bySemanticsLabel('New project').first);
        await tour.settle(20);
        await photograph(tour, 'new-$name');
        Navigator.of(tester.element(find.byType(ProjectForm))).pop();
        await tour.settle(20);
        await open(tour);
        await photograph(tour, 'project-$name');
      });
    }
  });
}
