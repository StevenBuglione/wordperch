import 'models.dart';
import "../../catalog/samples.dart";
import 'source_picker.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../app/destination.dart';
import '../../books.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'conversations.dart';

class AskPanels {
  const AskPanels(this.context, this.d, this.draft, this.refresh);
  final BuildContext context;
  final Display d;
  final TextEditingController draft;
  final VoidCallback refresh;
  Conversations get store => context.read<Conversations>();
  AppNavigation get nav => context.read<AppNavigation>();
  Session get data => nav.data;
  void scope([PickKind kind = PickKind.books]) {
    final picker = SourcePicker(d, kind, (v) {
      data.scope = v;
      refresh();
    });
    if (d.couch && kind == PickKind.books) {
      showGeneralDialog<void>(
        context: context,
        transitionDuration: motion(context, 180),
        pageBuilder: (_, _, _) => picker,
      );
      return;
    }
    final title = switch (kind) {
      PickKind.books => 'Choose books',
      PickKind.clips => 'Notes & highlights',
      PickKind.passages => 'Passages',
    };
    if (!d.couch && (d.split || d.short)) {
      showDialog<void>(
        context: context,
        barrierColor: const Color(0xc4000000),
        useSafeArea: false,
        builder: (c) => Dialog(
          backgroundColor: const Color(0xff1c1c1e),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(26),
          ),
          insetPadding: EdgeInsets.fromLTRB(12, d.top + 10, 12, d.bottom + 10),
          constraints: const BoxConstraints(maxWidth: 490, maxHeight: 760),
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(16),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Row(
                  children: [
                    Expanded(child: text(title, 22, bold: true)),
                    circle(
                      'Cancel',
                      Icons.close,
                      () => Navigator.pop(c),
                      flat: true,
                    ),
                  ],
                ),
                picker,
              ],
            ),
          ),
        ),
      );
      return;
    }
    sheet(context, title, picker);
  }

  Future<void> models([bool all = false]) async {
    await sheet(
      context,
      all ? 'All models' : 'Model',
      AssistantPicker(d, all: all),
    );
    if (context.mounted) refresh();
  }

  void source() {
    final t = store.latest;
    final ids = t?.scope.matches ?? data.scope.matches;
    final id = ids.isEmpty ? 0 : ids[(t?.event ?? 0).clamp(0, ids.length - 1)];
    final lesson = t?.example == Example.bond && t!.event == 0;
    sheet(
      context,
      id > 0
          ? books[id].title
          : lesson
          ? 'Chapter 2  ·  The map'
          : 'Chapter 6  ·  At the gate',
      Column(
        children: [
          text(
            id > 0
                ? books[id].line
                : lesson
                ? moments.first.passage
                : quote,
            24,
            book: true,
            height: 1.45,
          ),
          gap(20),
          option(context, 'Read in Focus', Icons.menu_book, () {
            data.choose(
              id < 0 ? 0 : id,
              id > 0
                  ? 0
                  : lesson
                  ? 1
                  : 5,
            );
            nav.open(Scene.reader);
          }),
        ],
      ),
    );
  }

  void add() => sheet(
    context,
    'Add context',
    Column(
      children: [
        option(
          context,
          'Passages',
          Icons.format_quote,
          () => scope(PickKind.passages),
        ),
        if (!d.couch)
          option(
            context,
            'Notes & highlights',
            Icons.bookmark_border,
            () => scope(PickKind.clips),
          ),
        if (!d.couch)
          option(context, 'Try an interrupted reply', Icons.wifi_off, () {
            store.retrySample = true;
            draft.text = Example.wait.prompt;
          }),
        option(
          context,
          'Choose sources',
          Icons.attach_file,
          () => context.read<AppNavigation>().go(Destination.compose),
        ),
        option(
          context,
          'Brainstorm',
          Icons.hub_outlined,
          () => context.read<AppNavigation>().go(Destination.ideas),
        ),
        option(
          context,
          'Saved discoveries',
          Icons.bookmark_outline,
          () => context.read<AppNavigation>().go(Destination.discoveries),
        ),
        option(context, 'Choose books', Icons.menu_book, scope),
        option(context, 'Use current passage', Icons.format_quote, () {
          draft.text = data.text;
          refresh();
        }),
        option(context, 'Start an empty chat', Icons.edit_outlined, () {
          context.read<Conversations>().start();
          data.contextBook = null;
          nav.open(Scene.ask);
        }),
      ],
    ),
  );
}
