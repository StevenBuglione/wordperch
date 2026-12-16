import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../app/destination.dart';
import '../../books.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../accounts/profile.dart';
import 'conversations.dart';

class AskAnswer extends StatelessWidget {
  const AskAnswer(
    this.d,
    this.contextName,
    this.scope,
    this.source,
    this.links,
    this.save, {
    super.key,
  });
  final Display d;
  final String contextName;
  final VoidCallback scope, source, links, save;
  @override
  Widget build(BuildContext context) {
    final tv = d.couch;
    final nav = context.read<AppNavigation>();
    final data = nav.data;
    final turn = context.watch<Conversations>().latest;
    final id = turn == null ? data.contextBook : turn.scope.book;
    final previous = context.watch<Conversations>().active?.turns ?? [];
    final personal = !context.select<Profile, bool>(
      (p) => p.on('Keep notes out of answers'),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        if (d.mobile)
          Center(
            child: action(
              contextName,
              Icons.menu_book_outlined,
              scope,
              flat: true,
              arrow: true,
            ),
          ),
        if (!tv && previous.length > 1)
          for (final turn in previous.take(previous.length - 1)) ...[
            Align(
              alignment: Alignment.centerRight,
              child: Container(
                padding: const EdgeInsets.all(14),
                decoration: pane(radius: 25),
                child: text(turn.prompt, 17),
              ),
            ),
            gap(14),
            text(turn.answer, d.mobile ? 18 : 21, height: 1.38),
            gap(28),
          ],
        Align(
          alignment: tv ? Alignment.centerLeft : Alignment.centerRight,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
            decoration: tv ? null : pane(radius: 25),
            child: text(data.prompt, tv ? 35 : 17, color: tv ? muted : white),
          ),
        ),
        gap(14),
        text(
          data.answer,
          tv
              ? 46
              : d.mobile
              ? 18
              : 21,
          height: 1.38,
          book: tv,
        ),
        gap(8),
        if (!tv && id != null) ...[
          action(
            id == 0 ? 'Chapter 6  ·  The river gate' : 'Read passage',
            Icons.menu_book_outlined,
            source,
            flat: true,
            tint: gold,
          ),
          if (id == 0 && personal)
            Container(
              padding: const EdgeInsets.only(left: 14),
              decoration: const BoxDecoration(
                border: Border(left: BorderSide(color: gold, width: 2)),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text('Your note from Chapter 3', 14, color: muted),
                  gap(5),
                  text(insight, 21, book: true),
                ],
              ),
            ),
          gap(18),
          Wrap(
            spacing: 10,
            runSpacing: 8,
            children: [
              if (id == 0)
                action(
                  'Show connections',
                  Icons.hub_outlined,
                  links,
                  primary: true,
                ),
              action(
                'Save to Notebook',
                Icons.bookmark_border,
                save,
                flat: true,
              ),
            ],
          ),
          action(
            '${turn?.model ?? data.model}   ·   Sources & steps',
            Icons.expand_more,
            () => nav.go(Destination.trace),
            flat: true,
          ),
        ],
      ],
    );
  }
}
