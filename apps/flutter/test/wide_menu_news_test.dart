import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/personalization.dart';
import 'package:wordperch_playground/reader/destinations.dart';
import 'package:wordperch_playground/reader/primary_bar.dart';
import 'package:wordperch_playground/reader/wide/tabs.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'the open menu says how much is new beside the profile',
    (tester) =>
        PhoneTour.run(tester, screen: const Size(1440, 900), (tour) async {
          final unread = ValueNotifier(0);
          final home = FocusNode(), notebook = FocusNode();
          addTearDown(() {
            unread.dispose();
            home.dispose();
            notebook.dispose();
          });
          await tour.show(
            Scaffold(
              body: SizedBox(
                width: 260,
                child: WideMenu(
                  PrimaryBar(
                    prefs: Personalization.defaults,
                    selected: Destination.home,
                    select: (_) {},
                    homeTab: home,
                    notebookTab: notebook,
                    chats: true,
                    account: () {},
                  ),
                  name: 'Mara',
                  unread: unread,
                ),
              ),
            ),
          );
          await tour.settle(6);
          SemanticsNode profile() => tester.getSemantics(find.text('Mara'));
          expect(find.text('3'), findsNothing);
          expect(profile(), isSemantics(label: 'Account', value: ''));
          unread.value = 3;
          await tour.settle(6);
          expect(find.text('3'), findsOneWidget);
          expect(
            profile(),
            isSemantics(label: 'Account', value: '3 new', isButton: true),
          );
        }),
  );
}
