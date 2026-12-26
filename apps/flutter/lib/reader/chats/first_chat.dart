import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/discovery.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../i18n/language.dart';
import '../wide/column.dart';
import 'cover.dart';
import 'dock_line.dart';
import 'rooms.dart';

class FirstChat extends StatefulWidget {
  const FirstChat(this.rooms, this.scroll, {required this.ask, super.key});
  final ScrollController scroll;
  final ChatRooms rooms;
  final VoidCallback ask;

  @override
  State<FirstChat> createState() => _FirstChatState();
}

class _FirstChatState extends State<FirstChat> {
  late final Future<Discovery> home = widget.rooms.desk.session.home;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final large = MediaQuery.textScalerOf(context).scale(17) > 26;
    final side = displayOf(context).roomy
        ? WideColumn.side(context, most: 520)
        : large
        ? 24.0
        : 36.0;
    return LayoutBuilder(
      builder: (context, box) => SingleChildScrollView(
        controller: widget.scroll,
        clipBehavior: Clip.none,
        padding: EdgeInsets.fromLTRB(
          side,
          70,
          side,
          DockLine.topOf(context, composing: false) + 20,
        ),
        child: ConstrainedBox(
          constraints: BoxConstraints(
            minHeight: math.max(
              0,
              box.maxHeight - 90 - DockLine.topOf(context, composing: false),
            ),
          ),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              FutureBuilder(
                future: home,
                builder: (context, found) =>
                    _Fan(widget.rooms, found.data, large ? 62 : 118),
              ),
              gap(large ? 22 : 34),
              text(
                w.aiChatsFirstTitle,
                25,
                weight: FontWeight.w700,
                tracking: -.6,
                height: 1.18,
                align: TextAlign.center,
                phone: PhoneText.heading,
              ),
              gap(10),
              text(
                w.aiChatsFirstBody,
                17,
                height: 1.36,
                color: tone.coverCaption,
                align: TextAlign.center,
              ),
              gap(26),
              Press(
                w.aiChatsFirstAction,
                widget.ask,
                DecoratedBox(
                  decoration: pane(fill: tone.ink),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 26,
                      vertical: 15,
                    ),
                    child: text(
                      w.aiChatsFirstAction,
                      17,
                      weight: FontWeight.w600,
                      tracking: -.2,
                      color: tone.navigationCanvas,
                    ),
                  ),
                ),
                grow: false,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Fan extends StatelessWidget {
  const _Fan(this.rooms, this.home, this.width);
  final double width;
  final ChatRooms rooms;
  final Discovery? home;

  @override
  Widget build(BuildContext context) {
    final seen = <String>{};
    return CoverSpread(rooms.desk.session, [
      for (final book in [?home?.askBook, ...?home?.reading, ...?home?.titles])
        if (seen.add(book.id)) (id: book.id, title: book.title),
    ], width);
  }
}
